//! `RATE-10` LED current above its maximum forward current

use super::diode_source::{
    Beside, Channels, Rating, Toward, Worst, about, behind, beside, forward_voltage, rail_facts,
    rail_names, rails_of, rating,
};
use super::rate_11_supply::part_number;
use crate::component::SAME_REL;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::value::format_si;
use erc_model::Unit;

pub struct Rate10;

static META: CheckMeta = CheckMeta {
    id: "RATE-10",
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
    overlaps: &["RATE-7"],
    params: &[],
};

impl Check for Rate10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each LED with a maximum forward current and a forward voltage in the part database, between rails of known
    /// voltage with resistors in series: the current at the rails' worst voltages with every transistor in the path
    /// on. An LED at an IC pin is left out, since the pin limits the current too.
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

/// The LED's current over its maximum with the finding on it, when it is above
fn judge(cx: &Ctx, led: &Edge) -> Option<(f64, Finding)> {
    let limit: Rating = rating(cx, led.part, "forward_current_max")?;
    let forward = forward_voltage(cx, led.part)?;
    let Beside {
        siemens,
        same_way: false,
        ..
    } = beside(cx, led)?
    else {
        return None;
    };
    let high = behind(cx, led, led.a, Toward::High, Channels::Conducting)?;
    let low = behind(cx, led, led.b, Toward::Low, Channels::Conducting)?;
    let ohms = high.ohms + low.ohms;
    // Without a resistor nothing here says what limits the current (DRV-17)
    if ohms <= 0.0 {
        return None;
    }
    let amperes = (high.volts - low.volts - forward.value) / ohms - forward.value * siemens;
    if amperes <= limit.value * (1.0 + SAME_REL) {
        return None;
    }
    let b = cx.board();
    let reference = &b.part(led.part).designator;
    let resistors: Vec<_> = high
        .resistors
        .iter()
        .chain(&low.resistors)
        .copied()
        .collect();
    let others: Vec<_> = high.diodes.iter().chain(&low.diodes).copied().collect();
    let mut finding = cx
        .finding(&META)
        .part(led.part)
        .related_parts(resistors.iter().copied())
        .related_parts(others.iter().copied())
        .related_nets(high.rails.iter().copied())
        .message(format!(
            "{reference} ({}) carries about {} from {} through {}, above its maximum forward current of {}",
            part_number(cx, led.part),
            about(amperes, Unit::Ampere),
            rail_names(cx, &high.rails),
            designators(cx, resistors),
            format_si(limit.value, Unit::Ampere)
        ));
    finding = rail_facts(cx, finding, rails_of(&high, &low));
    for part in others {
        if let Some(drop) = forward_voltage(cx, part) {
            let name = &b.part(part).designator;
            finding = finding
                .fact(
                    format!("{name} forward voltage"),
                    format!("{} ({})", format_si(drop.value, Unit::Volt), drop.doc),
                    drop.source,
                )
                .input(format!("{name}.forward_voltage"), drop.value);
        }
    }
    let finding = finding
        .fact(
            format!("{reference} forward voltage"),
            format!("{} ({})", format_si(forward.value, Unit::Volt), forward.doc),
            forward.source,
        )
        .fact(
            "maximum forward current",
            format!("{} ({})", format_si(limit.value, Unit::Ampere), limit.doc),
            limit.source,
        )
        .input(format!("{reference}.forward_voltage"), forward.value)
        .input(format!("{reference}.forward_current_max"), limit.value)
        .input("ohms", ohms)
        .fix("a larger series resistor, or a constant-current driver for a power LED")
        .build();
    Some((amperes / limit.value, finding))
}

inventory::submit!(Registered(&Rate10));

#[cfg(test)]
mod tests {
    use super::Rate10;

    #[test]
    fn leds_with_too_small_a_resistor() {
        // D1 68 Ω on +5V; D3 150 Ω on +12V behind a transistor; D5 and D6 in series on +12V with 150 Ω. Right or not
        // judged: D2 (330 Ω), D4 (at an MCU pin), D7 (no part data), D8 (shares its resistor with D9)
        let found = crate::testing::fingerprints(&Rate10, "rate-10_led_current");
        assert_eq!(
            found,
            [
                "RATE-10:part D1",
                "RATE-10:part D3",
                "RATE-10:part D5",
                "RATE-10:part D6"
            ],
            "{found:?}"
        );
    }
}
