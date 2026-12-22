//! `ANA-8` Op-amp input driven beyond its supply with no series resistance

use super::supply_span::{net_range, span_text, tolerant};
use super::{connected, units};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::analog::{AmpPin, amp_pin, amp_supplies};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeMap;

pub struct Ana8;

static META: CheckMeta = CheckMeta {
    id: "ANA-8",
    category: "ANA",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "margin",
            default: 0.5,
            unit: "V",
            doc: "how far beyond its supply an input may go before its clamp diodes conduct",
            choices: &[],
        },
        Param {
            name: "max_input_current",
            default: 10e-3,
            unit: "A",
            doc: "the current an input's clamp diodes take: 10 mA is the usual absolute maximum",
            choices: &[],
        },
        Param {
            name: "max_chain",
            default: 3.0,
            unit: "",
            doc: "the most resistors in series followed from an input to a net of known voltage",
            choices: &[],
        },
    ],
};

/// What an op-amp's description says when its inputs take more than its supply, or its input resistors are inside:
/// without the part's absolute maximum such a part is not judged
const TOLERANT: &[&str] = &[
    "over-the-top",
    "over the top",
    "overvoltage",
    "over-voltage",
    "fault-protected",
    "fault protected",
    "input protection",
    "protected input",
    "difference amplifier",
    "differential amplifier",
    "instrumentation",
    "current sense",
    "current-sense",
];

/// What drives an input: a net of known voltage, and the resistors between
struct Drive {
    net: NetId,
    lo: f64,
    hi: f64,
    source: Provenance,
    resistors: Vec<PartId>,
    ohms: f64,
}

/// The resistor that is the only way on from `net`, with its far net and value; `from` is the resistor the walk came
/// through. Op-amp inputs, capacitors and test points take no DC current; any other part on the net (a second
/// resistor, a clamp, an output) shares or limits what reaches the input, and the net is not judged.
fn way_on(cx: &Ctx, net: NetId, from: Option<PartId>) -> Option<(PartId, NetId, f64)> {
    let b = cx.board();
    let mut way = None;
    for pin in net_pins(b, net) {
        let p = b.pin(pin);
        let class = cx.classes().get(p.part);
        let input = class == PartClass::Opamp
            && amp_pin(&p.name, p.etype.get().copied())
                .is_some_and(|(role, _)| role != AmpPin::Out);
        if !cx.fitted(p.part)
            || Some(p.part) == from
            || input
            || class.is_capacitor()
            || class == PartClass::TestPoint
        {
            continue;
        }
        let pins = &b.part(p.part).pins;
        if way.is_some() || !class.is_resistor() || pins.len() != 2 {
            return None;
        }
        let far = pins
            .iter()
            .find(|q| **q != pin)
            .and_then(|q| b.pin(*q).net)?;
        way = Some((p.part, far, cx.values().get(p.part).value?));
    }
    way
}

/// What drives the input net `input`: its own voltage, or that of the net at the end of a plain resistor chain
fn drive(cx: &Ctx, input: NetId, max_chain: usize) -> Option<Drive> {
    let mut net = input;
    let mut resistors: Vec<PartId> = Vec::new();
    let mut ohms = 0.0;
    loop {
        if let Some((lo, hi, source)) = net_range(cx, net) {
            return Some(Drive {
                net,
                lo,
                hi,
                source,
                resistors,
                ohms,
            });
        }
        if cx.power().is_power_net(net) || resistors.len() >= max_chain {
            return None;
        }
        let (resistor, far, value) = way_on(cx, net, resistors.last().copied())?;
        resistors.push(resistor);
        ohms += value;
        net = far;
    }
}

/// An op-amp's supply: its highest positive and lowest negative supply voltage, `None` where a supply pin's voltage
/// is not known
fn supply(cx: &Ctx, part: PartId) -> (Option<f64>, Option<f64>) {
    let power = cx.power();
    let (pos, neg) = amp_supplies(cx.board(), part);
    let level = |nets: &[NetId], pick: fn(f64, f64) -> f64| -> Option<f64> {
        let volts: Option<Vec<f64>> = nets.iter().map(|n| power.volts(*n)).collect();
        volts?.into_iter().reduce(pick)
    };
    (level(&pos, f64::max), level(&neg, f64::min))
}

