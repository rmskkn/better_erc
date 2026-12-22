//! `LIB-23` 3D model out of the courtyard

use super::model_entries::{board_file, file_name, groups_by_index};
use crate::libraries::{ModelFile, OVERHANG_MAX_MM, READ};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Lib23;

const OVERHANG_MAX: Param = Param {
    name: "overhang_max",
    default: OVERHANG_MAX_MM,
    unit: "mm",
    doc: "how far a model may reach out of the courtyard",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "LIB-23",
    category: "LIB",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Layout, Need::Libraries],
    overlaps: &["LAY-3"],
    params: &[OVERHANG_MAX, READ],
};

impl Check for Lib23 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each shown model that, placed on its footprint and seen from above, reaches out of the courtyard; one finding
    /// per library footprint over all its parts. A footprint without a courtyard is left alone.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let max = cx.param(&META, OVERHANG_MAX.name);
        let models = cx.footprint_models();
        groups_by_index(cx, |i, _, _| {
            let out: Vec<String> = models
                .get(i)?
                .models
                .iter()
                .filter_map(|m| match m.file {
                    ModelFile::Placed {
                        overhang_mm: Some(out),
                        ..
                    } if out > max => Some(format!("{} by {out:.2} mm", file_name(&m.path))),
                    _ => None,
                })
                .collect();
            (!out.is_empty()).then(|| out.join(", "))
        })
        .into_iter()
        .map(|g| {
            cx.finding(&META)
                .parts(g.parts)
                .message(format!(
                    "{} ({}): 3D model reaches out of the courtyard: {}",
                    g.lib_id, g.refs, g.what
                ))
                .fact("out of the courtyard", &g.what, board_file(cx))
                .fact(
                    "overhang_max",
                    format!("{max} mm"),
                    cx.param_source(&META, OVERHANG_MAX.name),
                )
                .input("footprint", &g.lib_id)
                .input("overhang", &g.what)
                .input("overhang_max", max)
                .fix(
                    "correct the model's offset or rotation in the library footprint, or grow the courtyard to the \
                     body",
                )
                .build()
        })
        .collect()
    }
}

inventory::submit!(Registered(&Lib23));

#[cfg(test)]
mod tests {
    // J1, J2: a body 1 mm out of the courtyard at both ends. J3: a body inside it (right). J4: 0.05 mm out, within
    // the tolerance (right). J5: no courtyard to be out of (right).
    #[test]
    fn model_off_courtyard() {
        assert_eq!(
            crate::testing::fingerprints(&super::Lib23, "lib-23_model_off_courtyard"),
            ["LIB-23:part J1|part J2"]
        );
    }
}
