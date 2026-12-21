//! Exports the test schematics in `test_schematics/sources` to netlists (cached by content hash in
//! `test_schematics/generated_netlists`, gitignored) and SVG pictures with kicad-cli. The pictures are committed in
//! `docs/assets/schematics`, one per colour theme (`<name>.svg` light, `<name>-dark.svg` dark), cropped to what
//! they draw: the book shows them on the check pages. Tests call [`get_netlist_path`], which exports the netlists
//! first, once per test process, and leaves the pictures alone; `just netlists` ([`generate_netlists`]) exports
//! the pictures too, the one way they change. Which pictures are current is remembered in
//! `generated_pictures_cache` (committed, one empty marker per schematic and hash of the schematic, the themes and
//! the export options): a picture is drawn again only when one of those changes, never for a new kicad-cli or a
//! fresh clone.

mod crop;
pub mod project;
mod shrink;

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::{fs, io};
use subprocess::Exec;

/// The KiCad colour themes the pictures are drawn in: `vhrd.json` (light) and `vhrd_dark.json` (dark), KiCad's
/// `colors/*.json` format
pub struct Themes {
    pub light: Vec<u8>,
    pub dark: Vec<u8>,
}

/// What can stop the pictures from being drawn
#[derive(Debug)]
pub enum PictureError {
    /// A theme file could not be read
    Theme(PathBuf, io::Error),
    /// `kicad-cli --version` did not run or said no version
    KicadVersion,
    /// The private KiCad configuration that holds the themes could not be written
    Config(PathBuf, io::Error),
}

impl std::fmt::Display for PictureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Theme(p, e) => write!(f, "theme {}: {e}", p.display()),
            Self::KicadVersion => f.write_str("`kicad-cli --version` gave no version"),
            Self::Config(p, e) => write!(f, "KiCad configuration {}: {e}", p.display()),
        }
    }
}

impl std::error::Error for PictureError {}

impl Themes {
    /// `vhrd.json` and `vhrd_dark.json` from `dir`
    pub fn read(dir: &Path) -> Result<Self, PictureError> {
        let read = |name: &str| {
            let path = dir.join(name);
            fs::read(&path).map_err(|e| PictureError::Theme(path, e))
        };
        Ok(Self {
            light: read(THEME_LIGHT_FILE)?,
            dark: read(THEME_DARK_FILE)?,
        })
    }
}

const THEME_LIGHT_FILE: &str = "vhrd.json";
const THEME_DARK_FILE: &str = "vhrd_dark.json";

/// The options every picture is exported with. The text of the test schematics is in KiCad's own stroke font,
/// named here so a changed default in a KiCad setting cannot swap it; the SVG draws each glyph as strokes, so a
/// viewer needs no font. Part of the pictures' cache key: changing them draws every picture again.
const PICTURE_OPTIONS: &[&str] = &[
    "--exclude-drawing-sheet",
    "--no-background-color",
    "--default-font",
    "KiCad Font",
];

/// What is done to a picture after kicad-cli draws it, in the cache key: a change here draws every picture again
const PICTURE_STEPS: &str =
    "crop 4 mm, shrink to 0.01 mm units, text as text, classes, one path per paint, repeats as use";

/// Netlists and pictures of what changed: what `just netlists` does, on purpose.
pub fn generate_netlists(themes: &Themes) -> Result<(), PictureError> {
    let config = kicad_config(themes)?;
    export(Some((themes, &config)));
    Ok(())
}

/// A KiCad configuration of its own (`KICAD_CONFIG_HOME`) holding only the two themes, so kicad-cli finds them by
/// name and nothing of the user's KiCad settings reaches the pictures. kicad-cli falls back to its default
/// colours for a theme it does not find, without a word: this is why the themes are not looked up where KiCad
/// installs them.
fn kicad_config(themes: &Themes) -> Result<PathBuf, PictureError> {
    let out = Exec::cmd(kicad_cli_path())
        .arg("--version")
        .capture()
        .map_err(|_| PictureError::KicadVersion)?
        .stdout_str();
    let mut parts = out.trim().split('.');
    let (Some(major), Some(minor)) = (parts.next(), parts.next()) else {
        return Err(PictureError::KicadVersion);
    };
    let home = std::env::temp_dir().join("better_erc-kicad-config");
    let colors = home.join(format!("{major}.{minor}")).join("colors");
    fs::create_dir_all(&colors).map_err(|e| PictureError::Config(colors.clone(), e))?;
    for (name, text) in [
        (THEME_LIGHT_FILE, &themes.light),
        (THEME_DARK_FILE, &themes.dark),
    ] {
        let path = colors.join(name);
        fs::write(&path, text).map_err(|e| PictureError::Config(path, e))?;
    }
    Ok(home)
}

