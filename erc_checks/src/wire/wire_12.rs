//! `WIRE-12` Same label text in different scopes

use super::label_ties::label_tie;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_model::{LabelId, LabelKind, NetId, SheetId, Subject};
use std::collections::{BTreeMap, BTreeSet};

pub struct Wire12;

static META: CheckMeta = CheckMeta {
    id: "WIRE-12",
    category: "WIRE",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Drawing, Need::Geometry],
    overlaps: &[],
    params: &[],
};

/// What a label is called in a message
fn called(kind: LabelKind) -> &'static str {
    match kind {
        LabelKind::Local => "local label",
        LabelKind::Global => "global label",
        LabelKind::Hierarchical => "hierarchical label",
        LabelKind::SheetPin => "sheet pin",
        LabelKind::Power => "power symbol",
        LabelKind::LocalPower => "local power symbol",
        LabelKind::Directive => "directive label",
    }
}

/// `local label on /Sensor/`: the kinds and sheets of these labels
fn places(cx: &Ctx, labels: &[LabelId]) -> String {
    let b = cx.board();
    let mut out: Vec<String> = Vec::new();
    for id in labels {
        let l = b.label(*id);
        let place = format!("{} on {}", called(l.kind), b.sheet_path(l.sheet));
        if !out.contains(&place) {
            out.push(place);
        }
    }
    and_list(&out)
}

/// The labels of one text whose names reach every sheet
struct Everywhere {
    labels: Vec<LabelId>,
    nets: BTreeSet<NetId>,
    /// The sheets they are drawn on
    sheets: BTreeSet<SheetId>,
    /// The sheets with a global label among them
    label_sheets: BTreeSet<SheetId>,
}

impl Everywhere {
    fn of(cx: &Ctx, labels: &[LabelId]) -> Everywhere {
        let b = cx.board();
        let mut out = Everywhere {
            labels: Vec::new(),
            nets: BTreeSet::new(),
            sheets: BTreeSet::new(),
            label_sheets: BTreeSet::new(),
        };
        for id in labels {
            let l = b.label(*id);
            let Some(net) = l.net else { continue };
            if l.dangling || !matches!(l.kind, LabelKind::Global | LabelKind::Power) {
                continue;
            }
            out.labels.push(*id);
            out.nets.insert(net);
            out.sheets.insert(l.sheet);
            if l.kind == LabelKind::Global {
                out.label_sheets.insert(l.sheet);
            }
        }
        out
    }
}

/// A finding on labels apart from the net their text names everywhere
fn apart(cx: &Ctx, text: &str, all: &Everywhere, labels: &[LabelId]) -> Finding {
    let b = cx.board();
    let nets: BTreeSet<NetId> = labels.iter().filter_map(|l| b.label(*l).net).collect();
    let names: Vec<&str> = all
        .nets
        .iter()
        .chain(&nets)
        .map(|n| b.net(*n).name.as_str())
        .collect();
    cx.finding(&META)
        .nets(all.nets.iter().copied())
        .nets(nets.iter().copied())
        .subject(Subject::Label(cx.board_id, labels[0]))
        .message(format!(
            "`{text}` is a {} and a {}: separate nets of one name ({})",
            places(cx, &all.labels),
            places(cx, labels),
            and_list(&names)
        ))
        .fix("one scope per name: a global label or power symbol on every sheet where one net is meant, another name where two are")
        .build()
}

/// A finding on labels that KiCad joins with the global label of their sheet by the text alone
fn joined(cx: &Ctx, text: &str, all: &Everywhere, labels: &[LabelId]) -> Finding {
    cx.finding(&META)
        .severity(Severity::Warning)
        .nets(all.nets.iter().copied())
        .subject(Subject::Label(cx.board_id, labels[0]))
        .message(format!(
            "`{text}` is a {} and a {}, not wired together: KiCad joins them by name, other tools keep them apart",
            places(cx, &all.labels),
            places(cx, labels)
        ))
        .fix("use the global label at both places, or give the local signal a name of its own")
        .build()
}

impl Check for Wire12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Texts of global labels and power symbols that also name something narrower: a local label (or local power
    /// symbol) on another net, a sheet pin on another net beside the global name, or a label joined to the global
    /// label of its sheet by the text alone. A label joined to a power symbol that way is `WIRE-5`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut sheet_pins: BTreeMap<&str, Vec<LabelId>> = BTreeMap::new();
        for (i, l) in b.labels.iter().enumerate() {
            if l.kind == LabelKind::SheetPin {
                sheet_pins
                    .entry(l.text.as_str())
                    .or_default()
                    .push(LabelId::from_index(i));
            }
        }
        let mut out = Vec::new();
        for (text, ids) in &cx.drawing().by_text {
            let all = Everywhere::of(cx, ids);
            if all.labels.is_empty() {
                continue;
            }
            let (mut separate, mut by_name) = (Vec::new(), Vec::new());
            let pins = sheet_pins.get(text.as_str()).into_iter().flatten();
            for id in ids.iter().chain(pins) {
                let l = b.label(*id);
                let Some(net) = l.net else { continue };
                if l.dangling {
                    continue;
                }
                let same_net = all.nets.contains(&net);
                match l.kind {
                    LabelKind::Local | LabelKind::LocalPower if !same_net => separate.push(*id),
                    LabelKind::SheetPin if !same_net && all.sheets.contains(&l.sheet) => {
                        separate.push(*id);
                    }
                    LabelKind::Local | LabelKind::Hierarchical
                        if same_net
                            && all.label_sheets.contains(&l.sheet)
                            && label_tie(cx, *id).is_some_and(|t| {
                                !t.has_global_label() && !t.has_power_symbol()
                            }) =>
                    {
                        by_name.push(*id);
                    }
                    _ => {}
                }
            }
            if !separate.is_empty() {
                out.push(apart(cx, text, &all, &separate));
            } else if !by_name.is_empty() {
                out.push(joined(cx, text, &all, &by_name));
            }
        }
        out
    }
}

inventory::submit!(Registered(&Wire12));

#[cfg(test)]
mod tests {
    #[test]
    fn one_text_in_two_scopes() {
        // Quiet: UART_TX global on both sheets, LED local on both, IRQ local and global on one wire
        assert_eq!(
            crate::testing::fingerprints(&super::Wire12, "wire-12_two_scopes"),
            [
                "WIRE-12:label +3V3|net +3V3|net /Sensor/+3V3",
                "WIRE-12:label ALERT|net /Sensor/ALERT|net ALERT",
                "WIRE-12:label RESET|net RESET",
                "WIRE-12:label SDA|net /Sensor/SDA|net SDA",
            ]
        );
    }
}
