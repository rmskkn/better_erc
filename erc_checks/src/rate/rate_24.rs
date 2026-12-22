//! `RATE-24` LED reverse voltage exceeded

use super::diode_source::{
    Behind, Channels, Toward, Worst, about, behind, beside, rail_facts, rail_names, rails_of,
    rating,
};
use super::rate_11_supply::part_number;
use crate::component::SAME_REL;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::value::format_si;
use erc_model::Unit;

pub struct Rate24;

static META: CheckMeta = CheckMeta {
    id: "RATE-24",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Rate24 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each LED with a reverse voltage rating in the part database: how far its cathode can be above its anode, with
    /// the cathode's rails at their highest, the anode's at their lowest and every transistor off
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut worst = Worst::default();
        for led in &cx.conduction().edges {
            if led.element != Element::Diode || !cx.classes().get(led.part).is_led() {
                continue;
            }
            if let Some((share, finding)) = judge(cx, led) {
                worst.add(led.part, share, finding);
            }
        }
        worst.findings()
    }
}

/// The LED's reverse voltage over its rating with the finding on it, when it is above
fn judge(cx: &Ctx, led: &Edge) -> Option<(f64, Finding)> {
    let limit = rating(cx, led.part, "reverse_voltage_max")?;
    let across = beside(cx, led)?;
    if across.other_way {
        return None;
    }
    let high = behind(cx, led, led.b, Toward::High, Channels::Open)?;
    let low = behind(cx, led, led.a, Toward::Low, Channels::Open)?;
    // One rail at both ends is at one voltage at a time
    let one_rail = high
        .rails
        .intersection(&low.rails)
        .any(|n| !cx.power().is_ground(*n));
    if one_rail || held_by_a_diode(cx, led, &high, &low) {
        return None;
    }
    // A resistor across the LED divides with those in series
    let volts = (high.volts - low.volts) / (1.0 + (high.ohms + low.ohms) * across.siemens);
    if volts <= limit.value * (1.0 + SAME_REL) {
        return None;
    }
    let reference = &cx.board().part(led.part).designator;
    let finding = cx
        .finding(&META)
        .part(led.part)
        .related_nets(high.rails.iter().chain(&low.rails).copied())
        .message(format!(
            "{reference} ({}) sees up to {} in reverse, with its cathode at {} and its anode at {}, above its reverse voltage rating of {}",
            part_number(cx, led.part),
            about(volts, Unit::Volt),
            rail_names(cx, &high.rails),
            rail_names(cx, &low.rails),
            format_si(limit.value, Unit::Volt)
        ));
    let finding = rail_facts(cx, finding, rails_of(&high, &low))
        .fact(
            "reverse voltage rating",
            format!("{} ({})", format_si(limit.value, Unit::Volt), limit.doc),
            limit.source,
        )
        .input(format!("{reference}.reverse_voltage_max"), limit.value)
        .input("reverse voltage", volts)
        .fix("a diode antiparallel to the LED, or one in series that blocks the reverse voltage")
        .build();
    Some((volts / limit.value, finding))
}

/// Whether another diode conducts from the cathode's side to the anode's, over the LED or over the LED with its
/// resistor, and so keeps the reverse voltage at its forward drop
fn held_by_a_diode(cx: &Ctx, led: &Edge, high: &Behind, low: &Behind) -> bool {
    low.nets.iter().any(|anode| {
        cx.conduction().edges_at(*anode).any(|e| {
            e != led
                && matches!(
                    e.element,
                    Element::Diode | Element::Zener | Element::BodyDiode
                )
                && e.b == *anode
                && high.nets.contains(&e.a)
        })
    })
}

inventory::submit!(Registered(&Rate24));

#[cfg(test)]
mod tests {
    use super::Rate24;

    #[test]
    fn leds_with_a_high_reverse_voltage() {
        // D1 across a net the project gives -12 V to 12 V; D3 from +3V3 to a transistor's drain pulled up to +24V. Right
        // or not judged: D2 (antiparallel to D4), D5 (a diode across it and its resistor), D7 (+5V against +3V3), D8
        // (pulled up to its own rail), D9 (a resistor across it)
        let found = crate::testing::fingerprints(&Rate24, "rate-24_led_reverse_voltage");
        assert_eq!(found, ["RATE-24:part D1", "RATE-24:part D3"], "{found:?}");
    }
}
