//! `LIB-26` 3D model file not in millimetres

use super::model_entries::{board_file, file_name};
use super::model_files::{parts_by, refs};
use crate::libraries::{ModelFile, READ, in_millimetres};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Lib26;

static META: CheckMeta = CheckMeta {
    id: "LIB-26",
    category: "LIB",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Layout, Need::Libraries],
    overlaps: &[],
    params: &[READ],
};

impl Check for Lib26 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each shown model of a placed footprint whose STEP file has another length unit than the millimetre; one
    /// finding per file over all its parts
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        parts_by(cx, |m| match &m.file {
            ModelFile::Placed { unit, unit_mm, .. } if !in_millimetres(*unit_mm) => {
                Some((m.path.clone(), unit.clone()))
            }
            _ => None,
        })
        .into_iter()
        .map(|((path, unit), parts)| {
            let message = format!(
                "3D model {} of {} is written in {unit}, not in millimetres",
                file_name(&path),
                refs(cx, &parts)
            );
            cx.finding(&META)
                .parts(parts)
                .key(path.as_str())
                .message(message)
                .fact("model", &path, board_file(cx))
                .input("model", &path)
                .input("unit", &unit)
                .fix("export the model again in millimetres")
                .build()
        })
        .collect()
    }
}

inventory::submit!(Registered(&Lib26));

#[cfg(test)]
mod tests {
    // J1, J2: a file in inches. J3: the same body in millimetres (right). J4: a hidden inch model beside a shown one
    // in millimetres (right).
    #[test]
    fn inch_model() {
        assert_eq!(
            crate::testing::fingerprints(&super::Lib26, "lib-26_inch_model"),
            ["LIB-26:part J1|part J2"]
        );
    }
}
