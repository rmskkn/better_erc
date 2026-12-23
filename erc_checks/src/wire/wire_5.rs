//! `WIRE-5` Power symbol and a signal label with the same name: the signal is silently on the rail

use super::label_ties::{LabelTie, label_tie};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::names::gpio;
use erc_analysis::power::{NameRole, read_name};
use erc_model::{EcadPinType, LabelId, LabelKind, NetId, PartClass, PinId, SheetId, Subject};
use std::collections::BTreeSet;

pub struct Wire5;

static META: CheckMeta = CheckMeta {
    id: "WIRE-5",
    category: "WIRE",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Drawing,
        Need::Geometry,
    ],
    overlaps: &[],
    params: &[],
};

/// Whether a pin's name or its chosen function names the rail (`PA9` used as `OTG_FS_VBUS` on `VBUS`)
fn named_for(cx: &Ctx, pin: PinId, text: &str) -> bool {
    let p = cx.board().pin(pin);
    let word = text.trim_start_matches('+').to_uppercase();
    [Some(p.name.as_str()), p.alt.as_deref()]
        .into_iter()
        .flatten()
        .any(|n| n.to_uppercase().contains(&word))
}

/// Whether a pin carries a signal: a GPIO, or a pin of a digital part that can drive. Supply, enable, sense and
/// passive pins, and the outputs of regulators and amplifiers, are on a rail on purpose.
fn carries_signal(cx: &Ctx, pin: PinId) -> bool {
    let p = cx.board().pin(pin);
    let drives = matches!(
        p.etype.get(),
        Some(
            EcadPinType::Output
                | EcadPinType::Bidirectional
                | EcadPinType::TriState
                | EcadPinType::OpenCollector
                | EcadPinType::OpenEmitter
        )
    );
    if gpio(&p.name).is_some() {
        return drives || p.etype.get() == Some(&EcadPinType::Input);
    }
    let digital = matches!(
        cx.classes().get(p.part),
        PartClass::Mcu
            | PartClass::Soc
            | PartClass::Fpga
            | PartClass::Logic { .. }
            | PartClass::Memory { .. }
            | PartClass::Transceiver { .. }
            | PartClass::Translator { .. }
    );
    let supply = matches!(
        read_name(&p.name, false).role,
        NameRole::Rail(_) | NameRole::Ground(_)
    );
    drives && digital && !supply
}

/// The component pins on a label's wires, on `net`
fn pins_on(cx: &Ctx, on: &LabelTie, sheet: SheetId, net: NetId) -> Vec<PinId> {
    let b = cx.board();
    let mut out = Vec::new();
    for r in &on.tie.pins {
        let symbol = &on.geometry.symbols[r.symbol];
        let numbers = symbol.pins[r.pin].numbers();
        let part = cx.components().find(|p| {
            b.part(*p)
                .units
                .iter()
                .any(|u| u.sheet == sheet && u.uuid == symbol.uuid)
        });
        let Some(part) = part else { continue };
        out.extend(b.part(part).pins.iter().copied().filter(|p| {
            let pin = b.pin(*p);
            numbers.contains(&pin.number) && pin.net == Some(net)
        }));
    }
    out
}

impl Check for Wire5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Local and global labels with the text of a power symbol on the same net, on wires without that symbol, that
    /// reach a signal pin. A name that states a voltage or a ground (`+3V3`, `GND`) is no signal's name.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for (text, ids) in &cx.drawing().by_text {
            let name = read_name(text, false);
            if name.voltage.is_some() || matches!(name.role, NameRole::Ground(_)) {
                continue;
            }
            let rails: BTreeSet<NetId> = ids
                .iter()
                .map(|l| b.label(*l))
                .filter(|l| l.kind.is_power())
                .filter_map(|l| l.net)
                .collect();
            for net in rails {
                let mut labels: Vec<LabelId> = Vec::new();
                let mut signals: Vec<PinId> = Vec::new();
                for id in ids {
                    let l = b.label(*id);
                    let named = matches!(l.kind, LabelKind::Local | LabelKind::Global);
                    if !named || l.net != Some(net) {
                        continue;
                    }
                    let Some(on) = label_tie(cx, *id) else {
                        continue;
                    };
                    if on.has_power_symbol() {
                        continue;
                    }
                    let found: Vec<PinId> = pins_on(cx, &on, l.sheet, net)
                        .into_iter()
                        .filter(|p| carries_signal(cx, *p) && !named_for(cx, *p, text))
                        .collect();
                    if !found.is_empty() {
                        labels.push(*id);
                        signals.extend(found);
                    }
                }
                signals.sort();
                signals.dedup();
                let Some(first) = labels.first() else {
                    continue;
                };
                out.push(
                    cx.finding(&META)
                        .net(net)
                        .subject(Subject::Label(cx.board_id, *first))
                        .pins(signals.iter().copied())
                        .message(format!(
                            "the label `{text}` at {} has the name of a power symbol: the signal is on the rail {}",
                            crate::text::pin_list(cx, &signals),
                            b.net(net).name
                        ))
                        .fix(format!(
                            "name the signal for what it is (`{text}_SENSE`) and keep the rail's name for power symbols"
                        ))
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Wire5));

#[cfg(test)]
mod tests {
    #[test]
    fn stacked_pin_numbers() {
        // PA3 is drawn as one pin with the numbers [1,2]
        assert_eq!(
            crate::testing::fingerprints(&super::Wire5, "wire-5_stacked_pin"),
            ["WIRE-5:label VIO|net VIO|pin U1.1|pin U1.2"]
        );
    }

    #[test]
    fn signal_labels_named_like_a_rail() {
        // Quiet: a label beside its symbol (VSYS), a label on passives and a supply pin (VMOT), a stated voltage
        // (+3V3) and a function named for the rail (VBUS)
        assert_eq!(
            crate::testing::fingerprints(&super::Wire5, "wire-5_signal_named_like_rail"),
            ["WIRE-5:label VBAT|net VBAT|pin U1.3"]
        );
    }
}
