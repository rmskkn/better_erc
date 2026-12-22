//! The test schematics in `test_schematics/sources` as cases. A case is `<id>_<slug>.kicad_sch` with its sidecars:
//! a `.theme.json` colour theme, a `.parts.lock.toml` parts snapshot, a `.berc.toml` project file and a `.settings`
//! file of `KEY=VALUE` lines as `--set` takes them. A case that needs a KiCad project of its own lives in a directory `<id>_<slug>/`. The spec
//! test (`tests/schematics.rs`) runs each case against its `.expect.toml`; the book shows each case on its check's
//! page.

use erc_checks::{Report, RunError, RunOptions, run_imported};
use erc_model::{DirFiles, ImportError, ImportOptions, Imported};
use std::fmt;
use std::path::{Path, PathBuf};

/// The directory of the test schematics
pub fn sources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../sources")
}

/// One test schematic with the directory it is in
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Case {
    /// `i2c-3_pull_up_to_nowhere`
    pub name: String,
    pub dir: PathBuf,
}

/// Why a case could not be loaded or run
#[derive(Debug)]
pub enum CaseError {
    /// A file could not be read
    Io(PathBuf, std::io::Error),
    /// The `.theme.json` is no KiCad colour theme
    Theme(String),
    /// The `.parts.lock.toml` does not parse
    Parts(erc_parts::LockError),
    /// A `.settings` line is no setting
    Setting(String),
    Import(ImportError),
    Run(RunError),
}

impl fmt::Display for CaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CaseError::Io(p, e) => write!(f, "{}: {e}", p.display()),
            CaseError::Theme(e) => write!(f, "theme: {e}"),
            CaseError::Parts(e) => write!(f, "parts snapshot: {e}"),
            CaseError::Setting(e) => write!(f, "settings: {e}"),
            CaseError::Import(e) => write!(f, "import: {e}"),
            CaseError::Run(e) => write!(f, "run: {e}"),
        }
    }
}

impl std::error::Error for CaseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CaseError::Io(_, e) => Some(e),
            CaseError::Parts(e) => Some(e),
            CaseError::Import(e) => Some(e),
            CaseError::Run(e) => Some(e),
            CaseError::Theme(_) | CaseError::Setting(_) => None,
        }
    }
}

/// Every case of `sources`, sorted by name: each `<name>.kicad_sch` but the project root, and each directory
/// `<name>/` holding `<name>.kicad_sch`
///
/// # Errors
/// When `sources` cannot be listed.
pub fn cases(sources: &Path) -> Result<Vec<Case>, CaseError> {
    let entries = std::fs::read_dir(sources).map_err(|e| CaseError::Io(sources.to_owned(), e))?;
    let mut cases: Vec<Case> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let n = e.file_name().to_str()?.to_owned();
            let p = e.path();
            if p.is_dir() {
                p.join(format!("{n}.kicad_sch"))
                    .is_file()
                    .then_some(Case { name: n, dir: p })
            } else {
                let stem = n.strip_suffix(".kicad_sch")?;
                // The project root that joins all sheets into one project
                (stem != "test_schematics").then(|| Case {
                    name: stem.to_owned(),
                    dir: sources.to_path_buf(),
                })
            }
        })
        .collect();
    cases.sort();
    Ok(cases)
}

impl Case {
    /// The catalogue id the name starts with, upper case (`I2C-3`)
    pub fn id(&self) -> String {
        self.name
            .split('_')
            .next()
            .unwrap_or(&self.name)
            .to_uppercase()
    }

    /// A file of the case: `<name><suffix>` in its directory (`.kicad_sch`, `.expect.toml`)
    pub fn file(&self, suffix: &str) -> PathBuf {
        self.dir.join(format!("{}{suffix}", self.name))
    }

    /// A sidecar's text, `None` when the case has none
    fn sidecar(&self, suffix: &str) -> Result<Option<String>, CaseError> {
        let path = self.file(suffix);
        match std::fs::read_to_string(&path) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(CaseError::Io(path, e)),
        }
    }

    /// The run options its sidecars give: colour theme, parts snapshot, project file, settings
    ///
    /// # Errors
    /// When a sidecar cannot be read or does not parse.
    pub fn options(&self) -> Result<RunOptions, CaseError> {
        let mut opts = RunOptions::default();
        if let Some(text) = self.sidecar(".theme.json")? {
            let theme = erc_kicad::theme::read(&text).map_err(CaseError::Theme)?;
            opts.config.themes.push(theme);
        }
        if let Some(text) = self.sidecar(".parts.lock.toml")? {
            let file = format!("{}.parts.lock.toml", self.name);
            let lock = erc_parts::PartsLock::parse(&file, &text).map_err(CaseError::Parts)?;
            opts.parts = Some(std::sync::Arc::new(lock));
        }
        if let Some(text) = self.sidecar(".berc.toml")? {
            let file = format!("{}.berc.toml", self.name);
            let mut project = erc_checks::project_file::ProjectFile::parse(&file, &text)
                .map_err(|e| CaseError::Setting(e.to_string()))?;
            project
                .read_linked(&self.dir, &ImportOptions::default())
                .map_err(|e| CaseError::Setting(e.to_string()))?;
            opts.config.overlay(&project.config);
        }
        if let Some(text) = self.sidecar(".settings")? {
            for line in text.lines().filter(|l| !l.trim().is_empty()) {
                let (k, v) = line
                    .split_once('=')
                    .ok_or_else(|| CaseError::Setting(format!("{line}: not KEY=VALUE")))?;
                opts.config
                    .set_text(k.trim(), v.trim())
                    .map_err(CaseError::Setting)?;
            }
            opts.config
                .read_paths(&self.dir)
                .map_err(CaseError::Setting)?;
        }
        if erc_checks::libraries::asked(&opts.config) {
            // The case's own library tables and models, never those of the PC
            opts.libraries = Some(std::sync::Arc::new(
                erc_checks::kicad_libraries::KicadLibraries::with_config(&self.dir, None),
            ));
        }
        Ok(opts)
    }

    /// Every registered check run on the case with its options
    ///
    /// # Errors
    /// When a sidecar or the schematic cannot be read, or the run cannot start.
    pub fn run(&self) -> Result<Report, CaseError> {
        self.run_on(&self.import()?)
    }

    /// The case's schematic, imported as KiCad's project reader does
    ///
    /// # Errors
    /// When the schematic cannot be read.
    pub fn import(&self) -> Result<Imported, CaseError> {
        erc_kicad::project::read(
            &DirFiles(self.dir.clone()),
            &format!("{}.kicad_sch", self.name),
            &ImportOptions::default(),
        )
        .map_err(CaseError::Import)
    }

    /// Every registered check run on the case's imported schematic, with its sidecars
    ///
    /// # Errors
    /// When a sidecar cannot be read, or the run cannot start.
    pub fn run_on(&self, imported: &Imported) -> Result<Report, CaseError> {
        run_imported(imported, &self.options()?).map_err(CaseError::Run)
    }
}
