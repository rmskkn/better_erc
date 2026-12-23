//! `RATE-27` Resistor pulse energy above its pulse rating

use crate::component::SAME_REL;
use crate::losses::about;
use crate::meta::*;
use crate::pas::pas_12::{Swing, snubbers, swing};
use crate::pas::pasdiel::signal_ends;
use crate::pas::paspower_circuit::{OutputCaps, order_code};
use crate::rail::rail_switching::Frequency;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::feed::Link;
use erc_analysis::graph::net_pins;
use erc_analysis::passive_role::PassiveRole;
use erc_analysis::power_tree::Converter;
use erc_analysis::value::format_si;
use erc_model::part_data::PulsePower;
use erc_model::passive::PassiveParam;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Rate27;

static META: CheckMeta = CheckMeta {
    id: "RATE-27",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::Conduction,
        Need::PassiveRoles,
        Need::PassiveTech,
    ],
    overlaps: &["PAS-19"],
    params: &[Param {
        name: "pulse_max",
        default: 1.0,
        unit: "",
        doc: "the largest part of its single-pulse power that a resistor may take",
        choices: &[],
    }],
};

/// The derating key of the power that a snubber resistor dissipates
const DERATING: &str = "resistor_p";

/// The points of a single-pulse curve, shortest pulse first, with the length of the pulse in seconds
const CURVE: [(PassiveParam, f64); 6] = [
    (PassiveParam::Pulse10us, 1e-5),
    (PassiveParam::Pulse100us, 1e-4),
    (PassiveParam::Pulse1ms, 1e-3),
    (PassiveParam::Pulse10ms, 1e-2),
    (PassiveParam::Pulse100ms, 0.1),
    (PassiveParam::Pulse1s, 1.0),
];

impl Check for Rate27 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The resistors that charge or discharge the capacitors of a rail, against the single-pulse curve of each order
    /// code, and the snubber resistors at a converter's switching node, against its rated power. One finding for each
    /// resistor.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let pulses = inrushes(cx).into_iter().chain(discharges(cx));
        let mut out: Vec<Finding> = pulses.filter_map(|p| judge_pulse(cx, &p)).collect();
        out.extend(dampers(cx).iter().filter_map(|d| judge_damper(cx, d)));
        out
    }
}

/// A resistor that carries the whole charge of a capacitor bank in one go
struct Pulse {
    resistor: PartId,
    ohms: f64,
    charges: bool,
    /// The net that the voltage is on
    rail: NetId,
    volts: f64,
    source: Provenance,
    /// The net of the capacitors
    bank: NetId,
    capacitors: Vec<PartId>,
    farads: f64,
    /// The transistor or switch that starts a discharge
    switch: Option<PartId>,
}

impl Pulse {
    fn of(cx: &Ctx, edge: &Edge, rail: NetId, bank: NetId) -> Option<Pulse> {
        let Element::Resistor(Some(ohms)) = edge.element else {
            return None;
        };
        let voltage = cx.power_tree().voltage(rail)?;
        // Those without a value would only add to the energy
        let (capacitors, farads): (Vec<PartId>, Vec<f64>) = OutputCaps::of(cx, bank, 0.0)?
            .all()
            .filter_map(|p| Some((p, cx.values().get(p).value?)))
            .unzip();
        let farads: f64 = farads.iter().sum();
        let volts = voltage.value.0.max;
        (ohms > 0.0 && farads > 0.0 && volts > 0.0).then(|| Pulse {
            resistor: edge.part,
            ohms,
            charges: rail != bank,
            rail,
            volts,
            source: voltage.source.clone(),
            bank,
            capacitors,
            farads,
            switch: None,
        })
    }

    /// The power at the start of the pulse, W
    fn watts(&self) -> f64 {
        self.volts * self.volts / self.ohms
    }

    /// The length of the rectangular pulse with the same power and the same energy as the exponential one, s
    /// (Vishay document 48516, item 4)
    fn seconds(&self) -> f64 {
        self.ohms * self.farads / 2.0
    }

    fn joules(&self) -> f64 {
        self.farads * self.volts * self.volts / 2.0
    }
}

