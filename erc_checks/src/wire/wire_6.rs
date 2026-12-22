//! `WIRE-6` Global label used on one sheet only

use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::names::normalised;
use erc_model::{LabelId, LabelKind, NetId, NetKind, PinId, Provenance, SheetId, Subject};
use std::collections::BTreeSet;

pub struct Wire6;

static META: CheckMeta = CheckMeta {
    id: "WIRE-6",
    category: "WIRE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Drawing],
    overlaps: &[],
    params: &[Param {
        name: "max_edits",
        default: 2.0,
        unit: "",
        doc: "the most letters added, dropped or changed between a label and the similar one named beside it",
        choices: &[],
    }],
};

/// A global label's text that is on one sheet only
struct Alone<'b> {
    text: &'b str,
    label: LabelId,
    sheet: SheetId,
}

/// The global label texts whose labels are all on one sheet
fn alone<'c>(cx: &'c Ctx) -> Vec<Alone<'c>> {
    let b = cx.board();
    let mut out = Vec::new();
    for (text, ids) in &cx.drawing().by_text {
        let globals: Vec<LabelId> = ids
            .iter()
            .copied()
            .filter(|l| b.label(*l).kind == LabelKind::Global)
            .collect();
        let sheets: BTreeSet<SheetId> = globals.iter().map(|l| b.label(*l).sheet).collect();
        if let (Some(label), Some(sheet), 1) = (globals.first(), sheets.first(), sheets.len()) {
            out.push(Alone {
                text,
                label: *label,
                sheet: *sheet,
            });
        }
    }
    out
}

/// The sheet a pin's unit is placed on
fn pin_sheet(cx: &Ctx, pin: PinId) -> SheetId {
    let b = cx.board();
    let p = b.pin(pin);
    let part = b.part(p.part);
    part.units
        .iter()
        .find(|u| u.unit == p.unit)
        .map_or(part.sheet, |u| u.sheet)
}

/// How many letters to add, drop or change to turn one text into the other
fn edits(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let changed = diagonal + usize::from(x != *y);
            diagonal = row[j + 1];
            row[j + 1] = changed.min(diagonal + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

/// Another sheet's lone global label that reads like a misspelling of this one: few edits for its length, and the
/// same digits (`SPI1_CS` and `SPI2_CS` are two signals)
fn similar<'a, 'b>(all: &'a [Alone<'b>], of: &Alone, max: usize) -> Option<&'a Alone<'b>> {
    let digits = |t: &str| -> String { t.chars().filter(char::is_ascii_digit).collect() };
    all.iter()
        .filter(|o| o.sheet != of.sheet && digits(o.text) == digits(of.text))
        .map(|o| (edits(of.text, o.text), o))
        .filter(|(n, o)| {
            let shorter = o.text.chars().count().min(of.text.chars().count());
            *n <= max && n * 3 <= shorter
        })
        .min_by_key(|(n, o)| (*n, o.text))
        .map(|(_, o)| o)
}

/// Whether another net's name is the same but for case, separators and markers: `WIRE-2` reports the pair
fn near_twin(cx: &Ctx, net: NetId, text: &str) -> bool {
    let key = normalised(text);
    cx.board().nets.iter().enumerate().any(|(i, n)| {
        i != net.index()
            && matches!(n.kind, NetKind::Named | NetKind::Power)
            && normalised(&n.name) == key
    })
}

impl Check for Wire6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Global labels on one sheet of a design with several, whose net stays on that sheet. A text that is also
    /// another kind of label (`WIRE-12`), a net with fewer than two pins (`WIRE-1`) and a name with a near twin
    /// (`WIRE-2`) belong to those checks.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        if b.sheets.len() < 2 {
            return Vec::new();
        }
        let max = cx.param(&META, "max_edits") as usize;
        let drawing = cx.drawing();
        let all = alone(cx);
        let mut out = Vec::new();
        for one in &all {
            let other_kind = drawing
                .labels_named(one.text)
                .iter()
                .any(|l| b.label(*l).kind != LabelKind::Global);
            let Some(net) = b.label(one.label).net else {
                continue;
            };
            let pins: Vec<PinId> = net_pins(b, net).collect();
            if other_kind
                || pins.len() < 2
                || pins.iter().any(|p| pin_sheet(cx, *p) != one.sheet)
                || near_twin(cx, net, one.text)
            {
                continue;
            }
            let mut f = cx
                .finding(&META)
                .net(net)
                .subject(Subject::Label(cx.board_id, one.label))
                .message(format!(
                    "the global label `{}` is on sheet {} only: a local label was meant, or the other end has another name",
                    one.text,
                    b.sheet_path(one.sheet)
                ))
                .fix("make it a local label, or give the label on the other sheet the same name");
            if let Some(o) = similar(&all, one, max) {
                f = f.related(Subject::Label(cx.board_id, o.label)).fact(
                    "similar global label",
                    format!("{} on sheet {}", o.text, b.sheet_path(o.sheet)),
                    Provenance::Derived {
                        rule: "a global label on one other sheet only, a few letters apart".into(),
                    },
                );
            }
            out.push(f.build());
        }
        out
    }
}

inventory::submit!(Registered(&Wire6));

#[cfg(test)]
mod tests {
    use super::edits;

    #[test]
    fn global_labels_on_one_sheet() {
        // Quiet: UART_TX on two sheets, FAN_TACH with one pin (WIRE-1)
        assert_eq!(
            crate::testing::fingerprints(&super::Wire6, "wire-6_global_on_one_sheet"),
            [
                "WIRE-6:label LED_STATUS|net LED_STATUS",
                "WIRE-6:label LED_STAT|net LED_STAT",
                "WIRE-6:label VDIV_MID|net VDIV_MID",
            ]
        );
    }

    #[test]
    fn edits_between_names() {
        assert_eq!(edits("LED_STATUS", "LED_STAT"), 2);
        assert_eq!(edits("SDA", "SDA"), 0);
        assert_eq!(edits("SDA", "SCL"), 2);
        assert_eq!(edits("", "SCL"), 3);
    }
}