/// The hash a picture marker is named by: the schematic, both themes and the export options
fn picture_hash(schematic: &[u8], themes: &Themes) -> String {
    let mut hasher = Sha256::new();
    hasher.update(schematic);
    hasher.update(&themes.light);
    hasher.update(&themes.dark);
    for o in PICTURE_OPTIONS {
        hasher.update(o.as_bytes());
    }
    hasher.update(PICTURE_STEPS.as_bytes());
    hex::encode(hasher.finalize())
}

/// One schematic drawn in one theme to `<folder>/<name><suffix>.svg`, cropped to what it draws and shrunk
fn draw(config: &Path, theme: &str, sch_path: &Path, folder: &Path, file_name: &str, suffix: &str) {
    // Emptied first: a schematic with sheets leaves a picture per sheet there, and the book shows the root only
    let scratch = config.join("out");
    if scratch.exists() {
        fs::remove_dir_all(&scratch).unwrap();
    }
    fs::create_dir_all(&scratch).unwrap();
    let status = Exec::cmd(kicad_cli_path())
        .env("KICAD_CONFIG_HOME", config)
        .args(&["sch", "export", "svg"])
        .args(PICTURE_OPTIONS)
        .args(&[
            "--theme",
            theme,
            "-o",
            scratch.to_str().unwrap(),
            sch_path.to_str().unwrap(),
        ])
        .stdout(subprocess::NullFile)
        .join();
    let drawn = scratch.join(format!("{file_name}.svg"));
    let path = folder.join(format!("{file_name}{suffix}.svg"));
    // The scratch folder is on the temporary file system: a copy, not a rename
    fs::copy(&drawn, &path).unwrap_or_else(|e| panic!("{file_name} in {theme}: {status:?}, {e}"));
    fs::remove_file(&drawn).unwrap();
    let svg = fs::read_to_string(&path).unwrap();
    let small =
        shrink::shrink(&crop::crop(&svg)).unwrap_or_else(|e| panic!("{file_name} in {theme}: {e}"));
    fs::write(&path, small).unwrap();
}

fn export(pictures: Option<(&Themes, &Path)>) {
    let generated_netlists_folder = get_parent_folder("generated_netlists").unwrap();
    let generated_pictures_folder = pictures_folder();
    let pictures_cache_folder = get_parent_folder("generated_pictures_cache").unwrap();
    println!("generated netlists folder: {:?}", generated_netlists_folder);
    let kicad_cli_path = kicad_cli_path();

    let mut cache_hits = 0;
    for sch_path in collect_schematics() {
        let file_name = sch_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap()
            .strip_suffix(".kicad_sch")
            .unwrap();

        let contents = fs::read(&sch_path).unwrap();
        let mut hasher = Sha256::new();
        hasher.update(&contents);
        let sha256 = hex::encode(hasher.finalize());

        let cached_path = generated_netlists_folder.join(format!("{file_name}_{sha256}.net"));
        // let image_path = generated_pictures_folder.join(format!("{file_name}.svg"));
        // println!("cached path: {:?}", cached_path);
        if fs::exists(&cached_path).unwrap() {
            cache_hits += 1;
        } else {
            remove_outdated(&generated_netlists_folder, file_name);
            let status = Exec::cmd(kicad_cli_path)
                .args(&[
                    "sch",
                    "export",
                    "netlist",
                    "-o",
                    cached_path.to_str().unwrap(),
                    sch_path.to_str().unwrap(),
                ])
                .join();
            println!("Generated netlist for: {file_name}: {status:?}");
        }

        let Some((themes, config)) = pictures else {
            continue;
        };
        let hash = picture_hash(&contents, themes);
        let picture_marker = pictures_cache_folder.join(format!("{file_name}_{hash}"));
        if !fs::exists(&picture_marker).unwrap() {
            remove_outdated(&pictures_cache_folder, file_name);
            let folder = &generated_pictures_folder;
            draw(config, "vhrd", &sch_path, folder, file_name, "");
            draw(config, "vhrd_dark", &sch_path, folder, file_name, "-dark");
            fs::write(&picture_marker, "").unwrap();
            println!("Generated pictures for: {file_name}");
        }
    }

    println!("Cache hits: {cache_hits}");
}

