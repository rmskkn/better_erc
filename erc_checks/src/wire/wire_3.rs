//! `WIRE-3` Label not attached to a wire or pin

use crate::meta::*;
use crate::{Ctx, Finding, Location};
use erc_analysis::drawing::Drawing;
use erc_analysis::scene::ItemKind;
use erc_model::Subject;
use std::collections::BTreeSet;

pub struct Wire3;

static META: CheckMeta = CheckMeta {
    id: "WIRE-3",
    category: "WIRE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Drawing, Need::Geometry],
    overlaps: &[],
    params: &[],
};

impl Check for Wire3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet file, the local, global, hierarchical and directive labels whose anchor touches nothing at all. A
    /// power symbol is a symbol, not a label, and a sheet pin is WIRE-4's.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let dangling: BTreeSet<_> = Drawing::dangling(b)
            .map(|id| b.label(id))
            .map(|l| (l.sheet, l.kind, l.at))
            .collect();
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let Some(sheet) = scene.sheet else { continue };
            let subject = Subject::Sheet(cx.board_id, sheet);
            let items = scene.items.iter().filter(|i| i.kind == ItemKind::Label);
            for (l, item) in scene.geometry.labels.iter().zip(items) {
                if !dangling.contains(&(sheet, l.kind, Some(l.at))) {
                    continue;
                }
                out.push(
                    cx.finding(&META)
                        .subject(subject)
                        .scene_item(subject, item)
                        .location(Location {
                            file: scene.geometry.file.clone(),
                            what: item.name.clone(),
                            line: item.line,
                            at: Some((l.at.x as f64 / 1e6, l.at.y as f64 / 1e6)),
                            related: None,
                        })
                        .message(format!(
                            "{} label `{}` touches no wire and no pin: it has no effect on the nets",
                            l.kind.name(),
                            l.text.text
                        ))
                        .fix("move the label's anchor onto the wire or pin it belongs to, or delete it")
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Wire3));

#[cfg(test)]
mod tests {
    #[test]
    fn dangling_labels() {
        // On a wire's end, on its middle and on a pin: attached. The two `TWICE` labels are two findings
        assert_eq!(
            crate::testing::fingerprints(&super::Wire3, "wire-3_dangling_labels"),
            [
                "WIRE-3:item label CAN_STB|sheet /",
                "WIRE-3:item label GLOB|sheet /",
                "WIRE-3:item label PORT|sheet /",
                "WIRE-3:item label TWICE|sheet /",
                "WIRE-3:item label TWICE|sheet /",
            ]
        );
    }
}
