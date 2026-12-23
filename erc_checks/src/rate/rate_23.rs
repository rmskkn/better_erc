//! `RATE-23` Optocoupler LED current vs its CTR at the load

use super::diode_source::{
    Channels, Rating, Toward, about, behind, beside, forward_voltage, rail_facts, rating,
};
use super::rate_11_supply::{database, part_number};
use super::rate_18_driver::pad_net;
use super::rate_23_led::{End, end};
use crate::component::SAME_REL;
use crate::losses::assumed;
use crate::meta::*;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::value::format_si;
use erc_model::part_data::OptoChannel;
use erc_model::{NetId, PartId, Unit};
use std::collections::BTreeSet;

pub struct Rate23;

static META: CheckMeta = CheckMeta {
    id: "RATE-23",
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
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "low_level",
        default: 0.3,
        unit: "",
        doc: "the share of the supply that a phototransistor's output has to leave across it at most to switch",
        choices: &[],
    }],
};

impl Check for Rate23 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each optocoupler channel of the part database whose LED is driven by a pin or from rails of known voltage
    /// through resistors: the least the LED's datasheet lets it drop and the highest supply give the most current it
    /// gets. That is compared with what the output needs, and the typical current from the rails with the maximum.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            let Some(entry) = cx.part_data().get(part) else {
                continue;
            };
            out.extend(
                entry
                    .data
                    .optocouplers
                    .iter()
                    .filter_map(|channel| judge(cx, part, channel)),
            );
        }
        out
    }
}

/// What is wrong with the LED current
struct Fault {
    amperes: f64,
    /// After the current in the message
    text: String,
    limit: Rating,
    limit_name: &'static str,
    limit_text: String,
    fix: &'static str,
    output: Option<Output>,
}

/// What the output of a phototransistor has to pass
struct Output {
    amperes: f64,
    rails: Vec<(NetId, Toward)>,
    resistors: BTreeSet<PartId>,
}

fn diode(cx: &Ctx, part: PartId, channel: &OptoChannel) -> Option<Edge> {
    let (anode, a) = pad_net(cx, part, &channel.led[0])?;
    let (cathode, b) = pad_net(cx, part, &channel.led[1])?;
    let known = cx
        .conduction()
        .edges_at(a)
        .find(|e| e.part == part && e.element == Element::Diode && e.a == a && e.b == b);
    (a != b).then(|| {
        known.copied().unwrap_or(Edge {
            part,
            element: Element::Diode,
            a,
            b,
            pins: (anode, cathode),
        })
    })
}

/// The least forward voltage the datasheet gives, else the typical one
fn lowest_drop(cx: &Ctx, part: PartId) -> Option<f64> {
    let entry = cx.part_data().get(part)?;
    let figure = entry.data.figures.get("forward_voltage")?;
    figure.min.or(figure.typ)
}

fn judge(cx: &Ctx, part: PartId, channel: &OptoChannel) -> Option<Finding> {
    let led = diode(cx, part, channel)?;
    let across = beside(cx, &led)?;
    if across.same_way {
        return None;
    }
    let high = end(cx, &led, led.a, Toward::High)?;
    let low = end(cx, &led, led.b, Toward::Low)?;
    let ohms = high.ohms + low.ohms;
    if ohms <= 0.0 {
        return None;
    }
    let current = |drop: f64| (high.volts - low.volts - drop) / ohms - drop * across.siemens;
    let typical = forward_voltage(cx, part)?;
    let most = current(lowest_drop(cx, part)?);
    // Without a voltage to light it, the network is not the LED's drive
    if most <= 0.0 {
        return None;
    }
    let from_rails = high.pin.is_none() && low.pin.is_none();
    let fault = from_rails
        .then(|| too_much(cx, part, current(typical.value)))
        .flatten()
        .or_else(|| below_trigger(cx, part, most))
        .or_else(|| below_load(cx, part, channel, most))?;
    Some(report(cx, &led, &high, &low, &typical, fault))
}

fn too_much(cx: &Ctx, part: PartId, amperes: f64) -> Option<Fault> {
    let limit = rating(cx, part, "forward_current_max")?;
    (amperes > limit.value * (1.0 + SAME_REL)).then(|| Fault {
        amperes,
        text: format!(
            "above its maximum forward current of {}",
            format_si(limit.value, Unit::Ampere)
        ),
        limit_text: format_si(limit.value, Unit::Ampere),
        limit_name: "maximum forward current",
        limit,
        fix: "a larger series resistor",
        output: None,
    })
}

fn below_trigger(cx: &Ctx, part: PartId, amperes: f64) -> Option<Fault> {
    let limit = rating(cx, part, "led_trigger_current")?;
    (amperes < limit.value * (1.0 - SAME_REL)).then(|| Fault {
        amperes,
        text: format!(
            "below the {} that turns every part on",
            format_si(limit.value, Unit::Ampere)
        ),
        limit_text: format_si(limit.value, Unit::Ampere),
        limit_name: "LED trigger current",
        limit,
        fix: "a smaller series resistor within the LED's rating, or a transistor to drive it",
        output: None,
    })
}

