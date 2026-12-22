//! `WIRE-4` Hierarchical sheet pin without a matching label inside the sheet, or unconnected on the parent

use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::drawing::Drawing;
use erc_model::{LabelKind, Subject};
use std::collections::BTreeSet;

pub struct Wire4;

static META: CheckMeta = CheckMeta {
    id: "WIRE-4",
    category: "WIRE",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Drawing],
    overlaps: &[],
    params: &[],
};

impl Check for Wire4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet symbol, by exact name: its pins with no hierarchical label inside or nothing attached on the
    /// parent, and the hierarchical labels inside it has no pin for. A symbol in a parent that is itself used
    /// several times is reported once. A root sheet has no symbol, and the labels of a sheet file that was not read
    /// are not known.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let d = cx.drawing();
        // The parent's file, the sheet's name in it, the pin or label name
        let mut seen: BTreeSet<(&str, Option<&str>, &str)> = BTreeSet::new();
        let mut out = Vec::new();
        for id in Drawing::of_kind(b, LabelKind::SheetPin) {
            let pin = b.label(id);
            let no_label = pin.child.is_some() && d.unmatched_sheet_pins.contains(&id);
            let problem = match (no_label, pin.dangling) {
                (true, true) => {
                    "has no hierarchical label of that name inside, and nothing is attached to it on the parent sheet"
                }
                (true, false) => "has no hierarchical label of that name inside",
                (false, true) => "has nothing attached to it on the parent sheet",
                (false, false) => continue,
            };
            let name = pin.child.map(|c| b.sheet(c).name.as_str());
            if !seen.insert((b.sheet(pin.sheet).file.as_str(), name, pin.text.as_str())) {
                continue;
            }
            let sheet = pin.child.unwrap_or(pin.sheet);
            let of = match pin.child {
                Some(c) => format!("sheet {}", b.sheet_path(c)),
                None => format!("a sheet in {}", b.sheet_path(pin.sheet)),
            };
            out.push(
                cx.finding(&META)
                    .subject(Subject::Sheet(cx.board_id, sheet))
                    .subject(Subject::Label(cx.board_id, id))
                    .message(format!("pin `{}` of {of} {problem}", pin.text))
                    .fix(if no_label {
                        "give the label inside and the sheet pin one name (KiCad: Sync Sheet Pins), or delete the stale pin"
                    } else {
                        "wire the sheet pin, or put a no-connect flag on it when the port is left open on purpose"
                    })
                    .build(),
            );
        }
        for id in &d.unmatched_hierarchical {
            let label = b.label(*id);
            let sheet = b.sheet(label.sheet);
            let Some(parent) = sheet.parent else { continue };
            let key = (
                b.sheet(parent).file.as_str(),
                Some(sheet.name.as_str()),
                label.text.as_str(),
            );
            if !seen.insert(key) {
                continue;
            }
            out.push(
                cx.finding(&META)
                    .subject(Subject::Sheet(cx.board_id, label.sheet))
                    .subject(Subject::Label(cx.board_id, *id))
                    .message(format!(
                        "hierarchical label `{}` in sheet {} has no pin of that name on the sheet symbol",
                        label.text,
                        b.sheet_path(label.sheet)
                    ))
                    .fix("import the sheet pin and wire it (KiCad: Sync Sheet Pins), or delete the label")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Wire4));

#[cfg(test)]
mod tests {
    #[test]
    fn sheet_pins() {
        // One driver sheet used twice: MOTOR_L still has the old name FAULT, MOTOR_R's EN is not wired. Its DIAG has
        // a no-connect flag on the parent and stays quiet
        assert_eq!(
            crate::testing::fingerprints(&super::Wire4, "wire-4_sheet_pins"),
            [
                "WIRE-4:label EN|sheet /MOTOR_R/",
                "WIRE-4:label FAULT|sheet /MOTOR_L/",
                "WIRE-4:label nFAULT|sheet /MOTOR_L/",
            ]
        );
    }
}
