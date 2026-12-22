//! `PIN-17` PMOS reverse-polarity switch beyond Vgs(max), or not fully on at low input

use super::pin_8_standoff::{ClampKind, Rating, rating};
use super::power_input::{always_carries, power_inputs};
use crate::component::SAME_REL;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::power_tree::{Span, VoltageBy};
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{Fact, NetId, PartClass, PartId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Pin17;

static META: CheckMeta = CheckMeta {
    id: "PIN-17",
    category: "PIN",
    severity: Severity::Error,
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
    overlaps: &["DRV-10"],
    params: &[],
};

/// A P-channel MOSFET in series with a power input, its drain towards the connector
struct Switch {
    part: PartId,
    gate: NetId,
    /// The net on the connector's side
    drain: NetId,
    /// The net on the board's side
    source: NetId,
}

/// What holds the gate of a [`Switch`]: resistors only, with a zener to the source or without
struct Gate {
    /// The share of the input that is between gate and source
    share: f64,
    parts: BTreeSet<PartId>,
    zener: Option<(PartId, Rating)>,
}

impl Check for Pin17 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each P-channel MOSFET with its drain on a power input and its gate held to ground by resistors: the
    /// gate-source voltage at the highest input against its rating, at the lowest input against the voltage its
    /// on-resistance is specified from. A gate that something drives is `DRV-10`'s and `DRV-20`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let inputs: BTreeSet<NetId> = power_inputs(cx).iter().map(|i| i.port.net).collect();
        let upstream = cx.feeds().reach(inputs, &always_carries);
        cx.conduction()
            .edges
            .iter()
            .filter(|e| upstream.contains_key(&e.a))
            .filter_map(|e| reverse_switch(cx, e))
            .filter_map(|s| judge(cx, &s))
            .collect()
    }
}

/// The switch a transistor channel is when the body diode conducts from its drain to its source, as only a
/// P-channel MOSFET's does
fn reverse_switch(cx: &Ctx, e: &Edge) -> Option<Switch> {
    let Element::Transistor {
        control: Some(gate),
    } = e.element
    else {
        return None;
    };
    cx.conduction()
        .edges_at(e.a)
        .any(|o| o.part == e.part && o.element == Element::BodyDiode && (o.a, o.b) == (e.a, e.b))
        .then_some(Switch {
            part: e.part,
            gate,
            drain: e.a,
            source: e.b,
        })
}

/// What holds the gate; `None` when anything but resistors to ground and to the input, capacitors and one zener of
/// known voltage is on it
fn gate_of(cx: &Ctx, s: &Switch) -> Option<Gate> {
    let is_ground = |n: NetId| cx.power().is_ground(n);
    if is_ground(s.gate) {
        return Some(Gate {
            share: 1.0,
            parts: BTreeSet::new(),
            zener: None,
        });
    }
    let mut parts = BTreeSet::new();
    let mut zener = None;
    // Conductances of the resistors to the input and to ground
    let (mut up, mut down) = (0.0, 0.0);
    for e in cx.conduction().edges_at(s.gate) {
        let far = e.far(s.gate);
        match e.element {
            Element::Resistor(Some(ohms)) if ohms > 0.0 => {
                if is_ground(far) {
                    down += 1.0 / ohms;
                } else if far == s.source || far == s.drain {
                    up += 1.0 / ohms;
                } else {
                    return None;
                }
            }
            Element::Capacitor(_) => {}
            Element::Zener if (e.a, e.b) == (s.gate, s.source) && zener.is_none() => {
                let rated = rating(cx, e.part).filter(|r| r.kind == ClampKind::Zener)?;
                zener = Some((e.part, rated));
            }
            _ => return None,
        }
        if !cx.classes().get(e.part).is_capacitor() {
            parts.insert(e.part);
        }
    }
    let others = net_pins(cx.board(), s.gate)
        .map(|p| cx.board().pin(p).part)
        .filter(|p| *p != s.part && cx.fitted(*p) && !parts.contains(p))
        .map(|p| cx.classes().get(p))
        .any(|c| !c.is_capacitor() && c != PartClass::TestPoint);
    (down > 0.0 && !others).then(|| Gate {
        share: down / (up + down),
        parts,
        zener,
    })
}