/// The output at the lowest CTR against its pull resistor
fn below_load(cx: &Ctx, part: PartId, channel: &OptoChannel, amperes: f64) -> Option<Fault> {
    let entry = cx.part_data().get(part)?;
    let figure = entry.data.figures.get("ctr")?;
    let ctr = figure.min?;
    let output = output(cx, part, channel)?;
    let passes = amperes * ctr;
    (passes < output.amperes * (1.0 - SAME_REL)).then(|| Fault {
        amperes,
        text: format!(
            "which at its lowest CTR of {:.0} % passes {}, but {} at its output needs {}",
            ctr * 100.0,
            about(passes, Unit::Ampere),
            designators(cx, output.resistors.iter().copied()),
            about(output.amperes, Unit::Ampere),
        ),
        limit: Rating {
            value: ctr,
            doc: figure.doc.clone(),
            source: database(entry),
        },
        limit_name: "lowest CTR",
        limit_text: format!("{:.0} %", ctr * 100.0),
        fix: "a larger pull resistor at the output, a smaller one at the LED, or a part of a higher CTR bin",
        output: Some(output),
    })
}

fn output(cx: &Ctx, part: PartId, channel: &OptoChannel) -> Option<Output> {
    let [collector, emitter] = channel.transistor.as_ref()?;
    let (c_pin, c) = pad_net(cx, part, collector)?;
    let (e_pin, e) = pad_net(cx, part, emitter)?;
    let transistor = Edge {
        part,
        element: Element::Transistor { control: None },
        a: c,
        b: e,
        pins: (c_pin, e_pin),
    };
    let high = behind(cx, &transistor, c, Toward::High, Channels::Open)?;
    let low = behind(cx, &transistor, e, Toward::Low, Channels::Open)?;
    let ohms = high.ohms + low.ohms;
    let volts = high.volts - low.volts;
    if ohms <= 0.0 || volts <= 0.0 {
        return None;
    }
    let highs = high.rails.iter().map(|n| (*n, Toward::High));
    let lows = low.rails.iter().map(|n| (*n, Toward::Low));
    Some(Output {
        amperes: volts * (1.0 - cx.param(&META, "low_level")) / ohms,
        rails: highs.chain(lows).collect(),
        resistors: high.resistors.union(&low.resistors).copied().collect(),
    })
}

fn report(cx: &Ctx, led: &Edge, high: &End, low: &End, typical: &Rating, fault: Fault) -> Finding {
    let b = cx.board();
    let reference = &b.part(led.part).designator;
    let resistors: BTreeSet<PartId> = high.resistors.union(&low.resistors).copied().collect();
    let pins: Vec<_> = high.pin.into_iter().chain(low.pin).collect();
    let mut sources: Vec<String> = Vec::new();
    match high.pin {
        Some(pin) => sources.push(pin_list(cx, &[pin])),
        None => sources.extend(high.rails.iter().map(|n| b.net(*n).name.clone())),
    }
    let sources: Vec<&str> = sources.iter().map(String::as_str).collect();
    let sink = low
        .pin
        .map(|pin| format!(" into {}", pin_list(cx, &[pin])))
        .unwrap_or_default();
    let amount = if fault.limit_name == "maximum forward current" {
        "about"
    } else {
        "at most"
    };
    let mut finding = cx
        .finding(&META)
        .part(led.part)
        .pin(led.pins.0)
        .related_parts(resistors.iter().copied())
        .related_pins(pins)
        .related_nets(high.rails.iter().copied())
        .message(format!(
            "the LED at {} ({}) gets {amount} {} from {}{sink} through {}, {}",
            pin_list(cx, &[led.pins.0]),
            part_number(cx, led.part),
            about(fault.amperes, Unit::Ampere),
            and_list(&sources),
            designators(cx, resistors),
            fault.text,
        ));
    let highs = high.rails.iter().map(|n| (*n, Toward::High));
    let lows = low.rails.iter().map(|n| (*n, Toward::Low));
    finding = rail_facts(cx, finding, highs.chain(lows))
        .fact(
            format!("{reference} forward voltage"),
            format!("{} ({})", format_si(typical.value, Unit::Volt), typical.doc),
            typical.source.clone(),
        )
        .fact(
            fault.limit_name,
            format!("{} ({})", fault.limit_text, fault.limit.doc),
            fault.limit.source,
        )
        .input("led_ohms", high.ohms + low.ohms)
        .input(format!("{reference}.forward_voltage"), typical.value)
        .input(fault.limit_name, fault.limit.value);
    if let Some(output) = fault.output {
        finding = rail_facts(cx, finding, output.rails)
            .related_parts(output.resistors)
            .fact(
                "RATE-23.low_level",
                cx.param(&META, "low_level"),
                assumed(cx, &META, "low_level"),
            )
            .input("output_current", output.amperes);
    }
    finding.fix(fault.fix).build()
}

inventory::submit!(Registered(&Rate23));

#[cfg(test)]
mod tests {
    use super::Rate23;

    #[test]
    fn leds_with_too_little_or_too_much() {
        // U2: 2.3 mA at a CTR of 50 % against 1 kΩ to +5V; U4: 1.1 mA in a photorelay that needs 5 mA; U6: 94 mA
        // from +5V where 60 mA is the maximum. Right or not judged: U3 (the same LED drive, 10 kΩ at the output),
        // U5 (7 mA in the photorelay), U7 (LED from a connector), U8 (no pull-up on the board)
        let found = crate::testing::fingerprints(&Rate23, "rate-23_optocoupler_drive");
        assert_eq!(
            found,
            [
                "RATE-23:part U2|pin U2.1",
                "RATE-23:part U4|pin U4.1",
                "RATE-23:part U6|pin U6.1",
            ],
            "{found:?}"
        );
    }
}
