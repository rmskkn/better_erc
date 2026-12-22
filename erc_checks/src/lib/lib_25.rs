//! `LIB-25` 3D model scaled

use super::model_entries::{board_file, groups, shown_models};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::layout::ModelEntry;

pub struct Lib25;

static META: CheckMeta = CheckMeta {
    id: "LIB-25",
    category: "LIB",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Layout],
    overlaps: &[],
    params: &[Param {
        name: "unit_tolerance",
        default: 0.01,
        unit: "ratio",
        doc: "how far a VRML model's scale may be from an exact unit conversion",
        choices: &[],
    }],
};

/// A scale closer to 1 than this is 1 with a rounding error
const ROUNDING: f64 = 1e-6;

/// KiCad reads a VRML file, which states no unit, in tenths of an inch: the scales that make it right for a file
/// drawn in millimetres, inches or metres
const VRML_UNITS: [f64; 3] = [1.0 / 2.54, 10.0, 1000.0 / 2.54];

/// Whether the path names a VRML file
fn is_vrml(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, e)| e.eq_ignore_ascii_case("wrl") || e.eq_ignore_ascii_case("wrz"))
}

/// Whether the entry shows its model at another size than the file's
fn scaled(m: &ModelEntry, tolerance: f64) -> bool {
    let axes = [m.scale.x, m.scale.y, m.scale.z];
    let all_near = |to: f64, within: f64| axes.iter().all(|s| (s / to - 1.0).abs() <= within);
    let converts = is_vrml(&m.path) && VRML_UNITS.iter().any(|u| all_near(*u, tolerance));
    !all_near(1.0, ROUNDING) && !converts
}

impl Check for Lib25 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each shown model of a placed footprint with a scale other than 1, unless the scale is the unit conversion of
    /// a VRML file; one finding per library footprint over all its parts
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let tolerance = cx.param(&META, "unit_tolerance");
        groups(cx, |_, f| {
            shown_models(f, |m| m.scale, |m| scaled(m, tolerance))
        })
        .into_iter()
        .map(|g| {
            cx.finding(&META)
                .parts(g.parts)
                .message(format!(
                    "{} ({}): 3D model scaled, so it is not shown at the size it was drawn: {}",
                    g.lib_id, g.refs, g.what
                ))
                .fact("scale", &g.what, board_file(cx))
                .input("footprint", &g.lib_id)
                .input("scale", &g.what)
                .fix("use a model of the actual package at scale 1")
                .build()
        })
        .collect()
    }
}

inventory::submit!(Registered(&Lib25));

#[cfg(test)]
mod tests {
    // J1, J2: one footprint, STEP model scaled by 1.25. J3: scale 1 (right). J4: a VRML model in millimetres,
    // scaled by 0.3937 (right). J5: a VRML model scaled on one axis differently. J6: a hidden scaled model beside a
    // shown one at scale 1 (right). J7: a STEP model scaled by 0.3937, though a STEP file states its unit.
    #[test]
    fn scaled_model() {
        assert_eq!(
            crate::testing::fingerprints(&super::Lib25, "lib-25_scaled_model"),
            ["LIB-25:part J1|part J2", "LIB-25:part J5", "LIB-25:part J7"]
        );
    }
}