/// The voltage of the input: of the drain's net, else of the source's, a diode drop at most below it
fn input_volts<'c>(cx: &'c Ctx, s: &Switch) -> Option<(NetId, &'c Fact<(Span, VoltageBy)>)> {
    [s.drain, s.source]
        .into_iter()
        .find_map(|n| Some((n, cx.power_tree().voltage(n)?)))
}

fn judge(cx: &Ctx, s: &Switch) -> Option<Finding> {
    let gate = gate_of(cx, s)?;
    let (net, input) = input_volts(cx, s)?;
    let span = input.value.0;
    let entry = cx.part_data().get(s.part)?;
    let figure = |key: &str| entry.data.figures.get(key);
    let limit = gate.zener.as_ref().map_or(f64::INFINITY, |(_, r)| r.volts);
    let vgs = |volts: f64| (volts * gate.share).min(limit);
    let volts = |v: f64| format_si(v, Unit::Volt);
    let b = cx.board();
    let name = &b.part(s.part).designator;
    let (highest, lowest) = (vgs(span.max), vgs(span.min));
    let over = |f: &&Figure| f.max.is_some_and(|m| highest > m * (1.0 + SAME_REL));
    let short = |f: &&Figure| f.min.is_some_and(|m| lowest < m * (1.0 - SAME_REL));
    let (message, what, rated, reached, fix) = if let Some(f) = figure("vgs_max").filter(over) {
        let max = f.max?;
        (
            format!(
                "{name} protects {} against reversed polarity with its gate held to ground: up to {} between gate and source, above its rating of ±{}",
                b.net(s.drain).name,
                volts(highest),
                volts(max)
            ),
            (format!("{name} VGS(max)"), f),
            max,
            highest,
            "a zener from gate to source below the rating with a resistor from gate to ground, or a resistor from gate to source that divides the voltage",
        )
    } else {
        let f = figure("rds_on_vgs").filter(short)?;
        let min = f.min?;
        (
            format!(
                "{name} protects {} against reversed polarity with only {} between gate and source, but its on-resistance is specified from {} up: it may not turn fully on",
                b.net(s.drain).name,
                volts(lowest),
                volts(min)
            ),
            (format!("{name} lowest VGS of RDS(on)"), f),
            min,
            lowest,
            "a MOSFET with its on-resistance specified at this voltage, or an ideal-diode controller",
        )
    };
    let (label, figure) = what;
    let mut f = cx
        .finding(&META)
        .part(s.part)
        .net(s.drain)
        .related_nets([s.gate, s.source])
        .related_parts(gate.parts.iter().copied())
        .message(message)
        .fact(
            format!("{} voltage", b.net(net).name),
            if span.min == span.max {
                volts(span.max)
            } else {
                format!("{} to {}", volts(span.min), volts(span.max))
            },
            input.source.clone(),
        )
        .fact(
            label.clone(),
            format!("{} ({})", volts(rated), figure.doc),
            Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            },
        )
        .input(label, rated)
        .input(format!("{name}.vgs"), volts(reached));
    if let Some((zener, r)) = &gate.zener {
        f = f.fact(
            format!("{} zener voltage", b.part(*zener).designator),
            volts(r.volts),
            r.source.clone(),
        );
    }
    Some(f.fix(fix).build())
}

inventory::submit!(Registered(&Pin17));

#[cfg(test)]
mod tests {
    #[test]
    fn gates_of_reverse_switches() {
        // Q1 a ±12 V part on 24 V with its gate at ground through R1; Q2 specified from 4.5 V on 3.3 V. Right: Q3 (a
        // 10 V zener), Q4 (a divider), Q5 (specified from 2.5 V on 3.3 V), Q6 (its gate driven)
        let found = crate::testing::fingerprints(&super::Pin17, "pin-17_reverse_switch_gates");
        assert_eq!(
            found,
            ["PIN-17:net +24V_A|part Q1", "PIN-17:net +3V3_B|part Q2"],
            "{found:?}"
        );
    }
}
