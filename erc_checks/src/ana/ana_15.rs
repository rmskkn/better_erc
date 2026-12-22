//! `ANA-15` Shunt and gain leave the output range unused at rated current, or clip below it

use super::analog_path::{SenseAmp, adc_inputs, joined, level, sense_amps, series_ohms};
use super::{connected, shunts};
use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::divider::Divider;
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::system::primary_name;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Ana15;

static META: CheckMeta = CheckMeta {
    id: "ANA-15",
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
        Need::PinRoles,
        Need::PinFunctions,
        Need::Conduction,
        Need::PartDb,
        Need::Project("nets.current"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "min_range_use",
            default: 0.25,
            unit: "",
            doc: "the least share of the ADC's range the rated current should use",
            choices: &[],
        },
        Param {
            name: "max_shunt",
            default: 1.0,
            unit: "ohm",
            doc: "a resistor below this between the sense inputs is a shunt",
            choices: &[],
        },
        Param {
            name: "max_filter",
            default: 1e3,
            unit: "ohm",
            doc: "the most resistance of a filter between the shunt and a sense input, or in a supply",
            choices: &[],
        },
    ],
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Fits,
    Clips,
    Wastes,
}

/// The current through a shunt that the project file states, and the net it states it for
#[derive(Clone, Copy)]
struct Rated {
    amps: f64,
    net: NetId,
}

/// What an amplifier's output does at the rated current
struct Reading<'c> {
    part: PartId,
    ohms: f64,
    rated: Rated,
    gain: f64,
    gain_figure: &'c Figure,
    /// The swing of the output at the rated current
    swing: f64,
    /// The swing there is room for
    room: f64,
    /// The net that ends the room: the amplifier's supply, or the ADC's reference
    top: NetId,
    /// The ADC input that reads the output, when its range is known
    adc: Option<PinId>,
    verdict: Verdict,
}

impl Check for Ana15 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The current-sense amplifiers with a gain in the part data, each on one shunt whose net has a current in the
    /// project file: the output at that current against the room it has. Two amplifiers of different gain on one shunt
    /// are two ranges made on purpose, so a shunt is reported only when all its amplifiers have the same fault.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let all = shunts(cx, cx.param(&META, "max_shunt"));
        let mut by_shunt: BTreeMap<Vec<PartId>, Vec<Option<Reading>>> = BTreeMap::new();
        for amp in sense_amps(cx) {
            if let Some((parts, nets)) = shunt_of(cx, &amp, &all) {
                let reading = read(cx, &amp, &parts, nets, &all);
                by_shunt.entry(parts).or_default().push(reading);
            }
        }
        let mut out = Vec::new();
        for (parts, readings) in by_shunt {
            let Some(readings) = readings.into_iter().collect::<Option<Vec<Reading>>>() else {
                continue;
            };
            let same = readings.windows(2).all(|w| w[0].verdict == w[1].verdict);
            if same {
                out.extend(readings.iter().filter_map(|r| finding(cx, &parts, r)));
            }
        }
        out
    }
}

/// The shunt between the amplifier's inputs, several in parallel as one, and its two nets. Filter resistors before the
/// inputs are passed; two shunts on different nets between them are no clear case.
fn shunt_of(
    cx: &Ctx,
    amp: &SenseAmp,
    all: &[(PartId, NetId, NetId)],
) -> Option<(Vec<PartId>, (NetId, NetId))> {
    let max_shunt = cx.param(&META, "max_shunt");
    let filter = |edge: &Edge| match edge.element {
        Element::Resistor(Some(ohms)) if ohms > 0.0 && ohms < max_shunt => None,
        _ => series_ohms(edge),
    };
    let side = |pin: PinId| {
        let net = connected(cx, Some(pin))?;
        let max_filter = cx.param(&META, "max_filter");
        Some(joined(cx, net, max_filter, false, &filter))
    };
    let (pos, neg) = (side(amp.pos)?, side(amp.neg)?);
    let mut parts = Vec::new();
    let mut pairs = BTreeSet::new();
    for (part, a, b) in all {
        let across = (pos.contains_key(a) && neg.contains_key(b))
            || (pos.contains_key(b) && neg.contains_key(a));
        if across {
            parts.push(*part);
            pairs.insert((*a.min(b), *a.max(b)));
        }
    }
    let mut pairs = pairs.into_iter();
    match (pairs.next(), pairs.next()) {
        (Some(pair), None) => Some((parts, pair)),
        _ => None,
    }
}

