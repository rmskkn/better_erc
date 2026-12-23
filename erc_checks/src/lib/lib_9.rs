//! `LIB-9` Footprint without a pin-1 or polarity mark on silk and fab layers

use super::model_entries::{board_file, groups};
use crate::lay::lay_6_marks::{Turnable, has_orientation, mark_name};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::PartClass;
use erc_model::layout::{Footprint, Layout};

pub struct Lib9;

static META: CheckMeta = CheckMeta {
    id: "LIB-9",
    category: "LIB",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Layout],
    overlaps: &[],
    params: &[],
};

/// What the footprint of a part of this class lacks; `None` where its marks are in place or none is needed. A
/// placement the board's own silk marks beside the pads is left out, and so is a fab layer with nothing on it.
fn lacks(layout: &Layout, f: &Footprint, class: PartClass) -> Option<String> {
    let turnable = Turnable::of(layout, f)?;
    let mark = mark_name(class);
    let silk = turnable.silk_marks(&turnable.silk());
    let on_board = || {
        turnable
            .silk_marks(&turnable.silk_with_board())
            .shown(|p| !turnable.under_body(p))
    };
    let on_silk = if silk.shown(|p| !turnable.under_body(p)) || on_board() {
        None
    } else if silk.shown(|_| true) {
        Some(format!("the {mark} on the silk is under the part's body"))
    } else {
        Some(format!("no {mark} on the silk"))
    };
    let fab = turnable.fab();
    let on_fab = (!fab.is_empty() && !turnable.fab_marks(&fab).shown(|_| true))
        .then(|| format!("no {mark} on the fab layer"));
    let lacking: Vec<String> = on_silk.into_iter().chain(on_fab).collect();
    (!lacking.is_empty()).then(|| lacking.join(", "))
}

impl Check for Lib9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each library footprint of a diode, polarized capacitor, transistor, IC or connector that also fits its pads
    /// turned, whose silk beside the body or whose fab layer looks the same turned: one finding per footprint over
    /// all its parts. A footprint with nothing drawn at all is a stand-in, and one kept out of the BOM is no part.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        groups(cx, |part, f| {
            let class = cx.classes().get(part);
            if f.graphics.is_empty()
                || f.attrs.board_only
                || f.attrs.exclude_from_bom
                || !has_orientation(class)
            {
                return None;
            }
            lacks(layout, f, class)
        })
        .into_iter()
        .map(|g| {
            cx.finding(&META)
                .parts(g.parts)
                .message(format!(
                    "{} ({}): {}, and its pads also take the part turned",
                    g.lib_id, g.refs, g.what
                ))
                .fact("marks", &g.what, board_file(cx))
                .input("footprint", &g.lib_id)
                .input("marks", &g.what)
                .fix(
                    "draw the mark in the library footprint: on the silk outside the body (a chevron or dot at \
                     pin 1, a bar at the cathode, a + at the positive pad), on the fab layer a bevel at pin 1; then \
                     update the board from the library",
                )
                .build()
        })
        .collect()
    }
}

inventory::submit!(Registered(&Lib9));

#[cfg(test)]
mod tests {
    // U1, U2: silk that looks the same turned, a fab bevel. D1: an arrow under the body only. U3: a dot on the silk,
    // none on the fab layer. J1: neither. Right: U4 (dot and bevel), D2 (bar and bevel), J2 (a `1` on the silk), U5
    // (a `1` on the board's own silk), Q1 (three pads: fits one way only), D3 (a bidirectional TVS), J3 (pad 1 of
    // its own shape), U6 (nothing drawn).
    #[test]
    fn footprints_without_marks() {
        let found = crate::testing::fingerprints(&super::Lib9, "lib-9_no_marks");
        assert_eq!(
            found,
            [
                "LIB-9:part D1",
                "LIB-9:part J1",
                "LIB-9:part U1|part U2",
                "LIB-9:part U3"
            ],
            "{found:?}"
        );
    }
}
