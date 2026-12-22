//! `LIB-27` 3D model turned by an odd angle

use super::model_entries::{board_file, groups, shown_models};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::footprint::deg360;
use erc_model::layout::ModelEntry;

pub struct Lib27;

static META: CheckMeta = CheckMeta {
    id: "LIB-27",
    category: "LIB",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Layout],
    overlaps: &[],
    params: &[],
};

/// Whether the entry turns its model by something else than right angles, to a millionth of a degree
fn odd(m: &ModelEntry) -> bool {
    [m.rotate.x, m.rotate.y, m.rotate.z]
        .iter()
        .any(|d| deg360(*d) % 90.0 != 0.0)
}

impl Check for Lib27 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each shown model of a placed footprint turned about some axis by an angle that is not a multiple of 90°; one
    /// finding per library footprint over all its parts
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        groups(cx, |_, f| shown_models(f, |m| m.rotate, odd))
            .into_iter()
            .map(|g| {
                cx.finding(&META)
                    .parts(g.parts)
                    .message(format!(
                        "{} ({}): 3D model turned by an angle that is not a multiple of 90°: {}",
                        g.lib_id, g.refs, g.what
                    ))
                    .fact("rotate", &g.what, board_file(cx))
                    .input("footprint", &g.lib_id)
                    .input("rotate", &g.what)
                    .fix(
                        "turn the model by right angles in the library footprint, or rotate the footprint on the \
                         board instead",
                    )
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Lib27));

#[cfg(test)]
mod tests {
    // J1, J2: one footprint, its model turned by 45° about z. J3: turned by -90° and 270° (right). J4: the second of
    // two models turned by 89.5° about x. J5: a hidden model turned by 45° beside a shown one that is not (right).
    #[test]
    fn turned_model() {
        assert_eq!(
            crate::testing::fingerprints(&super::Lib27, "lib-27_turned_model"),
            ["LIB-27:part J1|part J2", "LIB-27:part J4"]
        );
    }
}
