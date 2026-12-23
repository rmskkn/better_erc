//! better_erc for C++ hosts: a cxx bridge that runs the checks on an editor's open schematic.
//!
//! [`check`] opens a design file with some of its files replaced by the editor's texts
//! ([`erc_checks::Project::open_edited`]), runs every registered check with the project's settings and returns
//! the findings no waiver covers as [`ffi::Violation`]s. The host's settings ([`ffi::Setting`], `--set` of
//! `berc check`) go over the project file's: an editor passes its default font as `drawing.font`. An error or a
//! panic reaches C++ as a `rust::Error`.

use std::collections::BTreeMap;
use std::fmt;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;

use erc_checks::{CheckError, CheckOptions, Config, Finding, OpenOptions, Project, Units};

#[cxx::bridge(namespace = "berc")]
mod ffi {
    /// A file as the editor holds it, by path relative to the project's directory (`power.kicad_sch`)
    struct EditedFile {
        path: String,
        text: String,
    }

    /// A setting over the project file's, as `berc check --set NAME=VALUE` takes it (`drawing.font`, `IBM Plex Sans`)
    struct Setting {
        name: String,
        value: String,
    }

    /// How bad a violation is, as the check catalogue (or the project's override) rates it
    enum Severity {
        /// The board will not work or gets damaged
        Error,
        /// A risk or a margin that depends on the design
        Warning,
        /// Debug aids, tidiness, conventions
        Suggestion,
        /// Facts worth knowing, nothing to fix
        Info,
    }

    /// The units messages write positions and lengths in: the editor's display units
    enum Units {
        /// Millimetres
        Mm,
        /// Mils
        Mil,
        /// Inches
        Inch,
    }

    /// What a violation is about: `part R1`, `pin R1.2`, `net /I2C/SDA`, `sheet /MCU/`
    struct Subject {
        kind: String,
        name: String,
    }

    /// Where to look: the file relative to the project's directory, what is there, the line (0: unknown) and the
    /// position in millimetres when `has_pos`
    struct Location {
        file: String,
        what: String,
        line: u32,
        has_pos: bool,
        x_mm: f64,
        y_mm: f64,
    }

    /// One finding of a check
    struct Violation {
        /// The catalogue id (`I2C-1`)
        check: String,
        severity: Severity,
        message: String,
        /// How to fix it, empty when the check gives no advice
        fix: String,
        /// The page that explains the check (`docs/checks/i2c/i2c-1.md`)
        explain: String,
        /// Stable across edits that keep the subjects' names: what waivers and baselines key on
        fingerprint: String,
        /// A few characters that name it among this run's findings (`k3f`, shown as `#k3f`); `berc check --only
        /// '#k3f'` and `berc waive DESIGN '#k3f'` find it
        short_id: String,
        /// One of the style checks, which judge only how the drawing looks (`erc_checks::STYLE`): editors group these
        /// apart
        style: bool,
        subjects: Vec<Subject>,
        /// What the message names besides the subjects (`part R302`, a pull-down beside the pull-ups): an editor
        /// points at these too; they are not in the fingerprint
        related: Vec<Subject>,
        locations: Vec<Location>,
    }

    extern "Rust" {
        /// Runs every check on the design file `project` with `edited` in place of those files and `settings`
        /// over the project file's; messages write positions and lengths in `units`, over the project file's
        /// setting
        fn check(
            project: &str,
            edited: &[EditedFile],
            units: Units,
            settings: &[Setting],
        ) -> Result<Vec<Violation>>;

        /// better_erc's version (`0.6.8`)
        fn version() -> String;
    }
}

/// Why a [`check`] produced no violations
#[derive(Debug)]
enum BridgeError {
    /// Opening or checking the design failed
    Check(CheckError),
    /// A check panicked; the message is the panic's
    Panic(String),
    /// The units value is none of the bridge's
    Units(u8),
    /// A setting no check has, or a value it does not take
    Setting(String),
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BridgeError::Check(e) => write!(f, "{e}"),
            BridgeError::Panic(m) => write!(f, "better_erc panicked: {m}"),
            BridgeError::Units(u) => write!(f, "no units {u}: Mm, Mil or Inch"),
            BridgeError::Setting(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for BridgeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            BridgeError::Check(e) => Some(e),
            BridgeError::Panic(_) | BridgeError::Units(_) | BridgeError::Setting(_) => None,
        }
    }
}

