//! `DRAW-9` in the font KiCad draws a text in: two texts that overlap in KiCad's stroke font and stand apart in IBM
//! Plex Sans (a narrower outline font, `erc_kicad/tests/fixtures/fonts`), the font named by the project file, by
//! the caller's settings or as KiCad's default font

use better_erc::{CheckOptions, Config, OpenOptions, Project};
use std::path::{Path, PathBuf};

/// "User switch" at size 3 is 26.3 mm wide in the stroke font and 22.0 mm in IBM Plex Sans; "BOOT" starts 24.5 mm
/// to its right
const SHEET: &str = r#"(kicad_sch (version 20250114) (generator "eeschema") (generator_version "9.0")
(uuid "d0000000-0000-4000-8000-000000000000")
(paper "A4")
(lib_symbols)
(text "User switch" (exclude_from_sim no) (at 100 50 0) (effects (font (size 3 3)) (justify left bottom)) (uuid "d1000000-0000-4000-8000-000000000001"))
(text "BOOT" (exclude_from_sim no) (at 124.5 50 0) (effects (font (size 3 3)) (justify left bottom)) (uuid "d1000000-0000-4000-8000-000000000002"))
(sheet_instances (path "/" (page "1")))
)
"#;

fn scratch(name: &str, project_file: Option<&str>) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("fonts_{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("t.kicad_sch"), SHEET).unwrap();
    if let Some(text) = project_file {
        std::fs::write(dir.join("berc.toml"), text).unwrap();
    }
    dir
}

fn overlaps(dir: &Path, config: Config, kicad_font: Option<&str>) -> usize {
    let open = OpenOptions {
        config,
        kicad_font: kicad_font.map(str::to_owned),
        font_dirs: vec![
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../erc_kicad/tests/fixtures/fonts"),
        ],
        boards: None,
    };
    let project = Project::open_with(&dir.join("t.kicad_sch"), &open, &mut |_| {}).unwrap();
    let mut opts = CheckOptions::default();
    opts.run.only = vec!["DRAW-9".into()];
    let run = project.check(&opts).unwrap();
    run.report.findings.len()
}

fn set(key: &str, value: &str) -> Config {
    let mut c = Config::default();
    c.set_text(key, value).unwrap();
    c
}

#[test]
fn an_overlap_in_the_stroke_font_only() {
    let plain = scratch("plain", None);
    assert_eq!(overlaps(&plain, Config::default(), None), 1);
    assert_eq!(overlaps(&plain, Config::default(), Some("KiCad Font")), 1);
    assert_eq!(
        overlaps(&plain, Config::default(), Some("IBM Plex Sans")),
        0
    );
    assert_eq!(
        overlaps(&plain, set("drawing.font", "IBM Plex Sans"), None),
        0
    );

    let file = scratch("file", Some("[drawing]\nfont = \"IBM Plex Sans\"\n"));
    assert_eq!(overlaps(&file, Config::default(), None), 0);
    // The project file over KiCad's default, the caller's settings over the project file
    assert_eq!(overlaps(&file, Config::default(), Some("KiCad Font")), 0);
    assert_eq!(overlaps(&file, set("drawing.font", "KiCad Font"), None), 1);
}
