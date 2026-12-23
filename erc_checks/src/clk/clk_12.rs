//! `CLK-12` Active oscillator output into a crystal pin without bypass mode or attenuation

use super::clk_1::is_clock_input;
use super::clk_accuracy::clock_inputs;
use super::clk_parts::crystals;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::supply::caps_to_ground;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, PinId, Unit};
use std::collections::BTreeSet;

pub struct Clk12;

static META: CheckMeta = CheckMeta {
    id: "CLK-12",
    category: "CLK",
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
    params: &[Param {
        name: "load_capacitance",
        default: 1e-11,
        unit: "F",
        doc: "capacitance to ground at a driven crystal pin from which it counts as a crystal's load capacitor",
        choices: &[],
    }],
};

impl Check for Clk12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The crystal inputs that an oscillator drives while parts of a crystal circuit are fitted at the pin: a
    /// crystal, or load capacitors to ground. Capacitors at the oscillator's end of a series resistor are left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.view()
            .fitted_components()
            .filter(|part| cx.classes().get(*part).is_ic())
            .flat_map(|source| {
                clock_inputs(cx, source)
                    .into_iter()
                    .filter(move |pin| {
                        cx.board().pin(*pin).part != source && is_clock_input(cx, *pin)
                    })
                    .filter_map(move |pin| judge(cx, source, pin))
            })
            .collect()
    }
}

/// A series capacitor up to this many times the capacitance to ground behind it divides the clock's level: larger, it
/// only blocks DC
const DIVIDER_MAX: f64 = 10.0;

/// Whether a series capacitor in front of a net makes a divider with the capacitance to ground on it, which brings
/// the clock down to the swing the pin takes
fn is_divided(cx: &Ctx, net: NetId, farads: f64) -> bool {
    cx.conduction().edges_at(net).any(|edge| {
        !cx.power().is_power_net(edge.far(net))
            && matches!(edge.element, Element::Capacitor(Some(series)) if series <= farads * DIVIDER_MAX)
    })
}

/// The finding on a crystal pin that `source`, an oscillator or a chip with a clock output, drives
fn judge(cx: &Ctx, source: PartId, pin: PinId) -> Option<Finding> {
    let b = cx.board();
    let net = b.pin(pin).net?;
    let left: BTreeSet<PartId> = crystals(cx)
        .iter()
        .filter(|crystal| crystal.nets.contains(&net))
        .map(|crystal| crystal.part)
        .collect();
    let caps = caps_to_ground(cx.view(), cx.classes(), cx.power(), net);
    let farads: f64 = caps.iter().filter_map(|c| cx.values().get(*c).value).sum();
    let loaded = farads >= cx.param(&META, "load_capacitance") && !is_divided(cx, net, farads);
    let caps: Vec<PartId> = if loaded { caps } else { Vec::new() };
    if left.is_empty() && caps.is_empty() {
        return None;
    }
    let kind = if cx.classes().get(source) == PartClass::Oscillator {
        "oscillator"
    } else {
        "the clock output of"
    };
    let name = &b.part(source).designator;
    let at = pin_list(cx, &[pin]);
    let mut wrong = Vec::new();
    if !left.is_empty() {
        wrong.push(format!(
            "crystal {} is still fitted on the line",
            designators(cx, left.iter().copied())
        ));
    }
    if loaded {
        wrong.push(format!(
            "{} still loads it with {}",
            designators(cx, caps.iter().copied()),
            format_si(farads, Unit::Farad)
        ));
    }
    let mut finding = cx
        .finding(&META)
        .pin(pin)
        .parts(left)
        .parts(caps.iter().copied())
        .related_parts([source])
        .message(format!(
            "{kind} {name} drives crystal pin {at}, but {}: the clock edges are distorted",
            wrong.join(", and ")
        ))
        .input("load", farads);
    for cap in caps {
        let value = cx.values().get(cap);
        if let Some(source) = &value.source {
            let cap = &b.part(cap).designator;
            finding = finding.fact(cap.as_str(), &value.text, source.clone());
        }
    }
    Some(
        finding
            .fix("the crystal and its load capacitors not fitted, and the crystal oscillator set to bypass in the firmware")
            .build(),
    )
}

inventory::submit!(Registered(&Clk12));

#[cfg(test)]
mod tests {
    #[test]
    fn driven_crystal_pins() {
        // X1 drives a pin with C1 left on it, X2 behind R1 one with C2 and the crystal Y1. Right: X3 with its
        // capacitor not fitted, X4 with C4 at its own end of R2, X5 with 2.2 pF, Y2 with a crystal alone, X6 through
        // the divider of C8 and C9. X7 is coupled by 100 nF, which divides nothing, with C11 left on the pin, and the
        // clock output of U9 drives a pin with C12 left on it
        let found = crate::testing::fingerprints(&super::Clk12, "clk-12_driven_crystal_pin");
        assert_eq!(
            found,
            [
                "CLK-12:part C11|pin U8.3",
                "CLK-12:part C12|pin U10.3",
                "CLK-12:part C1|pin U1.3",
                "CLK-12:part C2|part Y1|pin U2.3"
            ],
            "{found:?}"
        );
    }
}