/// The book's folder of test schematic pictures, `docs/assets/schematics`
fn pictures_folder() -> PathBuf {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/assets/schematics");
    fs::create_dir_all(&path).unwrap();
    fs::canonicalize(path).unwrap()
}

/// The netlist exported from `sources/{name}.kicad_sch`, exporting what changed first (once per process, so
/// tests running in parallel don't export at the same time)
pub fn get_netlist_path(name: &str) -> PathBuf {
    static GENERATED: Once = Once::new();
    GENERATED.call_once(|| export(None));
    let generated_netlists_folder = get_parent_folder("generated_netlists").unwrap();
    let mut paths = fs::read_dir(generated_netlists_folder)
        .unwrap()
        .filter_map(|e| {
            let Ok(e) = e else { return None };
            if is_cache_of(e.file_name().to_str().unwrap(), name) {
                Some(e.path())
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    if paths.is_empty() {
        panic!(
            "no netlist for {name}: is there a sources/{name}.kicad_sch, and is kicad-cli installed?"
        );
    } else if paths.len() > 1 {
        panic!("Internal error: more than one cached file for {name}");
    } else {
        paths.remove(0)
    }
}

/// Whether `file` is a cache entry of case `name`: `{name}_{sha256 hex}`, with an extension or none.
/// A plain prefix test would also take the entries of a case whose name extends `name`.
fn is_cache_of(file: &str, name: &str) -> bool {
    let Some(rest) = file.strip_prefix(name).and_then(|r| r.strip_prefix('_')) else {
        return false;
    };
    let hash = rest.split('.').next().unwrap_or("");
    hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit())
}

fn remove_outdated(folder: &Path, file_name: &str) {
    for entry in fs::read_dir(folder).unwrap() {
        let Ok(entry) = entry else { continue };
        if is_cache_of(entry.file_name().to_str().unwrap(), file_name) {
            // println!("Removing outdated netlist for: {:?}", entry.path());
            fs::remove_file(entry.path()).unwrap();
        }
    }
}

#[cfg(target_os = "macos")]
fn kicad_cli_path() -> &'static Path {
    Path::new("/Applications/KiCad/KiCad.app/Contents/MacOS/kicad-cli")
}

#[cfg(not(target_os = "macos"))]
fn kicad_cli_path() -> &'static Path {
    Path::new("kicad-cli")
}

/// Every test schematic: each `<name>.kicad_sch` of `sources` but the project root, and `<name>/<name>.kicad_sch` of
/// a case with a project of its own
fn collect_schematics() -> Vec<PathBuf> {
    let path = get_parent_folder("sources").unwrap();
    fs::read_dir(path)
        .unwrap()
        .filter_map(|e| {
            let Ok(e) = e else { return None };
            if e.path().is_dir() {
                let own = e
                    .path()
                    .join(format!("{}.kicad_sch", e.file_name().to_str()?));
                return own.is_file().then_some(own);
            }
            if e.file_name().to_str() == Some("test_schematics.kicad_sch") {
                // skip root schematic
                return None;
            }
            if Path::new(&e.file_name())
                .extension()
                .and_then(|s| s.to_str())
                == Some("kicad_sch")
            {
                Some(e.path())
            } else {
                None
            }
        })
        .collect()
}

fn get_parent_folder(folder_name: &str) -> io::Result<PathBuf> {
    // let mut path = std::env::current_dir()?;
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut path = manifest_dir
        .parent()
        .ok_or(io::Error::new(
            io::ErrorKind::NotFound,
            "No parent directory found",
        ))?
        .to_path_buf();
    path.push(folder_name);
    fs::create_dir_all(&path)?; // generated_netlists is gitignored, missing on a fresh clone
    fs::canonicalize(path)
}

#[cfg(test)]
mod tests {
    use super::is_cache_of;

    #[test]
    fn cache_entries_match_their_own_case_only() {
        let hash = "c81a96799e85e1396ef0873ddc52c26450f363b394d43acd47f4426a4f65d558";
        assert!(is_cache_of(&format!("io-16_adc_{hash}.net"), "io-16_adc"));
        assert!(is_cache_of(&format!("io-16_adc_{hash}"), "io-16_adc"));
        assert!(!is_cache_of(
            &format!("io-16_adc_other_{hash}.net"),
            "io-16_adc"
        ));
    }
}