/// The resistors beside the switch of a supply, which charge what is behind it before the switch closes
fn inrushes(cx: &Ctx) -> Vec<Pulse> {
    let limiters: BTreeSet<PartId> = cx
        .passive_roles()
        .with_role(PassiveRole::InrushLimiter)
        .map(|(part, _)| part)
        .filter(|p| cx.classes().get(*p) == PartClass::Resistor)
        .collect();
    limiters
        .into_iter()
        .filter_map(|part| {
            let mut edges = cx.conduction().edges.iter().filter(|e| e.part == part);
            let (Some(edge), None) = (edges.next(), edges.next()) else {
                return None;
            };
            let (rail, bank) = match (supplied(cx, edge, edge.a), supplied(cx, edge, edge.b)) {
                (true, false) => (edge.a, edge.b),
                (false, true) => (edge.b, edge.a),
                _ => return None,
            };
            Pulse::of(cx, edge, rail, bank)
        })
        .collect()
}

/// Whether a supply feeds `net` without the resistor or what lies beside it
fn supplied(cx: &Ctx, resistor: &Edge, net: NetId) -> bool {
    let nodes = &cx.power().switching_nodes;
    let pass = |l: &Link| {
        let beside = [(l.a, l.b), (l.b, l.a)].contains(&(resistor.a, resistor.b));
        !beside && !nodes.contains(&l.a) && !nodes.contains(&l.b)
    };
    cx.feeds()
        .region([net], &pass)
        .into_keys()
        .any(|n| !cx.feeds().sources_on(n).is_empty())
}

/// The resistors that a transistor or a switch puts across a rail, with nothing else between the two
fn discharges(cx: &Ctx) -> Vec<Pulse> {
    let power = cx.power();
    let mut out = Vec::new();
    for edge in &cx.conduction().edges {
        if !matches!(edge.element, Element::Resistor(Some(_))) {
            continue;
        }
        for (end, middle) in [(edge.a, edge.b), (edge.b, edge.a)] {
            if !power.is_power_net(end) || power.is_power_net(middle) {
                continue;
            }
            let Some((switch, far)) = switch_behind(cx, edge, middle) else {
                continue;
            };
            let rail = match (power.is_ground(end), power.is_ground(far)) {
                (false, true) => end,
                (true, false) if power.is_rail(far) => far,
                _ => continue,
            };
            out.extend(Pulse::of(cx, edge, rail, rail).map(|pulse| Pulse {
                switch: Some(switch),
                ..pulse
            }));
        }
    }
    out
}

/// The transistor or switch that is alone with the resistor on `middle`, and the net on its other side
fn switch_behind(cx: &Ctx, resistor: &Edge, middle: NetId) -> Option<(PartId, NetId)> {
    let b = cx.board();
    let others: BTreeSet<PartId> = net_pins(b, middle)
        .map(|pin| b.pin(pin).part)
        .filter(|p| {
            *p != resistor.part && cx.fitted(*p) && cx.classes().get(*p) != PartClass::TestPoint
        })
        .collect();
    let (Some(switch), 1) = (others.first().copied(), others.len()) else {
        return None;
    };
    let edge = cx.conduction().edges_at(middle).find(|e| {
        e.part == switch && matches!(e.element, Element::Transistor { .. } | Element::Switch)
    })?;
    Some((switch, edge.far(middle)))
}

/// An order code that stands less than the resistor takes
struct Weak {
    /// `R1`, `R1 CRCW0603100RFKEA`
    label: String,
    /// The most it stands, W
    watts: f64,
    source: Provenance,
}

/// The single-pulse curve of each order code of a resistor that has one stated, with the first point's source
fn curves(cx: &Ctx, part: PartId) -> Vec<(String, PulsePower, Provenance)> {
    let Some(passive) = cx.passive_tech().get(part) else {
        return Vec::new();
    };
    let name = &cx.board().part(part).designator;
    let points = CURVE.map(|(param, seconds)| (seconds, passive.each(param)));
    let codes = points
        .iter()
        .map(|(_, codes)| codes.len())
        .max()
        .unwrap_or(0);
    (0..codes)
        .filter_map(|i| {
            let stated = points
                .iter()
                .filter_map(|(seconds, codes)| Some((*seconds, (*codes.get(i)?)?)));
            let watts: Vec<[f64; 2]> = stated
                .clone()
                .filter_map(|(seconds, s)| {
                    Some([seconds, s.value().number().filter(|w| *w > 0.0)?])
                })
                .collect();
            let (_, first) = stated.clone().next()?;
            let source = first.fact.source.clone();
            let label = order_code(cx, part, first)
                .map_or_else(|| name.clone(), |code| format!("{name} {code}"));
            let doc = source.to_string();
            Some((label, PulsePower { watts, doc }, source))
        })
        .collect()
}

