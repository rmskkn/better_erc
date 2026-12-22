//! `LIB-24` Copper pad with no lead of the 3D model over it

use super::model_entries::{board_file, groups_by_index};
use crate::libraries::READ;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::PinId;

pub struct Lib24;

static META: CheckMeta = CheckMeta {
    id: "LIB-24",
    category: "LIB",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Layout, Need::Libraries],
    overlaps: &[],
    params: &[READ],
};

/// Between the pads of a group's verdict
const LIST: &str = ", ";

/// The most pads a message names
const NAMED_MAX: usize = 8;

/// `pad 3`, `pads 1, 2`, `pads 1, 2, 3, 4, 5, 6, 7, 8 and 40 more`
fn named(pads: &[&str]) -> String {
    let shown = pads[..pads.len().min(NAMED_MAX)].join(LIST);
    match pads.len() {
        1 => format!("pad {shown}"),
        n if n <= NAMED_MAX => format!("pads {shown}"),
        n => format!("pads {shown} and {} more", n - NAMED_MAX),
    }
}

impl Check for Lib24 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each front copper pad of a placed footprint with no lead of its shown models over it; one finding per library
    /// footprint over all its parts. Quiet when a model is missing or only partly meshed: the lead may be in the part
    /// that is not there.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let models = cx.footprint_models();
        groups_by_index(cx, |i, _, _| {
            let bare = &models.get(i)?.bare_pads;
            (!bare.is_empty()).then(|| bare.join(LIST))
        })
        .into_iter()
        .map(|g| {
            let bare: Vec<&str> = g.what.split(LIST).collect();
            let shown = &bare[..bare.len().min(NAMED_MAX)];
            let pins: Vec<PinId> = g
                .parts
                .iter()
                .flat_map(|p| b.part(*p).pins.iter().copied())
                .filter(|p| shown.contains(&b.pin(*p).number.as_str()))
                .collect();
            cx.finding(&META)
                .parts(g.parts)
                .related_pins(pins)
                .message(format!(
                    "{} ({}): no lead of the 3D model over {}",
                    g.lib_id,
                    g.refs,
                    named(&bare)
                ))
                .fact("bare pads", &g.what, board_file(cx))
                .input("footprint", &g.lib_id)
                .input("bare", &g.what)
                .fix(
                    "correct the model's offset or rotation in the library footprint, or its pads against the \
                     datasheet",
                )
                .build()
        })
        .collect()
    }
}

inventory::submit!(Registered(&Lib24));

#[cfg(test)]
mod tests {
    use super::*;

    // J1, J2: the model turned by 90°, its leads between the pads. J3: the same model in place (right). J4: a
    // through-hole part whose model has no pin in pad 2. J5: leads through both holes and a longer peg beside them
    // (right). J6: a body and its contact in two models, together over both pads (right). J7: a second model that is
    // missing, so nothing is judged (right).
    #[test]
    fn bare_pad() {
        assert_eq!(
            crate::testing::fingerprints(&Lib24, "lib-24_bare_pad"),
            ["LIB-24:part J1|part J2", "LIB-24:part J4"]
        );
    }

    #[test]
    fn long_lists_are_cut() {
        let pads = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"];
        assert_eq!(named(&pads[..1]), "pad 1");
        assert_eq!(named(&pads[..2]), "pads 1, 2");
        assert_eq!(named(&pads), "pads 1, 2, 3, 4, 5, 6, 7, 8 and 2 more");
    }
}
