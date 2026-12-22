//! Running one check on a test schematic, for the checks' unit tests

use crate::{Check, RunOptions, run_with};
use erc_model::{DirFiles, ImportOptions};
use std::path::Path;

/// The fingerprints of what `check` finds on `test_schematics/sources/<schematic>.kicad_sch`, sorted, with the
/// project file beside it (`<schematic>.berc.toml`) when there is one
pub fn fingerprints(check: &'static dyn Check, schematic: &str) -> Vec<String> {
    fingerprints_with(check, schematic, &with_project(schematic))
}

/// The options of a run with the project file beside the test schematic (`<schematic>.berc.toml`), the defaults
/// without one
pub fn with_project(schematic: &str) -> RunOptions {
    let file = format!("{schematic}.berc.toml");
    let mut opts = RunOptions::default();
    if let Ok(text) = std::fs::read_to_string(case_dir(schematic).join(&file)) {
        let mut project = crate::project_file::ProjectFile::parse(&file, &text).unwrap();
        project
            .read_linked(&case_dir(schematic), &ImportOptions::default())
            .unwrap();
        opts.config.overlay(&project.config);
    }
    if crate::libraries::asked(&opts.config) {
        // The case's own library tables and models, never those of the PC
        opts.libraries = Some(std::sync::Arc::new(
            crate::kicad_libraries::KicadLibraries::with_config(&case_dir(schematic), None),
        ));
    }
    opts
}

/// [`fingerprints`] with these options
pub fn fingerprints_with(
    check: &'static dyn Check,
    schematic: &str,
    opts: &RunOptions,
) -> Vec<String> {
    let report = report_with(check, schematic, opts);
    let mut f: Vec<String> = report
        .findings
        .iter()
        .chain(&report.candidates)
        .map(|f| f.fingerprint_names().to_owned())
        .collect();
    f.sort();
    f
}

/// The directory of a test schematic: `test_schematics/sources/<schematic>/` for a case with a project of its own,
/// else `test_schematics/sources`
fn case_dir(schematic: &str) -> std::path::PathBuf {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    let own = sources.join(schematic);
    if own.join(format!("{schematic}.kicad_sch")).is_file() {
        own
    } else {
        sources
    }
}

/// The design of the test schematic `<schematic>.kicad_sch`, with its board file when it has one
pub fn design(schematic: &str) -> erc_model::Design {
    erc_kicad::project::read(
        &DirFiles(case_dir(schematic)),
        &format!("{schematic}.kicad_sch"),
        &ImportOptions::default(),
    )
    .unwrap()
    .design
}

/// The report of `check` alone on the test schematic `<schematic>.kicad_sch` with these options
pub fn report_with(check: &'static dyn Check, schematic: &str, opts: &RunOptions) -> crate::Report {
    run_with(&[check], &design(schematic), opts).unwrap()
}

/// The fingerprints of what `check` finds on a schematic given as its text, sorted
pub fn fingerprints_of(check: &'static dyn Check, schematic: &str) -> Vec<String> {
    fingerprints_of_with(check, schematic, &RunOptions::default())
}

/// [`fingerprints_of`] with these options
pub fn fingerprints_of_with(
    check: &'static dyn Check,
    schematic: &str,
    opts: &RunOptions,
) -> Vec<String> {
    let report = report_of_with(check, schematic, opts);
    let mut f: Vec<String> = report
        .findings
        .iter()
        .chain(&report.candidates)
        .map(|f| f.fingerprint_names().to_owned())
        .collect();
    f.sort();
    f
}

/// The report of `check` alone on a schematic given as its text
pub fn report_of(check: &'static dyn Check, schematic: &str) -> crate::Report {
    report_of_with(check, schematic, &RunOptions::default())
}

/// [`report_of`] with these options
fn report_of_with(check: &'static dyn Check, schematic: &str, opts: &RunOptions) -> crate::Report {
    let files = erc_model::MemFiles::default().with("sheet.kicad_sch", schematic);
    let imported =
        erc_kicad::project::read(&files, "sheet.kicad_sch", &ImportOptions::default()).unwrap();
    run_with(&[check], &imported.design, opts).unwrap()
}

/// The options of a run with the parts snapshot beside the test schematic (`<schematic>.parts.lock.toml`)
pub fn with_lock(schematic: &str) -> RunOptions {
    let path = case_dir(schematic).join(format!("{schematic}.parts.lock.toml"));
    RunOptions {
        parts: Some(std::sync::Arc::new(
            erc_parts::PartsLock::read(&path).unwrap(),
        )),
        ..RunOptions::default()
    }
}
