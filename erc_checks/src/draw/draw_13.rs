//! `DRAW-13` Hierarchical sheet symbol with input pins on its right side or output pins on its left

use super::{at, location, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::ItemKind;
use erc_model::geometry::{Dir, DrawnSheet, DrawnSheetPin};

pub struct Draw13;

static META: CheckMeta = CheckMeta {
    id: "DRAW-13",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[],
};

/// The sheet's pins of one shape on one side, top to bottom
fn pins_on<'s>(sheet: &'s DrawnSheet, shape: &str, side: Dir) -> Vec<&'s DrawnSheetPin> {
    let on = |p: &&DrawnSheetPin| p.shape == shape && p.side == side;
    let mut pins: Vec<&DrawnSheetPin> = sheet.pins.iter().filter(on).collect();
    pins.sort_by_key(|p| p.at.y);
    pins
}

/// `inputs IN, EN on its right`, or `None` without pins
fn listed(what: &str, pins: &[&DrawnSheetPin], side: Dir) -> Option<String> {
    let names: Vec<&str> = pins.iter().map(|p| p.text.text.as_str()).collect();
    let plural = if pins.len() == 1 { "" } else { "s" };
    let names = names.join(", ");
    (!pins.is_empty()).then(|| format!("{what}{plural} {names} on its {}", side.name()))
}

impl Check for Draw13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// One finding per sheet that holds sheet symbols with an `input` pin on the right edge or an `output` pin on the
    /// left, all of them named. Pins of another shape and pins on the top or bottom edge may sit where they like.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let mut symbols: Vec<String> = Vec::new();
            let mut locations = Vec::new();
            let boxes = scene.items.iter().filter(|i| i.kind == ItemKind::Sheet);
            for item in boxes {
                let Some(sheet) = item.owner.map(|o| &scene.geometry.sheets[o]) else {
                    continue;
                };
                let inputs = pins_on(sheet, "input", Dir::Right);
                let outputs = pins_on(sheet, "output", Dir::Left);
                let Some(first) = inputs.first().or(outputs.first()) else {
                    continue;
                };
                let wrong: Vec<String> = [
                    listed("input", &inputs, Dir::Right),
                    listed("output", &outputs, Dir::Left),
                ]
                .into_iter()
                .flatten()
                .collect();
                symbols.push(format!(
                    "{} has {}",
                    at(cx, item, sheet.rect.min),
                    wrong.join(" and ")
                ));
                locations.push(location(scene, item, first.at));
            }
            if symbols.is_empty() {
                continue;
            }
            let finding = cx
                .finding(&META)
                .subject(sheet_subject(cx, scene))
                .message(symbols.join("; "))
                .fix("move input pins to the left edge and output pins to the right");
            out.push(
                locations
                    .into_iter()
                    .fold(finding, |f, l| f.location(l))
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Draw13));

#[cfg(test)]
mod tests {
    /// Both symbols are in the one finding of their sheet. Inputs left and outputs right, a bidirectional pin on
    /// either side and pins on the top and bottom edges stay quiet.
    #[test]
    fn one_finding_lists_the_symbols_of_a_sheet() {
        let report = crate::testing::report_with(
            &super::Draw13,
            "draw-13_sheet_pin_sides",
            &crate::RunOptions::default(),
        );
        let [finding] = &report.findings[..] else {
            panic!("{:?}", report.findings);
        };
        assert_eq!(finding.fingerprint_names(), "DRAW-13:sheet /");
        let symbols = finding.locations.iter().filter(|l| l.at.is_some());
        assert_eq!(symbols.count(), 2, "{:?}", finding.locations);
        for symbol in ["sheet Backwards at", "sheet Output left at"] {
            assert!(finding.message.contains(symbol), "{}", finding.message);
        }
        assert_eq!(finding.message.matches(" has ").count(), 2);
    }
}