/// The stated current of the shunt's nets, the lower when both have one: a rail in front of the shunt may feed more
/// than the shunt. A net that another shunt leaves too shares its current out.
fn rated(
    cx: &Ctx,
    parts: &[PartId],
    nets: (NetId, NetId),
    all: &[(PartId, NetId, NetId)],
) -> Option<Rated> {
    [nets.0, nets.1]
        .into_iter()
        .filter(|n| !cx.power().is_ground(*n))
        .filter(|n| {
            !all.iter()
                .any(|(p, a, b)| (a == n || b == n) && !parts.contains(p))
        })
        .filter_map(|net| {
            let amps = cx.project_net(net)?.current.filter(|i| *i > 0.0)?;
            Some(Rated { amps, net })
        })
        .min_by(|a, b| a.amps.total_cmp(&b.amps))
}

/// The output of an amplifier at the rated current; `None` when a figure it takes is not known
fn read<'c>(
    cx: &'c Ctx,
    amp: &SenseAmp,
    parts: &[PartId],
    nets: (NetId, NetId),
    all: &[(PartId, NetId, NetId)],
) -> Option<Reading<'c>> {
    let rated = rated(cx, parts, nets, all)?;
    let figures = &cx.part_data().get(amp.part)?.data.figures;
    let gain_figure = figures.get("gain")?;
    let gain = gain_figure.typ?;
    let headroom = figures.get("out_headroom")?.max?;
    let siemens: f64 = parts
        .iter()
        .map(|p| cx.values().get(*p).value.map(|ohms| 1.0 / ohms))
        .sum::<Option<f64>>()?;
    let ohms = 1.0 / siemens;
    let out_net = connected(cx, amp.out)?;
    let supply = cx.pins().get(amp.out?)?.supply.as_ref()?.value;
    let max_filter = cx.param(&META, "max_filter");
    let mut top_volts = level(cx, supply, max_filter)? - headroom;
    let mut top = supply;
    let mut adc = None;
    if let Some((pin, net, volts)) = adc_range(cx, out_net) {
        adc = Some(pin);
        if volts < top_volts {
            (top_volts, top) = (volts, net);
        }
    }
    let zero = zero_output(cx, amp)?;
    // The direction of the rated current is not stated: the wider side counts
    let room = (top_volts - zero).max(zero);
    let swing = rated.amps * ohms * gain;
    let verdict = if swing > room {
        Verdict::Clips
    } else if adc.is_some() && swing < room * cx.param(&META, "min_range_use") {
        Verdict::Wastes
    } else {
        Verdict::Fits
    };
    (room > 0.0).then_some(Reading {
        part: amp.part,
        ohms,
        rated,
        gain,
        gain_figure,
        swing,
        room,
        top,
        adc,
        verdict,
    })
}

/// The ADC input that reads the output with the lowest reference, that reference's net and its voltage. `None` when a
/// reference is not known, or when a resistor to a rail or ground scales the signal on the way.
fn adc_range(cx: &Ctx, output: NetId) -> Option<(PinId, NetId, f64)> {
    let inputs = adc_inputs(cx, output);
    let scaled = |net: NetId| {
        cx.conduction().edges_at(net).any(|e| {
            matches!(e.element, Element::Resistor(_)) && cx.power().is_power_net(e.far(net))
        })
    };
    let max_filter = cx.param(&META, "max_filter");
    let mut ranges = Vec::new();
    for input in &inputs {
        if scaled(connected(cx, Some(input.pin))?) {
            return None;
        }
        let volts = level(cx, input.reference_net, max_filter)?;
        ranges.push((input.pin, input.reference_net, volts));
    }
    ranges.into_iter().min_by(|a, b| a.2.total_cmp(&b.2))
}

