//! `LIB-22` 3D model file missing or unreadable

use super::model_entries::board_file;
use super::model_files::{parts_by, refs};
use crate::libraries::{Model, ModelFile, READ};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Lib22;

static META: CheckMeta = CheckMeta {
    id: "LIB-22",
    category: "LIB",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Layout, Need::Libraries],
    overlaps: &[],
    params: &[READ],
};

/// What keeps a model from being shown, one per thing to fix: an unset variable takes every model under it along
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Cause {
    Variable(String),
    NotFound { path: String },
    Unreadable { path: String, why: String },
}

fn cause(m: &Model) -> Option<Cause> {
    let path = m.path.clone();
    match &m.file {
        ModelFile::UnknownVariable(var) => Some(Cause::Variable(var.clone())),
        ModelFile::NotFound => Some(Cause::NotFound { path }),
        ModelFile::Unreadable(why) => Some(Cause::Unreadable {
            path,
            why: why.clone(),
        }),
        ModelFile::NotStep | ModelFile::Placed { .. } => None,
    }
}

impl Cause {
    /// The message, the path or variable it is about, and the fix
    fn told(&self, refs: &str) -> (String, &str, &'static str) {
        match self {
            Cause::Variable(var) => (
                format!("3D models of {refs} not found: nothing sets ${{{var}}} in their path"),
                var,
                "set the variable in KiCad's Configure Paths, or write the path with one that every PC has",
            ),
            Cause::NotFound { path } => (
                format!("3D model of {refs} not found: no file at {path}"),
                path,
                "install the model library, or correct the path in the library footprint",
            ),
            Cause::Unreadable { path, why } => (
                format!("3D model of {refs} is no readable STEP file: {path}: {why}"),
                path,
                "export the model again as STEP",
            ),
        }
    }
}

impl Check for Lib22 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each shown model of a placed footprint whose path does not lead to a STEP file that can be read; one finding
    /// per unset variable, missing path or broken file over all its parts
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        parts_by(cx, cause)
            .into_iter()
            .map(|(cause, parts)| {
                let (message, what, fix) = cause.told(&refs(cx, &parts));
                cx.finding(&META)
                    .parts(parts)
                    // One footprint can miss several models
                    .key(what)
                    .message(message)
                    .fact("model", what, board_file(cx))
                    .input("model", what)
                    .fix(fix)
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Lib22));

#[cfg(test)]
mod tests {
    // J1, J2: a path under a variable nothing sets. J3: no file. J4: a file that is no STEP. J5: a file that is
    // there (right). J6: a hidden model without a file beside one that is there (right). J7: a VRML file,
    // which KiCad shows (right).
    #[test]
    fn missing_model() {
        assert_eq!(
            crate::testing::fingerprints(&super::Lib22, "lib-22_missing_model"),
            ["LIB-22:part J1|part J2", "LIB-22:part J3", "LIB-22:part J4"]
        );
    }

    /// Without `libraries.read` the check is reported as not run, with what would run it
    #[test]
    fn not_run_unless_asked() {
        let report = crate::testing::report_with(
            &super::Lib22,
            "lib-22_missing_model",
            &crate::RunOptions::default(),
        );
        assert!(report.findings.is_empty());
        let not_run = report
            .checks
            .iter()
            .find_map(|c| match &c.status {
                crate::Status::NotRun(n) if c.id == "LIB-22" => Some(n),
                _ => None,
            })
            .unwrap();
        assert!(not_run.hint.contains("libraries.read"), "{}", not_run.hint);
    }
}
