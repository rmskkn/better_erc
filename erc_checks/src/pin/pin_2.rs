//! `PIN-2` Fuse that the inrush into the capacitors behind it melts or wears out

use super::power_input::{InputKind, PowerInput, power_inputs};
use crate::conn::conn_12_rating::connector_fact;
use crate::losses::{about, assumed, datasheet};
use crate::meta::*;
use crate::rate::rate_11_supply::part_number;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element, Mode};
use erc_analysis::value::format_si;
use erc_model::class::FuseKind;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub struct Pin2;

static META: CheckMeta = CheckMeta {
    id: "PIN-2",
    category: "PIN",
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
    params: &[
        Param {
            name: "loop_ohms",
            default: 0.2,
            unit: "Ω",
            doc: "the resistance of the supply, the cable, the contacts and the capacitors that the inrush goes through",
            choices: &[],
        },
        Param {
            name: "pulse_share",
            default: 0.38,
            unit: "",
            doc: "the most of its melting I²t that one inrush may put through a fuse, as a fraction: 0.38 for 1,000 pulses, 0.22 for 100,000",
            choices: &[],
        },
    ],
};

impl Check for Pin2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each one-time fuse with a melting I²t in the part data behind a power input that is plugged in live: the I²t
    /// of charging the capacitors behind it against the share of the melting I²t that a fuse survives again and again
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut worst: BTreeMap<PartId, (f64, Finding)> = BTreeMap::new();
        for input in power_inputs(cx).iter().filter(|i| plugged_live(cx, i)) {
            for (fuse, pulse, finding) in stressed(cx, input) {
                if worst.get(&fuse).is_none_or(|(p, _)| *p < pulse) {
                    worst.insert(fuse, (pulse, finding));
                }
            }
        }
        worst.into_values().map(|(_, f)| f).collect()
    }
}

fn hot_plug(cx: &Ctx, part: PartId) -> Option<bool> {
    let reference = &cx.board().part(part).designator;
    cx.config().connectors.get(reference)?.hot_plug
}

/// Whether a plug brings the supply in at full voltage: what the project states, else a barrel jack, a USB port or a
/// battery does
fn plugged_live(cx: &Ctx, input: &PowerInput) -> bool {
    hot_plug(cx, input.port.part).unwrap_or(matches!(
        input.kind,
        InputKind::Barrel | InputKind::Usb | InputKind::Battery
    ))
}

/// The nets a current gets to at once from `start`, without the part `without`, with the resistance on the way
fn charged(cx: &Ctx, start: NetId, without: Option<PartId>) -> BTreeMap<NetId, f64> {
    let mut nets = BTreeMap::from([(start, 0.0)]);
    let mut open = VecDeque::from([start]);
    while let Some(net) = open.pop_front() {
        let so_far = nets[&net];
        for edge in cx.conduction().edges_at(net) {
            let far = edge.far(net);
            if Some(edge.part) == without
                || cx.power().is_ground(far)
                || !edge.passes(net, Mode::Dc)
                || edge.element == Element::Zener
            {
                continue;
            }
            let ohms = match edge.element {
                Element::Resistor(Some(ohms)) => ohms,
                Element::Resistor(None) => continue,
                _ => 0.0,
            };
            let total = so_far + ohms;
            if nets.get(&far).is_none_or(|known| total < *known) {
                nets.insert(far, total);
                open.push_back(far);
            }
        }
    }
    nets
}

/// A capacitor that gives less than this part of the pulse is not named
const NAMED_FROM: f64 = 0.01;

/// What charging the capacitors behind a fuse puts through it
struct Pulse {
    /// A²s
    i2t: f64,
    /// Those that matter, with their capacitance together
    farads: f64,
    capacitors: BTreeSet<PartId>,
}

/// The heat that charging gives the resistance it goes through is half of C·V², however the current runs: the I²t is
/// that over the resistance
fn pulse(cx: &Ctx, behind: &BTreeMap<NetId, f64>, volts: f64) -> Pulse {
    let loop_ohms = cx.param(&META, "loop_ohms");
    let mut all: Vec<(PartId, f64, f64)> = Vec::new();
    for (net, ohms) in behind {
        for edge in cx.conduction().edges_at(*net) {
            let Element::Capacitor(Some(farads)) = edge.element else {
                continue;
            };
            if cx.power().is_ground(edge.far(*net)) {
                let i2t = farads * volts * volts / (2.0 * (loop_ohms + ohms));
                all.push((edge.part, farads, i2t));
            }
        }
    }
    let i2t: f64 = all.iter().map(|(_, _, i2t)| i2t).sum();
    all.retain(|(_, _, own)| *own >= NAMED_FROM * i2t);
    Pulse {
        i2t,
        farads: all.iter().map(|(_, farads, _)| farads).sum(),
        capacitors: all.iter().map(|(part, _, _)| *part).collect(),
    }
}