fn judge_pulse(cx: &Ctx, pulse: &Pulse) -> Option<Finding> {
    let (watts, seconds) = (pulse.watts(), pulse.seconds());
    let most = cx.param(&META, "pulse_max");
    let weak: Vec<Weak> = curves(cx, pulse.resistor)
        .into_iter()
        .filter_map(|(label, curve, source)| {
            let stands = curve.at(seconds)?;
            (watts > stands * most * (1.0 + SAME_REL)).then_some(Weak {
                label,
                watts: stands,
                source,
            })
        })
        .collect();
    if weak.is_empty() {
        return None;
    }
    let b = cx.board();
    let name = &b.part(pulse.resistor).designator;
    let rail = &b.net(pulse.rail).name;
    let farads = about(pulse.farads, Unit::Farad);
    let circuit = match pulse.switch {
        Some(switch) => format!(
            "discharges {farads} on {rail} when {} closes",
            b.part(switch).designator
        ),
        None => format!("charges {farads} on {} from {rail}", b.net(pulse.bank).name),
    };
    let stands: Vec<String> = weak
        .iter()
        .map(|w| format!("{} stands {}", w.label, about(w.watts, Unit::Watt)))
        .collect();
    let mut f = cx
        .finding(&META)
        .part(pulse.resistor)
        .related_nets([pulse.rail, pulse.bank])
        .related_parts(pulse.switch)
        .related_parts(pulse.capacitors.iter().copied())
        .message(format!(
            "{name} {circuit}: {:.2} J, as in a pulse of {} for {}, in which {}",
            pulse.joules(),
            about(watts, Unit::Watt),
            time(seconds),
            stands.join("; ")
        ))
        .fact(
            format!("{rail} voltage"),
            format_si(pulse.volts, Unit::Volt),
            pulse.source.clone(),
        )
        .input(format!("net {rail}"), pulse.volts)
        .input("resistance", pulse.ohms)
        .input("capacitance", pulse.farads)
        .input("pulse_max", most);
    for w in weak {
        f = f
            .fact(
                format!("{} pulse power", w.label),
                about(w.watts, Unit::Watt),
                w.source,
            )
            .input(format!("{} pulse power", w.label), w.watts);
    }
    let fix = if pulse.charges {
        "a pulse-rated resistor (anti-surge thick film, MELF or wirewound), a larger case, several in series, or an NTC made for the energy"
    } else {
        "a pulse-rated resistor (anti-surge thick film, MELF or wirewound), a larger case, or a higher value where the discharge may take longer"
    };
    Some(f.fix(fix).build())
}

/// `23.5 ms`, to three digits
fn time(seconds: f64) -> String {
    let (value, unit) = match seconds {
        s if s >= 1.0 => (s, "s"),
        s if s >= 1e-3 => (s * 1e3, "ms"),
        s => (s * 1e6, "µs"),
    };
    let digits = if value >= 100.0 {
        0
    } else if value >= 10.0 {
        1
    } else {
        2
    };
    format!("{value:.digits$} {unit}")
}

/// The resistor of an RC snubber at the switching node of a converter
struct Damper<'c> {
    resistor: PartId,
    capacitor: PartId,
    farads: f64,
    converter: &'c Converter,
    frequency: Frequency,
    swing: Swing,
}

impl Damper<'_> {
    /// The capacitor is charged and discharged through the resistor in each period, and each time the resistor
    /// takes half of `C·V²`
    fn watts(&self) -> f64 {
        self.farads * self.swing.volts * self.swing.volts * self.frequency.hertz
    }
}

