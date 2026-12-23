//! `LVL-8` Signal not referenced to GND

use super::level_links::{Network, logic_drive, rail};
use crate::finding::FindingBuilder;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, Pin, PinUse};
use erc_analysis::value::format_si;
use erc_model::part_data::{Level, PullSide};
use erc_model::{Fact, NetId, NetKind, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Lvl8;

static META: CheckMeta = CheckMeta {
    id: "LVL-8",
    category: "LVL",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "ground_offset_min",
            default: 0.5,
            unit: "V",
            doc: "the least voltage between a part's ground pins and the board's ground that counts as another reference",
            choices: &[],
        },
        Param {
            name: "low_level_max",
            default: 0.8,
            unit: "V",
            doc: "the highest level that an input without a known threshold reads as low",
            choices: &[],
        },
        Param {
            name: "below_ground_max",
            default: 0.3,
            unit: "V",
            doc: "how far below its own ground an input may be driven",
            choices: &[],
        },
        Param {
            name: "clamp_resistor",
            default: 10e3,
            unit: "ohm",
            doc: "the series resistance from which an input's clamp diode makes a level below its ground harmless",
            choices: &[],
        },
    ],
};

/// The ground a part's levels count from
#[derive(Clone, Copy)]
struct Reference {
    net: NetId,
    /// Against the board's ground
    volts: f64,
}

/// Something that drives a line
struct Source {
    part: PartId,
    /// The logic output; `None` for a transistor or a switch
    pin: Option<PinId>,
    net: NetId,
    low: f64,
    high: Option<f64>,
    /// It lets the line go instead of driving it high
    releases: bool,
}

/// What is wrong with the levels at an input, in volts against its own ground
enum Wrong {
    NeverLow { level: f64, limit: Limit },
    BelowGround { level: f64 },
    AboveMaximum { level: f64, limit: Limit },
}

struct Limit {
    name: &'static str,
    volts: f64,
    source: Provenance,
}

/// An input that gets wrong levels, with what drives it
struct Fault {
    receiver: PinId,
    line: NetId,
    ground: Reference,
    sources: Vec<Source>,
    wrong: Wrong,
}

impl Check for Lvl8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The ICs whose ground pins sit on a rail with a voltage: the levels their inputs get from parts on the board's
    /// ground, and those their outputs give to such parts, each against the ground of the input. One finding per IC.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.view()
            .fitted_components()
            .filter(|part| cx.classes().get(*part).is_ic())
            .filter_map(|part| {
                let own = shifted(cx, part)?;
                let faults = faults(cx, part, own);
                (!faults.is_empty()).then(|| finding(cx, part, own, &faults))
            })
            .collect()
    }
}

/// The ground of a part: one of the board's, or the one rail that all its ground pins sit on
fn reference(cx: &Ctx, part: PartId) -> Option<Reference> {
    let b = cx.board();
    let nets: BTreeSet<NetId> = cx
        .pins()
        .of_part(cx.view(), part, |what| what == PinUse::Ground)
        .filter_map(|pin| b.pin(pin).net)
        .filter(|net| b.net(*net).kind != NetKind::Unconnected)
        .collect();
    let net = *nets.first()?;
    if nets.iter().all(|n| cx.power().is_ground(*n)) {
        return Some(Reference { net, volts: 0.0 });
    }
    let volts = cx.power_tree().volts(net)?;
    (nets.len() == 1).then_some(Reference { net, volts })
}

fn shifted(cx: &Ctx, part: PartId) -> Option<Reference> {
    let offset_min = cx.param(&META, "ground_offset_min");
    reference(cx, part).filter(|r| r.volts.abs() >= offset_min)
}

/// The inputs with wrong levels on the lines of a part whose ground is `own`: its own inputs, and those its outputs
/// drive on parts with another ground
fn faults(cx: &Ctx, part: PartId, own: Reference) -> Vec<Fault> {
    let b = cx.board();
    let mut out = Vec::new();
    let mut judged: BTreeSet<PinId> = BTreeSet::new();
    for &pin in &b.part(part).pins {
        let (Some(drive), Some(net)) = (logic_drive(cx, pin), b.pin(pin).net) else {
            continue;
        };
        if cx.power().is_power_net(net) || b.net(net).kind == NetKind::Unconnected {
            continue;
        }
        let Some(network) = Network::around(cx, net) else {
            continue;
        };
        if reads(drive) && judged.insert(pin) {
            out.extend(judge(cx, &network, pin, own));
        }
        if drive == Drive::Input {
            continue;
        }
        for other in network.nets.iter().flat_map(|n| net_pins(b, *n)) {
            let to = b.pin(other).part;
            if to != part
                && cx.fitted(to)
                && logic_drive(cx, other).is_some_and(reads)
                && let Some(ground) = reference(cx, to)
                && (ground.volts - own.volts).abs() >= cx.param(&META, "ground_offset_min")
                && judged.insert(other)
            {
                out.extend(judge(cx, &network, other, ground));
            }
        }
    }
    out
}

fn reads(drive: Drive) -> bool {
    matches!(drive, Drive::Input | Drive::Bidirectional)
}