fn stressed(cx: &Ctx, input: &PowerInput) -> Vec<(PartId, f64, Finding)> {
    let one_time = |p: PartId| {
        cx.classes().get(p)
            == PartClass::Fuse {
                kind: Some(FuseKind::Fuse),
            }
    };
    let reached = charged(cx, input.port.net, None);
    let fuses: Vec<&Edge> = cx
        .conduction()
        .edges
        .iter()
        .filter(|e| e.element == Element::Fuse && one_time(e.part) && reached.contains_key(&e.a))
        .collect();
    fuses
        .into_iter()
        .filter_map(|fuse| {
            let front = charged(cx, input.port.net, Some(fuse.part));
            let (from, to) = match (front.contains_key(&fuse.a), front.contains_key(&fuse.b)) {
                (true, false) => (fuse.a, fuse.b),
                (false, true) => (fuse.b, fuse.a),
                // Another way around the fuse
                _ => return None,
            };
            judge(cx, input, fuse.part, from, to)
        })
        .collect()
}

fn judge(
    cx: &Ctx,
    input: &PowerInput,
    fuse: PartId,
    from: NetId,
    to: NetId,
) -> Option<(PartId, f64, Finding)> {
    let figure = cx.part_data().get(fuse)?.data.figures.get("melting_i2t")?;
    let melts = figure.typ.or(figure.min)?;
    let supply = cx.power_tree().voltage(from)?;
    let volts = supply.value.0.max;
    let pulse = pulse(cx, &charged(cx, to, Some(fuse)), volts);
    let share = cx.param(&META, "pulse_share");
    if pulse.i2t <= melts * share {
        return None;
    }
    let b = cx.board();
    let name = &b.part(fuse).designator;
    let plug = input.port.part;
    let loop_ohms = cx.param(&META, "loop_ohms");
    let (from_name, plug_name) = (&b.net(from).name, &b.part(plug).designator);
    let capacitors = designators(cx, pulse.capacitors.iter().copied());
    let farads = about(pulse.farads, Unit::Farad);
    let level = format_si(volts, Unit::Volt);
    let mut f = cx
        .finding(&META)
        .part(fuse)
        .related_parts([plug])
        .related_parts(pulse.capacitors.iter().copied())
        .related_nets([from, to])
        .message(format!(
            "Plugging in {plug_name} charges {capacitors} ({farads}) from {from_name} ({level}) through {name} ({}): about {} A²s over {}, and the fuse melts at {melts} A²s and lasts for {:.0} % of that",
            part_number(cx, fuse),
            digits(pulse.i2t),
            format_si(loop_ohms, Unit::Ohm),
            100.0 * share,
        ))
        .fact(
            format!("{from_name} highest voltage"),
            &level,
            supply.source.clone(),
        )
        .fact(
            format!("capacitance behind {name}"),
            &farads,
            Provenance::Derived {
                rule: format!("nominal values of {capacitors}"),
            },
        )
        .fact(
            format!("{name} melting I²t"),
            format!("{melts} A²s"),
            datasheet(figure),
        )
        .fact(
            "resistance of the inrush loop",
            format_si(loop_ohms, Unit::Ohm),
            assumed(cx, &META, "loop_ohms"),
        )
        .fact("pulse_share", share, cx.param_source(&META, "pulse_share"))
        .input("volts", volts)
        .input("i2t", digits(pulse.i2t))
        .input("melting_i2t", melts)
        .input("loop_ohms", loop_ohms)
        .input("pulse_share", share);
    if let Some(live) = hot_plug(cx, plug) {
        f = f.fact(
            format!("{plug_name} plugged in live"),
            live,
            connector_fact(cx, plug, "hot_plug"),
        );
    }
    let finding = f
        .fix("a time-lag fuse whose melting I²t covers the pulse, a soft start in front of the capacitors, or an eFuse with a controlled slew rate")
        .build();
    Some((fuse, pulse.i2t, finding))
}

/// A computed value to two digits
fn digits(value: f64) -> f64 {
    format!("{value:.1e}").parse().unwrap_or(value)
}

inventory::submit!(Registered(&Pin2));

#[cfg(test)]
mod tests {
    use super::Pin2;
    use crate::testing::{fingerprints, fingerprints_with, with_project};

    const SCH: &str = "pin-2_fuse_inrush";

    #[test]
    fn inrush_through_fuses() {
        // From 12 V into 100 µF, 0.036 A²s, plugged in live: F1 a fast 1 A fuse, 0.042 A²s. Right or not judged: F2 (a
        // slow 1 A fuse, 0.127 A²s), F3 (as F1 with 10 µF), F4 (as F1 behind a connector that is not said to be
        // plugged in live), F5 (as F1, the capacitor behind 100 Ω), F6 (no melting I²t)
        let found = fingerprints(&Pin2, SCH);
        assert_eq!(found, ["PIN-2:part F1"], "{found:?}");
    }

    #[test]
    fn stiff_supply() {
        // With 50 mΩ in the loop 0.144 A²s: more than F2 stands too
        let mut opts = with_project(SCH);
        opts.config.params.insert("PIN-2.loop_ohms".into(), 0.05);
        let found = fingerprints_with(&Pin2, SCH, &opts);
        assert_eq!(found, ["PIN-2:part F1", "PIN-2:part F2"], "{found:?}");
    }
}
