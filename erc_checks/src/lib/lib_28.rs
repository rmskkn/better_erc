//! `LIB-28` Footprint with no 3D model shown

use super::model_entries::{board_file, groups};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::connector::is_tag_connect;
use erc_model::layout::{Footprint, Layout};
use erc_model::{PartClass, PartId};

pub struct Lib28;

static META: CheckMeta = CheckMeta {
    id: "LIB-28",
    category: "LIB",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Layout],
    overlaps: &[],
    params: &[],
};

/// Whether the footprint has a pad with copper: not a paste aperture, not a bare hole
fn has_copper(layout: &Layout, f: &Footprint) -> bool {
    f.pads
        .iter()
        .map(|id| layout.pad(*id))
        .any(|p| p.kind != "np_thru_hole" && p.layers.iter().any(|l| l.ends_with(".Cu")))
}

/// Whether every pad with copper is a bare surface pad: no hole for a pin, no paste to solder a part with
fn bare_pads(layout: &Layout, f: &Footprint) -> bool {
    f.pads
        .iter()
        .map(|id| layout.pad(*id))
        .filter(|p| p.kind != "np_thru_hole")
        .all(|p| p.kind != "thru_hole" && !p.layers.iter().any(|l| l.ends_with(".Paste")))
}

/// Whether a body is mounted on the footprint. A footprint or part left out of the BOM (a solder jumper, a logo) is
/// copper only, as are net ties, fiducials, mounting holes, test points of bare pads and the pads a Tag-Connect
/// cable is pressed on.
pub(super) fn has_body(cx: &Ctx, layout: &Layout, part: PartId, f: &Footprint) -> bool {
    let class = cx.classes().get(part);
    !f.attrs.board_only
        && !f.attrs.exclude_from_bom
        && cx.view().flag(part, "in_bom") != Some(false)
        && !class.is_mechanical()
        && class != PartClass::NetTie
        && !(class == PartClass::TestPoint && bare_pads(layout, f))
        && !is_tag_connect(&f.lib_id)
}

impl Check for Lib28 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each placed footprint with copper pads and a body to show that has no model entry, or only hidden ones; one
    /// finding per library footprint over all its parts
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        groups(cx, |part, f| {
            if f.models.iter().any(|m| !m.hide)
                || !has_copper(layout, f)
                || !has_body(cx, layout, part, f)
            {
                return None;
            }
            let what = if f.models.is_empty() {
                "no 3D model"
            } else {
                "every 3D model is hidden"
            };
            Some(what.to_owned())
        })
        .into_iter()
        .map(|g| {
            cx.finding(&META)
                .parts(g.parts)
                .message(format!(
                    "{} ({}): {}, so the part is missing from the 3D view and the STEP export",
                    g.lib_id, g.refs, g.what
                ))
                .fact("models", &g.what, board_file(cx))
                .input("footprint", &g.lib_id)
                .input("models", &g.what)
                .fix(
                    "add a model of the package to the library footprint, or exclude the footprint from the BOM \
                     when nothing is mounted on it",
                )
                .build()
        })
        .collect()
    }
}

inventory::submit!(Registered(&Lib28));

#[cfg(test)]
mod tests {
    // J1, J2: one footprint without a model. J3: a shown model (right). J4: its only model hidden. J5: one of two
    // models hidden (right). J6: no model, excluded from the BOM (right). J7: bare holes only (right). H1: a
    // mounting hole with a plated pad (right). J8: Tag-Connect pads (right). TP1: a bare test pad (right). TP2, TP3:
    // test points with a loop, soldered on an SMD pad and in a hole, without a model.
    #[test]
    fn no_model_shown() {
        assert_eq!(
            crate::testing::fingerprints(&super::Lib28, "lib-28_no_model_shown"),
            [
                "LIB-28:part J1|part J2",
                "LIB-28:part J4",
                "LIB-28:part TP2",
                "LIB-28:part TP3"
            ]
        );
    }
}