/// The levels at an input against its own ground; `None` when they are right, or not all known
fn judge(cx: &Ctx, network: &Network, receiver: PinId, ground: Reference) -> Option<Fault> {
    let b = cx.board();
    let at = b.pin(receiver).net?;
    let sources = sources(cx, network, b.pin(receiver).part)?;
    if sources.is_empty() {
        return None;
    }
    let level = |driven: Option<(NetId, f64)>| {
        let (volts, ohms) =
            network.level_with(cx, driven, at, &|net| cx.power_tree().volts(net))?;
        Some((volts - ground.volts, ohms))
    };
    let lows: Vec<(f64, f64)> = sources
        .iter()
        .map(|s| level(Some((s.net, s.low))))
        .collect::<Option<_>>()?;
    let mut lowest = lows.iter().map(|l| l.0).fold(f64::INFINITY, f64::min);
    let below = cx.param(&META, "below_ground_max");
    let clamp_ohms = cx.param(&META, "clamp_resistor");
    let under = lows
        .iter()
        .filter(|(volts, ohms)| *volts < -below && *ohms < clamp_ohms)
        .map(|l| l.0)
        .min_by(f64::total_cmp);
    let pin = cx.pins().get(receiver)?;
    if sources.iter().all(|s| s.releases) {
        match level(None) {
            Some((released, _)) => lowest = lowest.min(released),
            None if pulled_up_inside(pin) => {}
            None => return None,
        }
    }
    let supply = rail(cx, receiver).map(|r| r.volts - ground.volts);
    let wrong = if let Some(level) = under {
        Wrong::BelowGround { level }
    } else if let Some(limit) = never_low(cx, pin, supply, lowest) {
        Wrong::NeverLow {
            level: lowest,
            limit,
        }
    } else if ground.volts.abs() <= 0.0 {
        // A high level between parts on the board's ground is LVL-10's
        return None;
    } else {
        let highest = sources
            .iter()
            .filter_map(|s| level(Some((s.net, s.high?))))
            .map(|l| l.0)
            .max_by(f64::total_cmp)?;
        Wrong::AboveMaximum {
            level: highest,
            limit: above_maximum(pin, supply, highest)?,
        }
    };
    Some(Fault {
        receiver,
        line: at,
        ground,
        sources,
        wrong,
    })
}

/// What drives the line of an input of `receiver`: the logic outputs, and the transistors and switches that tie it to
/// a rail or ground. `None` when one of them, or a diode, gives a level that is not known.
fn sources(cx: &Ctx, network: &Network, receiver: PartId) -> Option<Vec<Source>> {
    let b = cx.board();
    let mut out = Vec::new();
    for &net in &network.nets {
        for pin in net_pins(b, net) {
            let part = b.pin(pin).part;
            if part == receiver || !cx.fitted(part) {
                continue;
            }
            let Some(drive) = logic_drive(cx, pin).filter(|d| *d != Drive::Input) else {
                continue;
            };
            let high = match drive {
                Drive::OpenDrain => None,
                Drive::OpenSource => return None,
                _ => rail(cx, pin).map(|r| r.volts),
            };
            out.push(Source {
                part,
                pin: Some(pin),
                net,
                low: reference(cx, part)?.volts,
                high,
                releases: drive == Drive::OpenDrain,
            });
        }
        for edge in cx.conduction().edges_at(net) {
            if edge.part == receiver {
                continue;
            }
            match edge.element {
                Element::Transistor { .. } | Element::Switch => out.push(tie(cx, net, edge)?),
                Element::Diode | Element::Zener | Element::PassGate => return None,
                _ => {}
            }
        }
    }
    Some(out)
}

/// A transistor or switch between the line and a rail or ground
fn tie(cx: &Ctx, net: NetId, edge: &Edge) -> Option<Source> {
    let far = edge.far(net);
    let low = if cx.power().is_ground(far) {
        0.0
    } else {
        cx.power_tree().volts(far)?
    };
    Some(Source {
        part: edge.part,
        pin: None,
        net,
        low,
        high: None,
        releases: true,
    })
}

fn pulled_up_inside(pin: &Pin) -> bool {
    pin.pull
        .as_ref()
        .is_some_and(|p| p.value.side == PullSide::Up)
}

/// The limit that the lowest level of an input stays above, so that it never surely reads low: the low threshold,
/// else the high one, else what any input reads as low
fn never_low(cx: &Ctx, pin: &Pin, supply: Option<f64>, lowest: f64) -> Option<Limit> {
    let limit = |name, fact: Option<&Fact<Level>>| {
        let fact = fact?;
        Some(Limit {
            name,
            volts: fact.value.volts(supply)?,
            source: fact.source.clone(),
        })
    };
    let low = limit("low threshold", pin.vil.as_ref());
    let high = limit("high threshold", pin.vih.as_ref());
    let stated = |l: &Limit| !l.source.is_estimate();
    let limit = low
        .filter(stated)
        .or(high.filter(stated))
        .unwrap_or_else(|| Limit {
            name: "low level of a logic input",
            volts: cx.param(&META, "low_level_max"),
            source: Provenance::Assumed {
                rule: "an input without a known threshold reads low up to low_level_max".into(),
            },
        });
    (lowest > limit.volts).then_some(limit)
}

