//! `DRAW-5` Diagonal wire segment

use super::one;
use super::wire_drawn::drawn_wires;
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Draw5;

static META: CheckMeta = CheckMeta {
    id: "DRAW-5",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[],
};

impl Check for Draw5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Wires whose ends differ in both x and y, by however little
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let u = cx.units();
        let mut out = Vec::new();
        for scene in cx.scenes() {
            for (w, item) in drawn_wires(scene) {
                if w.a.x == w.b.x || w.a.y == w.b.y {
                    continue;
                }
                out.push(
                    one(cx, &META, scene, item, w.a)
                        .message(format!(
                            "{} runs diagonally from {} to {}",
                            item.name,
                            u.xy(w.a.x, w.a.y),
                            u.xy(w.b.x, w.b.y)
                        ))
                        .fix("draw it as horizontal and vertical segments")
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw5));

#[cfg(test)]
mod tests {
    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw5, "draw-5_diagonal_wire"),
            ["DRAW-5:item wire of R1.2|sheet /"]
        );
    }
}
