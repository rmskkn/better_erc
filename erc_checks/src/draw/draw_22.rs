//! `DRAW-22` Reference designator hidden on a placed part

use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::PartId;
use erc_model::geometry::DrawnSymbol;
use std::collections::BTreeMap;

pub struct Draw22;

static META: CheckMeta = CheckMeta {
    id: "DRAW-22",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry, Need::PartClasses],
    overlaps: &[],
    params: &[],
};

/// The part a symbol places, when a reader needs its reference: not a power symbol, a symbol without pins (a logo,
/// a fiducial), a part left off the board, a mounting hole, or a part not annotated yet
fn named_part(cx: &Ctx, s: &DrawnSymbol) -> Option<PartId> {
    if s.power || s.pins.is_empty() || s.reference.ends_with('?') {
        return None;
    }
    let b = cx.board();
    let part = b.part_by_designator(&s.reference)?;
    (b.is_component(part) && !cx.classes().get(part).is_mechanical()).then_some(part)
}

/// Whether the symbol has a Reference field and hides it
fn hides_reference(s: &DrawnSymbol) -> bool {
    let mut fields = s.fields.iter();
    fields
        .find(|f| f.name == "Reference")
        .is_some_and(|f| f.hidden)
}

impl Check for Draw22 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// One finding per part, naming the units that hide it when the part has several
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut hidden: BTreeMap<PartId, Vec<u32>> = BTreeMap::new();
        for s in cx.scenes().iter().flat_map(|c| &c.geometry.symbols) {
            if !hides_reference(s) {
                continue;
            }
            if let Some(part) = named_part(cx, s) {
                hidden.entry(part).or_default().push(s.unit);
            }
        }
        hidden
            .into_iter()
            .map(|(p, mut units)| {
                let part = b.part(p);
                let on = if part.units.len() > 1 {
                    units.sort_unstable();
                    let units: Vec<String> = units.iter().map(u32::to_string).collect();
                    format!(" on unit {}", units.join(", "))
                } else {
                    String::new()
                };
                cx.finding(&META)
                    .part(p)
                    .message(format!(
                        "{}: the reference designator is hidden{on}",
                        part.designator
                    ))
                    .fix("show the symbol's Reference field")
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Draw22));

#[cfg(test)]
mod tests {
    #[test]
    fn fires_on_its_sheet() {
        // H1 is a mounting hole, LOGO1 has no pins, and power symbols hide theirs
        assert_eq!(
            crate::testing::fingerprints(&super::Draw22, "draw-22_hidden_reference"),
            ["DRAW-22:part R2"]
        );
    }
}
