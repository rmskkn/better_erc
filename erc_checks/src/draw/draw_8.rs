//! `DRAW-8` Reference or value reading vertically

use super::{location, one, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::{Item, ItemKind, Scene};
use erc_model::geometry::DrawnSymbol;

pub struct Draw8;

static META: CheckMeta = CheckMeta {
    id: "DRAW-8",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[],
};

/// The shown Reference and Value of a symbol that read vertically, by name with their items
fn vertical<'s>(
    scene: &'s Scene,
    index: usize,
    s: &'s DrawnSymbol,
) -> Vec<(&'static str, &'s Item)> {
    let turned = |name: &str| {
        s.fields
            .iter()
            .any(|f| f.name == name && !f.hidden && f.text.vertical)
    };
    let item = |name: &str| {
        let full = format!("{} {name}", s.reference);
        scene
            .items
            .iter()
            .find(|i| i.kind == ItemKind::Field && i.owner == Some(index) && i.name == full)
    };
    ["Reference", "Value"]
        .into_iter()
        .filter(|n| turned(n))
        .filter_map(|n| Some((n, item(n)?)))
        .collect()
}

impl Check for Draw8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// One finding per symbol. The name of a power symbol follows its symbol and is not judged.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let sheet = sheet_subject(cx, scene);
            for (i, s) in scene.geometry.symbols.iter().enumerate() {
                if s.power {
                    continue;
                }
                let fields = vertical(scene, i, s);
                let Some(((_, first), rest)) = fields.split_first() else {
                    continue;
                };
                let names: Vec<&str> = fields.iter().map(|(n, _)| *n).collect();
                let verb = if rest.is_empty() { "reads" } else { "read" };
                let start = one(cx, &META, scene, first, first.rect.center());
                let f = rest.iter().fold(start, |f, (_, item)| {
                    f.scene_item(sheet, item)
                        .location(location(scene, item, item.rect.center()))
                });
                out.push(
                    f.message(format!(
                        "{}: {} {verb} vertically",
                        s.reference,
                        names.join(" and ")
                    ))
                    .fix("place the text horizontally: select the part and autoplace its fields (`O`)")
                    .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw8));

#[cfg(test)]
mod tests {
    #[test]
    fn fires_on_its_sheet() {
        // R1 is turned with its fields put back, R5's vertical value is hidden
        assert_eq!(
            crate::testing::fingerprints(&super::Draw8, "draw-8_vertical_fields"),
            [
                "DRAW-8:item R2 Reference|item R2 Value|sheet /",
                "DRAW-8:item R4 Value|sheet /"
            ]
        );
    }
}
