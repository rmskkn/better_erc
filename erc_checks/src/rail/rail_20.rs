//! `RAIL-20` Reference input without its own decoupling, or from a noisy rail

use super::pin_list;
use super::rail_19::analog_supply_name;
use crate::meta::*;
use crate::required::joined;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{PinUse, named_pins};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_model::part_data::{Required, RequiredKind, RequiredTo};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Rail20;

static META: CheckMeta = CheckMeta {
    id: "RAIL-20",
    category: "RAIL",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Rail20 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The reference pins of MCUs, and those the part data asks a capacitor at, by part and net: no capacitor on the
    /// net, or a switching converter's output with no filter in between
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for ((part, net), reference) in references(cx) {
            let nets = joined(cx, [net], false);
            if undecoupled(cx, part, &nets) {
                out.push(bare(cx, net, &reference));
            } else if let Some(converter) = switching(cx, &nets)
                // RAIL-19 reports the pins it knows by name
                && !reference
                    .pins
                    .iter()
                    .any(|p| analog_supply_name(&cx.board().pin(*p).name))
            {
                out.push(noisy(cx, net, &reference, converter));
            }
        }
        out
    }
}

/// The reference inputs of a part on one net
#[derive(Default)]
struct Reference<'c> {
    pins: Vec<PinId>,
    /// The capacitor its datasheet asks for
    required: Option<&'c Required>,
}

/// Every connected reference input. The reference pin of an amplifier, a translator or a USB bridge is an offset, a
/// supply or a bias, so other parts count only where their data asks for a capacitor to ground at the pin.
fn references<'c>(cx: &'c Ctx) -> BTreeMap<(PartId, NetId), Reference<'c>> {
    let mut out: BTreeMap<(PartId, NetId), Reference<'c>> = BTreeMap::new();
    let input = |pin: PinId| {
        cx.pins().what(pin) == Some(PinUse::Reference) && !is_negative(&cx.board().pin(pin).name)
    };
    let net = |pin: PinId| connected(cx, pin).filter(|n| !cx.power().is_ground(*n));
    for part in cx.components().filter(|p| cx.fitted(*p)) {
        if cx.classes().get(part) != PartClass::Mcu {
            continue;
        }
        for pin in &cx.board().part(part).pins {
            if input(*pin)
                && let Some(net) = net(*pin)
            {
                out.entry((part, net)).or_default().pins.push(*pin);
            }
        }
    }
    for (part, entry) in &cx.part_data().entries {
        let capacitors = entry
            .data
            .required
            .iter()
            .filter(|r| r.kind == RequiredKind::Capacitor && r.to == RequiredTo::Ground);
        for required in capacitors.filter(|_| cx.fitted(*part)) {
            for pin in named_pins(cx.view(), *part, &required.pins) {
                if !input(pin) {
                    continue;
                }
                let Some(net) = net(pin) else { continue };
                let reference = out.entry((*part, net)).or_default();
                reference.required = Some(required);
                if !reference.pins.contains(&pin) {
                    reference.pins.push(pin);
                }
            }
        }
    }
    out
}

/// The low end of a reference, or a reference the part gives out
fn is_negative(name: &str) -> bool {
    let name = name.to_uppercase();
    name.ends_with('-')
        || name.contains("OUT")
        || name
            .split(['/', '_', ' '])
            .any(|word| matches!(word, "VREFN" | "VREFL" | "REFN" | "REFL" | "VREFM" | "REFM"))
}

/// Whether no capacitor is on the reference's nets. A net that also supplies a part is a rail: its capacitors are
/// DEC-1's.
fn undecoupled(cx: &Ctx, part: PartId, nets: &BTreeSet<NetId>) -> bool {
    let b = cx.board();
    let supplies = nets
        .iter()
        .flat_map(|n| net_pins(b, *n))
        .filter(|p| cx.fitted(b.pin(*p).part))
        .any(|p| cx.pins().what(p) == Some(PinUse::Supply));
    let held = nets.iter().any(|n| {
        cx.conduction()
            .edges_at(*n)
            .any(|e| e.part != part && matches!(e.element, Element::Capacitor(_)))
    });
    // A part of no known kind may be the capacitor
    let unknown = nets
        .iter()
        .flat_map(|n| net_pins(b, *n))
        .any(|p| cx.classes().get(b.pin(p).part) == PartClass::Unknown);
    !supplies && !held && !unknown
}

/// The switching converter whose output is one of the nets
fn switching<'c>(cx: &'c Ctx, nets: &BTreeSet<NetId>) -> Option<&'c Converter> {
    nets.iter()
        .filter_map(|n| cx.power_tree().made_by(*n))
        .find(|c| {
            matches!(
                c.kind,
                ConverterKind::Buck
                    | ConverterKind::Boost
                    | ConverterKind::BuckBoost
                    | ConverterKind::Switching
            )
        })
}

fn bare(cx: &Ctx, net: NetId, reference: &Reference) -> Finding {
    let mut f = cx
        .finding(&META)
        .pins(reference.pins.iter().copied())
        .net(net)
        .message(format!(
            "reference input {} on {} has no capacitor: the current it draws at each conversion moves the reference",
            pin_list(cx, &reference.pins),
            cx.board().net(net).name,
        ));
    if let Some(required) = reference.required {
        f = f.fact(
            "capacitor at the reference",
            "required",
            Provenance::Datasheet {
                doc: required.doc.clone(),
            },
        );
    }
    f.fix("the capacitors the datasheet gives for the reference, from the pin to the ground pin beside it")
        .build()
}

fn noisy(cx: &Ctx, net: NetId, reference: &Reference, converter: &Converter) -> Finding {
    let b = cx.board();
    let rail = converter.output.unwrap_or(net);
    cx.finding(&META)
        .pins(reference.pins.iter().copied())
        .net(net)
        .related_parts([converter.part])
        .related_nets([rail])
        .message(format!(
            "reference input {} takes {}, the output of the switching converter {}, with no filter: its ripple is in every conversion",
            pin_list(cx, &reference.pins),
            b.net(rail).name,
            b.part(converter.part).designator,
        ))
        .fix("a reference or a linear regulator for the pin, or a ferrite or a small resistor with the capacitors on the pin's side")
        .build()
}

inventory::submit!(Registered(&Rail20));

#[cfg(test)]
mod tests {
    use super::is_negative;

    #[test]
    fn reference_input_names() {
        for name in ["VREF+", "VREFP", "AREF", "REFIN", "VREF"] {
            assert!(!is_negative(name), "{name}");
        }
        for name in ["VREF-", "VREFN", "ADC_VREFL", "REFOUT"] {
            assert!(is_negative(name), "{name}");
        }
    }

    #[test]
    fn references_without_a_capacitor_or_a_filter() {
        // U1 fed by a reference through R1, its capacitor in front of R1. U2 on the output of the buck converter
        // U3. Right: U4 (a capacitor at the pin), U5 (a ferrite and a capacitor from the same rail), U6 (the pin on
        // the supply net)
        let found = crate::testing::fingerprints(&super::Rail20, "rail-20_reference_inputs");
        assert_eq!(
            found,
            ["RAIL-20:net +3V3|pin U2.1", "RAIL-20:net /VREF_A|pin U1.1",],
            "{found:?}"
        );
    }
}