fn check(
    project: &str,
    edited: &[ffi::EditedFile],
    units: ffi::Units,
    settings: &[ffi::Setting],
) -> Result<Vec<ffi::Violation>, BridgeError> {
    let units = units_of(units)?;
    let mut config = Config::default();
    for s in settings {
        config
            .set_text(&s.name, &s.value)
            .map_err(BridgeError::Setting)?;
    }
    let edited: BTreeMap<String, Vec<u8>> = edited
        .iter()
        .map(|f| (f.path.clone(), f.text.clone().into_bytes()))
        .collect();
    let run = panic::catch_unwind(AssertUnwindSafe(|| {
        let open = OpenOptions {
            config: config.clone(),
            kicad_font: None,
            font_dirs: Vec::new(),
            boards: None,
        };
        let project = Project::open_edited(Path::new(project), &edited, &open)?;
        let mut opts = CheckOptions::default();
        opts.run.config = config;
        opts.run.config.units = Some(units);
        project.check(&opts)
    }))
    .map_err(|payload| BridgeError::Panic(panic_message(payload.as_ref())))?
    .map_err(BridgeError::Check)?;
    Ok(run
        .report
        .findings
        .iter()
        .filter(|f| !f.waived())
        .map(violation)
        .collect())
}

/// The checks' units for the bridge's; a value C++ made up is an error
fn units_of(units: ffi::Units) -> Result<Units, BridgeError> {
    match units {
        ffi::Units::Mm => Ok(Units::Mm),
        ffi::Units::Mil => Ok(Units::Mil),
        ffi::Units::Inch => Ok(Units::Inch),
        _ => Err(BridgeError::Units(units.repr)),
    }
}

fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

fn violation(f: &Finding) -> ffi::Violation {
    ffi::Violation {
        check: f.check.clone(),
        severity: match f.severity {
            erc_checks::Severity::Error => ffi::Severity::Error,
            erc_checks::Severity::Warning => ffi::Severity::Warning,
            erc_checks::Severity::Suggestion => ffi::Severity::Suggestion,
            erc_checks::Severity::Info => ffi::Severity::Info,
        },
        message: f.message.clone(),
        fix: f.fix.clone().unwrap_or_default(),
        explain: f.explain.clone(),
        fingerprint: f.fingerprint.clone(),
        short_id: f.short_id.clone(),
        style: erc_checks::is_style(&f.check),
        subjects: f.subjects.iter().map(subject).collect(),
        related: f.related.iter().map(subject).collect(),
        locations: f
            .locations
            .iter()
            .map(|l| ffi::Location {
                file: l.file.clone(),
                what: l.what.clone(),
                line: l.line.unwrap_or(0),
                has_pos: l.at.is_some(),
                x_mm: l.at.map_or(0.0, |(x, _)| x),
                y_mm: l.at.map_or(0.0, |(_, y)| y),
            })
            .collect(),
    }
}