/// The output voltage at no current: 0 without a reference pin, else the mean of the reference pins
fn zero_output(cx: &Ctx, amp: &SenseAmp) -> Option<f64> {
    if amp.references.is_empty() {
        return Some(0.0);
    }
    let volts = |pin: &PinId| {
        let net = connected(cx, Some(*pin))?;
        if cx.power().is_power_net(net) {
            return level(cx, net, 0.0);
        }
        let divider = Divider::at(cx.view(), cx.classes(), cx.values(), cx.power(), net)?;
        Some(divider.tap_volts(level(cx, divider.top.end, 0.0)?))
    };
    let sum = amp.references.iter().map(volts).sum::<Option<f64>>()?;
    Some(sum / amp.references.len() as f64)
}

fn finding(cx: &Ctx, shunt: &[PartId], r: &Reading) -> Option<Finding> {
    let b = cx.board();
    let who = &b.part(r.part).designator;
    let volts = |v: f64| format_si(v, Unit::Volt);
    let amps = format_si(r.rated.amps, Unit::Ampere);
    let ohms = format_si(r.ohms, Unit::Ohm);
    let shunt_name = designators(cx, shunt.iter().copied());
    let rated_net = &b.net(r.rated.net).name;
    let top = &b.net(r.top).name;
    let ends = format!(
        "{who} with a gain of {} gives {} at the {amps} of {rated_net} through {shunt_name} ({ohms})",
        r.gain,
        volts(r.swing)
    );
    let full = r.room / (r.ohms * r.gain);
    let (message, fix) = match r.verdict {
        Verdict::Fits => return None,
        Verdict::Clips => (
            format!(
                "{ends}, and {top} leaves room for {}: the reading stops at {}",
                volts(r.room),
                format_si(full, Unit::Ampere)
            ),
            format!(
                "a gain below {:.0} or a shunt below {}",
                (r.room / (r.rated.amps * r.ohms)).floor(),
                format_si(r.room / (r.rated.amps * r.gain), Unit::Ohm)
            ),
        ),
        Verdict::Wastes => (
            format!(
                "{ends}, {:.0} % of the {} its ADC input can read: most of the resolution is lost",
                100.0 * r.swing / r.room,
                volts(r.room)
            ),
            format!(
                "a higher gain, up to {:.0} with this shunt, or a larger shunt",
                (r.room / (r.rated.amps * r.ohms)).floor()
            ),
        ),
    };
    let current_source = Provenance::ProjectFile {
        file: cx.config().file.clone().unwrap_or_default(),
        key: format!("nets.{}.current", toml_key(primary_name(rated_net))),
    };
    let mut f = cx
        .finding(&META)
        .parts(shunt.iter().copied())
        .part(r.part)
        .related_nets([r.rated.net, r.top])
        .related_pins(r.adc)
        .message(message)
        .fact(format!("{rated_net} current"), &amps, current_source)
        .fact(
            format!("{who} gain"),
            r.gain,
            Provenance::Datasheet {
                doc: r.gain_figure.doc.clone(),
            },
        );
    if let Some(rail) = cx.power_tree().voltage(r.top) {
        f = f.fact(
            format!("{top} voltage"),
            volts(rail.value.0.nominal),
            rail.source.clone(),
        );
    }
    Some(
        f.input("shunt", r.ohms)
            .input("swing", r.swing)
            .input("room", r.room)
            .fix(fix)
            .build(),
    )
}

inventory::submit!(Registered(&Ana15));

#[cfg(test)]
mod tests {
    #[test]
    fn output_at_rated_current() {
        // On a 3.3 V supply and ADC: U1 (gain 100) gives 5 V at 1 A in 50 mΩ; U2 (gain 20) gives 20 mV at 100 mA in
        // 10 mΩ. Right: U3 (gain 50) gives 2.5 V at 1 A in 50 mΩ, U4 and U5 (gain 20 and 200) are two ranges on one
        // shunt, U6 has no stated current, and U7 gives 20 mV that no known ADC reads
        let found = crate::testing::fingerprints(&super::Ana15, "ana-15_shunt_range");
        assert_eq!(
            found,
            ["ANA-15:part R1|part U1", "ANA-15:part R2|part U2"],
            "{found:?}"
        );
    }
}