/// The RC snubbers from a switching node to a supply or to ground
fn dampers<'c>(cx: &'c Ctx) -> Vec<Damper<'c>> {
    snubbers(cx)
        .filter_map(|capacitor| {
            let Element::Capacitor(Some(farads)) = capacitor.element else {
                return None;
            };
            signal_ends(cx, capacitor).into_iter().find_map(|middle| {
                let mut resistors = cx
                    .conduction()
                    .edges_at(middle)
                    .filter(|e| matches!(e.element, Element::Resistor(_)));
                let (Some(resistor), None) = (resistors.next(), resistors.next()) else {
                    return None;
                };
                let ends = [capacitor.far(middle), resistor.far(middle)];
                let converter = cx.power_tree().converters.iter().find(|c| {
                    c.switch_node.is_some_and(|node| {
                        node != middle
                            && ends.contains(&node)
                            && ends
                                .iter()
                                .all(|n| *n == node || cx.power().is_power_net(*n))
                    })
                })?;
                Some(Damper {
                    resistor: resistor.part,
                    capacitor: capacitor.part,
                    farads,
                    converter,
                    frequency: Frequency::of(cx, converter.part)?,
                    swing: swing(cx, capacitor)?,
                })
            })
        })
        .collect()
}

fn judge_damper(cx: &Ctx, damper: &Damper) -> Option<Finding> {
    let watts = damper.watts();
    let factor = cx
        .derating()
        .get(DERATING)
        .expect("resistor_p is a derating key");
    let b = cx.board();
    let name = &b.part(damper.resistor).designator;
    let weak: Vec<Weak> = cx
        .passive_tech()
        .get(damper.resistor)?
        .each(PassiveParam::Power)
        .into_iter()
        .flatten()
        .filter_map(|stated| {
            let rated = stated.value().number()?;
            (rated < watts * factor * (1.0 - SAME_REL)).then(|| Weak {
                label: order_code(cx, damper.resistor, stated)
                    .map_or_else(|| name.clone(), |code| format!("{name} {code}")),
                watts: rated,
                source: stated.fact.source.clone(),
            })
        })
        .collect();
    if weak.is_empty() {
        return None;
    }
    let converter = &b.part(damper.converter.part).designator;
    let capacitor = &b.part(damper.capacitor).designator;
    let rail = &b.net(damper.swing.rail).name;
    let rated: Vec<String> = weak
        .iter()
        .map(|w| {
            format!(
                "{} is rated for {}",
                w.label,
                format_si(w.watts, Unit::Watt)
            )
        })
        .collect();
    let mut f = cx
        .finding(&META)
        .part(damper.resistor)
        .related_parts([damper.capacitor, damper.converter.part])
        .related_nets([damper.swing.rail])
        .message(format!(
            "{name} takes the charge of {capacitor} twice in each period of {converter}, about {} at the {} of {rail}: {}, less than {factor} times that",
            about(watts, Unit::Watt),
            format_si(damper.swing.volts, Unit::Volt),
            rated.join("; "),
        ))
        .fact(
            format!("{rail} voltage"),
            format_si(damper.swing.volts, Unit::Volt),
            damper.swing.source.clone(),
        )
        .fact(
            format!("derating.{DERATING}"),
            factor,
            cx.derating().source(DERATING),
        )
        .input(format!("net {rail}"), damper.swing.volts)
        .input("capacitance", damper.farads)
        .input(format!("derating.{DERATING}"), factor);
    for w in weak {
        f = f
            .fact(
                format!("{} power rating", w.label),
                format_si(w.watts, Unit::Watt),
                w.source,
            )
            .input(format!("{} power", w.label), w.watts);
    }
    Some(
        damper
            .frequency
            .state(cx, damper.converter.part, f)
            .fix("a resistor with a higher power rating, or a smaller snubber capacitor")
            .build(),
    )
}

inventory::submit!(Registered(&Rate27));

#[cfg(test)]
mod tests {
    use super::{Rate27, time};
    use crate::testing::fingerprints;

    #[test]
    fn pulses() {
        // R1 charges 470 µF to 48 V in a 0603; R3 empties 1000 µF from 12 V in an 0805; R5 takes 86 mW in a 0603
        // rated for 100 mW. Right: R2 (2512, 22 µF at 48 V), R4 (1 kΩ in a 1206), R6 (R5's circuit in a 1206), R7
        // (R1's circuit without an order code)
        let found = fingerprints(&Rate27, "rate-27_resistor_pulses");
        assert_eq!(
            found,
            ["RATE-27:part R1", "RATE-27:part R3", "RATE-27:part R5"],
            "{found:?}"
        );
    }

    #[test]
    fn lengths() {
        assert_eq!(time(0.0235), "23.5 ms");
        assert_eq!(time(1.5), "1.50 s");
        assert_eq!(time(2.2e-4), "220 µs");
    }
}
