//! `ANA-7` Op-amp output that stops short of the level it has to reach

use super::adc_levels::may_be_analog;
use super::ana_6::outside;
use super::ana_amp_levels::{
    datasheet, dc_level, figure_max, is_used, rail_end, rail_range, supplies, with_rails,
};
use super::{connected, units};
use crate::lvl::level_links::rail;
use crate::meta::*;
use crate::text::{and_list, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::analog::AmpUnit;
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Ana7;

static META: CheckMeta = CheckMeta {
    id: "ANA-7",
    category: "ANA",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PinThresholds,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "shortfall",
            default: 0.025,
            unit: "V",
            doc: "how much of the wanted output range may be out of reach: a good rail-to-rail output stops about 20 mV short",
            choices: &[],
        },
        Param {
            name: "ttl_high",
            default: 2.0,
            unit: "V",
            doc: "the level that certainly reads high on an input whose thresholds are not known",
            choices: &[],
        },
    ],
};

/// Why an output has to reach a level
enum Wanted {
    /// The stage makes it from the levels on these nets
    Stage(BTreeSet<NetId>),
    /// This input reads high from there on
    Input(PinId, Provenance),
}

/// A level an output does not reach
struct Short {
    wanted: f64,
    /// The end of the output's swing on that side
    reached: f64,
    /// The supply the swing refers to, at `supply_volts`
    supply: NetId,
    supply_volts: f64,
    /// The high end of the swing, not the low one
    high: bool,
    room: f64,
    doc: String,
    why: Wanted,
}

/// One end of an output's swing: the supply there, the figure of how far short of it the output stops, and its document
struct End<'e> {
    high: bool,
    supply: NetId,
    room: f64,
    doc: &'e str,
}

impl End<'_> {
    fn reached(&self, supply_volts: f64) -> f64 {
        if self.high {
            supply_volts - self.room
        } else {
            supply_volts + self.room
        }
    }

    fn short(&self, wanted: f64, supply_volts: f64, why: Wanted) -> Short {
        Short {
            wanted,
            reached: self.reached(supply_volts),
            supply: self.supply,
            supply_volts,
            high: self.high,
            room: self.room,
            doc: self.doc.to_owned(),
            why,
        }
    }
}

impl Short {
    fn missing(&self) -> f64 {
        (self.wanted - self.reached).abs()
    }
}

impl Check for Ana7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The outputs of the op-amps with an output swing in the part data, against the level the stage makes from known
    /// inputs, then against the high threshold of the logic inputs right on the output. A stage whose input is
    /// outside the common-mode range is `ANA-6`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        units(cx, PartClass::Opamp)
            .iter()
            .filter(|unit| is_used(cx, unit))
            .filter_map(|unit| finding(cx, unit, &short(cx, unit)?))
            .collect()
    }
}

/// The level that `unit` misses by the most
fn short(cx: &Ctx, unit: &AmpUnit) -> Option<Short> {
    let entry = cx.part_data().get(unit.part)?;
    let (positive, negative) = supplies(cx, unit.part)?;
    let ends: Vec<End> = [
        ("out_headroom", positive, true),
        ("out_footroom", negative, false),
    ]
    .into_iter()
    .filter_map(|(key, supply, high)| {
        let (room, doc) = figure_max(entry, key)?;
        Some(End {
            high,
            supply,
            room,
            doc,
        })
    })
    .collect();
    let input_outside = [unit.inp, unit.inn]
        .into_iter()
        .flatten()
        .any(|pin| outside(cx, unit.part, pin).is_some());
    if input_outside {
        return None;
    }
    ends.iter()
        .filter_map(|end| stage_short(cx, unit, end))
        .max_by(|a, b| a.missing().total_cmp(&b.missing()))
        .or_else(|| {
            ends.iter()
                .filter(|end| end.high)
                .find_map(|end| input_short(cx, unit, end))
        })
}

/// How far the stage's own level is out of reach at one end of the swing, at the supply voltage where it is worst
fn stage_short(cx: &Ctx, unit: &AmpUnit, end: &End) -> Option<Short> {
    let (low, high) = rail_range(cx, end.supply)?;
    let allowed = cx.param(&META, "shortfall");
    [low, high]
        .into_iter()
        .filter_map(|supply_volts| {
            let (wanted, nets) = stage_level(cx, unit, end.high, (end.supply, supply_volts))?;
            let reached = end.reached(supply_volts);
            let missing = if end.high {
                wanted - reached
            } else {
                reached - wanted
            };
            (missing > allowed).then(|| end.short(wanted, supply_volts, Wanted::Stage(nets)))
        })
        .max_by(|a, b| a.missing().total_cmp(&b.missing()))
}