fn above_maximum(pin: &Pin, supply: Option<f64>, highest: f64) -> Option<Limit> {
    let fact = pin.abs_max.as_ref()?;
    let volts = fact.value.volts(supply)?;
    (highest > volts).then(|| Limit {
        name: "absolute maximum",
        volts,
        source: fact.source.clone(),
    })
}

/// `U3.7 (PA0)`, `Q1`: what drives the line of a fault
fn drivers(cx: &Ctx, fault: &Fault) -> String {
    let pins: Vec<PinId> = fault.sources.iter().filter_map(|s| s.pin).collect();
    let parts: BTreeSet<PartId> = fault
        .sources
        .iter()
        .filter(|s| s.pin.is_none())
        .map(|s| s.part)
        .collect();
    match (pins.is_empty(), parts.is_empty()) {
        (false, true) => pin_list(cx, &pins),
        (true, _) => designators(cx, parts),
        (false, false) => format!("{} and {}", pin_list(cx, &pins), designators(cx, parts)),
    }
}

fn describe(cx: &Ctx, fault: &Fault) -> String {
    let volts = |v: f64| format_si(v, Unit::Volt);
    let pin = pin_list(cx, &[fault.receiver]);
    let from = drivers(cx, fault);
    let ground = &cx.board().net(fault.ground.net).name;
    match &fault.wrong {
        Wrong::NeverLow { level, limit } => format!(
            "{pin} gets no less than {} against its ground {ground} from {from}, above the {} of {}, so it never reads low",
            volts(*level),
            limit.name,
            volts(limit.volts)
        ),
        Wrong::BelowGround { level } => format!(
            "{pin} is pulled {} below its ground {ground} by {from}",
            volts(level.abs())
        ),
        Wrong::AboveMaximum { level, limit } => format!(
            "{pin} gets {} against its ground {ground} from {from}, above the {} of {}",
            volts(*level),
            limit.name,
            volts(limit.volts)
        ),
    }
}

fn finding(cx: &Ctx, part: PartId, own: Reference, faults: &[Fault]) -> Finding {
    let b = cx.board();
    let ground = &b.net(own.net).name;
    let texts: Vec<String> = faults.iter().map(|f| describe(cx, f)).collect();
    let mut f = cx
        .finding(&META)
        .part(part)
        .nets(faults.iter().map(|f| f.line))
        .related_nets([own.net])
        .message(format!(
            "the ground of {} is {ground}: {}",
            designators(cx, [part]),
            texts.join("; ")
        ));
    if let Some(voltage) = cx.power_tree().voltage(own.net) {
        f = f.fact(
            format!("{ground} voltage"),
            format_si(own.volts, Unit::Volt),
            voltage.source.clone(),
        );
    }
    f = f.input("ground", own.volts);
    for fault in faults {
        f = fault_facts(cx, f, fault);
    }
    f.fix("a level shift that refers to the part's own ground (a transistor pair, an optocoupler), or a part whose control pins refer to the board's ground")
        .build()
}

fn fault_facts<'c, 'a>(
    cx: &Ctx,
    f: FindingBuilder<'c, 'a>,
    fault: &Fault,
) -> FindingBuilder<'c, 'a> {
    let name = cx.board().pin_name(fault.receiver);
    let f = f
        .related_nets([fault.ground.net])
        .related_pins([fault.receiver])
        .related_pins(fault.sources.iter().filter_map(|s| s.pin))
        .related_parts(fault.sources.iter().map(|s| s.part));
    let (level, limit) = match &fault.wrong {
        Wrong::BelowGround { level } => (*level, None),
        Wrong::NeverLow { level, limit } | Wrong::AboveMaximum { level, limit } => {
            (*level, Some(limit))
        }
    };
    let f = f.input(format!("{name} level"), level);
    match limit {
        Some(limit) => f
            .fact(
                format!("{name} {}", limit.name),
                format_si(limit.volts, Unit::Volt),
                limit.source.clone(),
            )
            .input(format!("{name} limit"), limit.volts),
        None => f,
    }
}

inventory::submit!(Registered(&Lvl8));

#[cfg(test)]
mod tests {
    #[test]
    fn signals_to_a_part_on_another_ground() {
        // The ground of U1 to U5 is -5V. U1 is enabled from an MCU pin and U2 switched off by Q1 to GND: neither
        // turns off. The power-good output of U4 pulls an MCU pin to -5 V. Right: U3 (Q2 pulls down to -5V), U5 (R4
        // holds it off and Q3 turns it on), U6 (on GND)
        let found = crate::testing::fingerprints(&super::Lvl8, "lvl-8_shifted_ground");
        assert_eq!(
            found,
            [
                "LVL-8:net /EN1|part U1",
                "LVL-8:net /EN2|part U2",
                "LVL-8:net /PG4|part U4"
            ],
            "{found:?}"
        );
    }
}