fn subject(s: &erc_checks::SubjectRef) -> ffi::Subject {
    ffi::Subject {
        kind: s.kind.clone(),
        name: s.name.clone(),
    }
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "no message".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../test_schematics/sources");

    fn ids(v: &[ffi::Violation]) -> Vec<String> {
        let mut out: Vec<String> = v.iter().map(|v| v.check.clone()).collect();
        out.sort();
        out.dedup();
        out
    }

    #[test]
    fn checks_the_file_on_disk() {
        let main = format!("{SOURCES}/ana-3_shunt_filters.kicad_sch");
        let found = check(&main, &[], ffi::Units::Mm, &[]).unwrap();
        let ids = ids(&found);
        assert!(ids.contains(&"ANA-3".to_owned()), "{ids:?}");
        let ana3 = found.iter().find(|v| v.check == "ANA-3").unwrap();
        let names: Vec<&str> = ana3.subjects.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["R1", "U1"]);
        assert!(
            found.iter().all(|v| v.short_id.len() >= 3),
            "every violation has a short id"
        );
        let again = check(&main, &[], ffi::Units::Mm, &[]).unwrap();
        let short = |vs: &[ffi::Violation]| -> Vec<String> {
            vs.iter().map(|v| v.short_id.clone()).collect()
        };
        assert_eq!(short(&found), short(&again), "the same in a second run");
    }

    #[test]
    fn related_subjects_cross_the_bridge() {
        let main = format!("{SOURCES}/i2c-4_strap_gated_bus.kicad_sch");
        let found = check(&main, &[], ffi::Units::Mm, &[]).unwrap();
        let i2c4 = found.iter().find(|v| v.check == "I2C-4").unwrap();
        let related: Vec<&str> = i2c4.related.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(related, ["R3", "R4"]);
        assert!(!i2c4.fingerprint.contains("R3"), "{}", i2c4.fingerprint);
    }

    #[test]
    fn a_linked_board_finding_has_a_place_on_the_host() {
        let case = "short-5_fixture_short";
        let main = format!("{SOURCES}/{case}/{case}.kicad_sch");
        let found = check(&main, &[], ffi::Units::Mm, &[]).unwrap();
        let short5 = found.iter().find(|v| v.check == "SHORT-5").unwrap();
        let on_host: Vec<(&str, f64, f64)> = short5
            .locations
            .iter()
            .filter(|l| l.file == format!("{case}.kicad_sch") && l.has_pos)
            .map(|l| (l.what.as_str(), l.x_mm, l.y_mm))
            .collect();
        assert_eq!(on_host, [("linked board dut through J1", 25.4, 160.0)]);
    }

    #[test]
    fn edited_text_replaces_the_file() {
        let main = format!("{SOURCES}/ana-3_shunt_filters.kicad_sch");
        let other =
            std::fs::read_to_string(format!("{SOURCES}/ana-10_opamp_feedback.kicad_sch")).unwrap();
        let edited = vec![ffi::EditedFile {
            path: "ana-3_shunt_filters.kicad_sch".to_owned(),
            text: other,
        }];
        let ids = ids(&check(&main, &edited, ffi::Units::Mm, &[]).unwrap());
        assert!(!ids.contains(&"ANA-3".to_owned()), "{ids:?}");
        assert!(ids.contains(&"ANA-10".to_owned()), "{ids:?}");
    }

    #[test]
    fn units_reach_the_messages() {
        let main = format!("{SOURCES}/draw-34_too_close.kicad_sch");
        let message = |units| {
            let found = check(&main, &[], units, &[]).unwrap();
            found
                .iter()
                .find(|v| v.check == "DRAW-34")
                .map(|v| v.message.clone())
                .unwrap()
        };
        assert!(message(ffi::Units::Mm).contains(" mm short"));
        assert!(message(ffi::Units::Mil).contains(" mil short"));
        assert!(message(ffi::Units::Inch).contains(" in short"));
    }

    #[test]
    fn settings_reach_the_run() {
        let main = format!("{SOURCES}/ana-3_shunt_filters.kicad_sch");
        let set = |name: &str, value: &str| ffi::Setting {
            name: name.to_owned(),
            value: value.to_owned(),
        };
        let font = [set("drawing.font", "KiCad Font")];
        assert!(check(&main, &[], ffi::Units::Mm, &font).is_ok());
        let unknown = check(&main, &[], ffi::Units::Mm, &[set("no.such", "1")]);
        assert!(matches!(unknown, Err(BridgeError::Setting(_))));
    }

    #[test]
    fn missing_project_is_an_error() {
        let result = check("/nonexistent/board.kicad_sch", &[], ffi::Units::Mm, &[]);
        assert!(matches!(result, Err(BridgeError::Check(_))));
    }
}