/// The highest or lowest level that a follower, an inverting or a non-inverting stage makes from inputs of known
/// level, and the nets those come from. `supply` is held at its voltage. `None` for any other feedback.
fn stage_level(
    cx: &Ctx,
    unit: &AmpUnit,
    high: bool,
    supply: (NetId, f64),
) -> Option<(f64, BTreeSet<NetId>)> {
    let b = cx.board();
    let (inp, inn) = (unit.inp?, unit.inn?);
    let out = connected(cx, unit.out)?;
    let inverting = connected(cx, Some(inn))?;
    let volts = |net: NetId| rail_end(cx, net, high, supply);
    let input = dc_level(cx, connected(cx, Some(inp))?, inp, &volts)?;
    if inverting == out {
        return Some((input.volts, input.rails));
    }
    let only_feedback = net_pins(b, inverting).all(|pin| {
        let part = b.pin(pin).part;
        let class = cx.classes().get(part);
        pin == inn
            || !cx.fitted(part)
            || class.is_resistor()
            || class.is_capacitor()
            || class == PartClass::TestPoint
    });
    if !only_feedback || cx.power().is_power_net(inverting) {
        return None;
    }
    // Current into the inverting input's net from the nets other than the output, and the conductance to the output
    let (mut current, mut feedback) = (0.0, 0.0);
    let mut nets = input.rails;
    for edge in cx.conduction().edges_at(inverting) {
        let far = edge.far(inverting);
        match edge.element {
            Element::Capacitor(_) => {}
            Element::Resistor(Some(ohms)) if ohms > 0.0 && far == out => feedback += 1.0 / ohms,
            Element::Resistor(Some(ohms)) if ohms > 0.0 => {
                let (low, top) = rail_range(cx, far)?;
                // A range on both inputs is one signal: its ends do not meet
                if low < top && far != supply.0 && nets.contains(&far) {
                    return None;
                }
                // The output is highest with the inverting side lowest
                current += (rail_end(cx, far, !high, supply)? - input.volts) / ohms;
                if !cx.power().is_ground(far) {
                    nets.insert(far);
                }
            }
            _ => return None,
        }
    }
    (feedback > 0.0).then(|| (input.volts - current / feedback, nets))
}

/// A logic input right on the output that reads high only above the output's swing
fn input_short(cx: &Ctx, unit: &AmpUnit, end: &End) -> Option<Short> {
    let b = cx.board();
    let (_, supply_volts) = rail_range(cx, end.supply)?;
    let out = connected(cx, unit.out)?;
    net_pins(b, out).find_map(|pin| {
        let part = b.pin(pin).part;
        let class = cx.classes().get(part);
        let analog = matches!(class, PartClass::Opamp | PartClass::Comparator);
        if !cx.fitted(part)
            || !class.is_ic()
            || analog
            || may_be_analog(cx, pin)
            || cx.pins().drive(pin) != Some(Drive::Input)
        {
            return None;
        }
        let vih = cx.pins().get(pin)?.vih.as_ref()?;
        let mut wanted = vih.value.volts(rail(cx, pin).map(|r| r.volts))?;
        if vih.source.is_estimate() && !matches!(class, PartClass::Logic { family: Some(_) }) {
            wanted = wanted.min(cx.param(&META, "ttl_high"));
        }
        (end.reached(supply_volts) < wanted).then(|| {
            let why = Wanted::Input(pin, vih.source.clone());
            end.short(wanted, supply_volts, why)
        })
    })
}

fn finding(cx: &Ctx, unit: &AmpUnit, short: &Short) -> Option<Finding> {
    let b = cx.board();
    let out = unit.out?;
    let volts = |v: f64| format_si(v, Unit::Volt);
    let who = &b.part(unit.part).designator;
    let (figure, word) = if short.high {
        ("out_headroom", "no higher than")
    } else {
        ("out_footroom", "no lower than")
    };
    let reach = format!(
        "{word} {} with {} at {}",
        volts(short.reached),
        b.net(short.supply).name,
        volts(short.supply_volts)
    );
    let mut nets = BTreeSet::from([short.supply]);
    let mut f = cx.finding(&META).part(unit.part).pin(out);
    match &short.why {
        Wanted::Stage(from) => {
            nets.extend(from);
            let names: Vec<&str> = from.iter().map(|n| b.net(*n).name.as_str()).collect();
            f = f.message(format!(
                "{} has to reach {} for the levels on {}, but goes {reach}",
                pin_list(cx, &[out]),
                volts(short.wanted),
                and_list(&names),
            ));
        }
        Wanted::Input(pin, source) => {
            f = f
                .related_pins([*pin])
                .message(format!(
                    "{} drives {}, which reads high from {}, but goes {reach}",
                    pin_list(cx, &[out]),
                    pin_list(cx, &[*pin]),
                    volts(short.wanted),
                ))
                .fact(
                    format!("{} high threshold", b.pin_name(*pin)),
                    volts(short.wanted),
                    source.clone(),
                );
        }
    }
    let f = with_rails(cx, f, &nets)
        .fact(
            format!("{who} output swing"),
            format!(
                "stops {} short of the {} supply",
                volts(short.room),
                if short.high { "positive" } else { "negative" }
            ),
            datasheet(&short.doc),
        )
        .input("wanted", short.wanted)
        .input("supply", short.supply_volts)
        .input(figure, short.room)
        .fix("an op-amp whose output comes closer to the supply, a wider supply, or a signal offset away from the rail");
    Some(f.build())
}

inventory::submit!(Registered(&Ana7));

#[cfg(test)]
mod tests {
    #[test]
    fn outputs_that_stop_short() {
        // U1 (3 V at most on +5V) times 3 from 1.65 V; U2 (50 mV at least) follows a line of 0 to 2 V; U4 (1.3 V at
        // most on +3V3) drives a logic gate; U6 inverts +3V3 on a single supply. Right: the other channel of U1
        // follows 1.65 V, U3 (20 mV) follows the same line, U7 on +3V3 drives a gate
        let found = crate::testing::fingerprints(&super::Ana7, "ana-7_output_swing");
        assert_eq!(
            found,
            [
                "ANA-7:part U1|pin U1.1",
                "ANA-7:part U2|pin U2.1",
                "ANA-7:part U4|pin U4.1",
                "ANA-7:part U6|pin U6.1"
            ],
            "{found:?}"
        );
    }
}