/// The input nets of the fitted op-amps, each with its input pins; a net the same op-amp drives stays within its
/// supply and is left out
fn inputs(cx: &Ctx) -> BTreeMap<(PartId, NetId), Vec<PinId>> {
    let b = cx.board();
    let mut out: BTreeMap<(PartId, NetId), Vec<PinId>> = BTreeMap::new();
    for u in units(cx, PartClass::Opamp) {
        for pin in [u.inp, u.inn].into_iter().flatten() {
            let Some(net) = connected(cx, Some(pin)) else {
                continue;
            };
            let own_output = net_pins(b, net).any(|p| {
                let p = b.pin(p);
                p.part == u.part
                    && amp_pin(&p.name, p.etype.get().copied())
                        .is_some_and(|(role, _)| role == AmpPin::Out)
            });
            if !own_output {
                out.entry((u.part, net)).or_default().push(pin);
            }
        }
    }
    out
}

impl Check for Ana8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each input net of a fitted op-amp with a voltage beyond a known supply by more than `margin`, on the net
    /// itself or at the end of a chain of resistors with nothing else on it ([`drive`]), when no resistance or too
    /// little holds the clamp current below `max_input_current`
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let margin = cx.param(&META, "margin");
        let max_current = cx.param(&META, "max_input_current");
        let max_chain = cx.param(&META, "max_chain") as usize;
        let mut out = Vec::new();
        for ((part, net), pins) in inputs(cx) {
            if tolerant(b, part, TOLERANT) {
                continue;
            }
            let (top, bottom) = supply(cx, part);
            if let (Some(top), Some(bottom)) = (top, bottom)
                && top <= bottom
            {
                continue;
            }
            let Some(d) = drive(cx, net, max_chain) else {
                continue;
            };
            let above = top.map(|v| (d.hi - v - margin, v, "above"));
            let below = bottom.map(|v| (v - margin - d.lo, v, "below"));
            let worst = [above, below]
                .into_iter()
                .flatten()
                .filter(|(excess, _, _)| *excess > 0.0)
                .max_by(|x, y| x.0.total_cmp(&y.0));
            let Some((excess, limit, side)) = worst else {
                continue;
            };
            let amps = (d.ohms > 0.0).then(|| excess / d.ohms);
            if amps.is_some_and(|a| a <= max_current) {
                continue;
            }
            let u = &b.part(part).designator;
            let way = if d.resistors.is_empty() {
                String::new()
            } else {
                format!(
                    " through {} ({})",
                    designators(cx, d.resistors.iter().copied()),
                    format_si(d.ohms, Unit::Ohm)
                )
            };
            let harm = match amps {
                Some(a) => format!(
                    "about {} flows through its input clamp, more than {}",
                    format_si(a, Unit::Ampere),
                    format_si(max_current, Unit::Ampere)
                ),
                None => "nothing limits the current through its input clamp, and some parts reverse their \
                         output's phase"
                    .to_owned(),
            };
            let mut f = cx
                .finding(&META)
                .part(part)
                .pins(pins.iter().copied())
                .related_nets([net, d.net])
                .related_parts(d.resistors.iter().copied())
                .message(format!(
                    "{} sees {} from {}{way}, {side} {u}'s supply ({}): {harm}",
                    pin_list(cx, &pins),
                    span_text(d.lo, d.hi),
                    b.net(d.net).name,
                    format_si(limit, Unit::Volt),
                ))
                .fact(
                    format!("voltage of {}", b.net(d.net).name),
                    span_text(d.lo, d.hi),
                    d.source.clone(),
                )
                .fact(
                    "margin",
                    format_si(margin, Unit::Volt),
                    cx.param_source(&META, "margin"),
                );
            if amps.is_some() {
                f = f.fact(
                    "max_input_current",
                    format_si(max_current, Unit::Ampere),
                    cx.param_source(&META, "max_input_current"),
                );
            }
            out.push(
                f.fix("a series resistor sized for the fault voltage (1-10 kΩ within the noise budget), clamps to the rails, or a part with overvoltage-protected inputs")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Ana8));

#[cfg(test)]
mod tests {
    #[test]
    fn inputs_beyond_the_supply() {
        // U1 (+5V): one input straight on +12V, one through R1 (100 Ω); U2 (+5V): one on BIPOLAR (-10 to 10 V) through
        // R3 (0 Ω). Quiet: U2 behind R2 (10 kΩ), U3 (+15V) on +12V, U4 on a divider and on a net of unknown voltage
        let found = crate::testing::fingerprints(&super::Ana8, "ana-8_input_beyond_supply");
        assert_eq!(
            found,
            [
                "ANA-8:part U1|pin U1.3",
                "ANA-8:part U1|pin U1.5",
                "ANA-8:part U2|pin U2.5"
            ],
            "{found:?}"
        );
    }
}
