//! `DRAW-6` Wire drawn on top of another wire, or of zero length (left over after a drag)

use super::wire_drawn::{drawn_wires, shared_run};
use super::{at, location, one, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Draw6;

static META: CheckMeta = CheckMeta {
    id: "DRAW-6",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[],
};

impl Check for Draw6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Wires without length, and pairs of wires that share more than a point of one line
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let u = cx.units();
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let sheet = sheet_subject(cx, scene);
            let wires = drawn_wires(scene);
            for (i, (w, item)) in wires.iter().enumerate() {
                if w.segment().is_empty() {
                    out.push(
                        one(cx, &META, scene, item, w.a)
                            .message(format!("{} has no length", at(cx, item, w.a)))
                            .fix("delete it")
                            .build(),
                    );
                    continue;
                }
                for (other, under) in &wires[i + 1..] {
                    let Some(run) = shared_run(w.segment(), other.segment()) else {
                        continue;
                    };
                    let on = if item.name == under.name {
                        "another segment of it"
                    } else {
                        under.name.as_str()
                    };
                    out.push(
                        one(cx, &META, scene, item, run.a)
                            .scene_item(sheet, under)
                            .location(location(scene, under, run.b))
                            .message(format!(
                                "{} is drawn on top of {on} from {} to {}",
                                item.name,
                                u.xy(run.a.x, run.a.y),
                                u.xy(run.b.x, run.b.y)
                            ))
                            .fix("delete the part drawn twice")
                            .build(),
                    );
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw6));

#[cfg(test)]
mod tests {
    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw6, "draw-6_doubled_wire"),
            [
                "DRAW-6:item wire of GND|sheet /",
                "DRAW-6:item wire of IN2|sheet /"
            ]
        );
    }
}
