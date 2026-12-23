//! `SER-10` RS-485 without fail-safe biasing

use super::bus_termination::{Bus, Ohms, Termination, buses};
use super::bus_transceiver::{rs485_lines, rs485_transceivers};
use super::line_resistance::{Current, between};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Ser10;

static META: CheckMeta = CheckMeta {
    id: "SER-10",
    category: "SER",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "min_termination",
            default: 100.0,
            unit: "ohm",
            doc: "the least resistance between A and B that counts as a termination",
            choices: &[],
        },
        Param {
            name: "max_termination",
            default: 130.0,
            unit: "ohm",
            doc: "the largest resistance between A and B that counts as a termination",
            choices: &[],
        },
        Param {
            name: "max_series",
            default: 47.0,
            unit: "ohm",
            doc: "the largest resistor in series with a line that the line is followed through",
            choices: &[],
        },
    ],
};

/// A transceiver whose receiver may read low at 0 V between its inputs
struct Receiver {
    part: PartId,
    /// The input voltage above which it certainly reads high
    threshold: f64,
    source: Provenance,
}

/// A resistor from a line to a rail or a ground
pub(super) struct Pull {
    pub part: PartId,
    /// `None` when a value does not read
    pub ohms: Option<f64>,
    rail: NetId,
}

/// The resistors that pull a line
#[derive(Default)]
pub(super) struct Pulls {
    pub up: Vec<Pull>,
    pub down: Vec<Pull>,
    /// One is behind a switch, a jumper, a transistor or a controller's pin
    optional: bool,
}

/// What is wrong with the bias of a bus
struct Fault {
    text: String,
    parts: Vec<PartId>,
    /// The rail whose voltage the verdict rests on, volts, with its source
    supply: Option<(NetId, f64, Provenance)>,
}

impl Check for Ser10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The buses with a transceiver whose datasheet lets the receiver read low at 0 V between A and B: no resistor from
    /// A to a rail and from B to a ground, the two the wrong way round, or a pair too weak against the termination on
    /// this board. A bias that can be switched, and a transceiver without part data, are left alone.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let ohms = Ohms {
            min: cx.param(&META, "min_termination"),
            max: cx.param(&META, "max_termination"),
            series_max: cx.param(&META, "max_series"),
        };
        buses(cx, rs485_transceivers(cx), rs485_lines, ohms)
            .iter()
            .filter_map(|bus| judge(cx, bus, ohms))
            .collect()
    }
}

/// The transceivers of the bus without a fail-safe receiver, by their data
fn receivers(cx: &Ctx, bus: &Bus) -> Vec<Receiver> {
    bus.transceivers
        .iter()
        .filter_map(|part| {
            let entry = cx.part_data().get(*part)?;
            let threshold = entry.data.figures.get("receiver_threshold")?.max?;
            (threshold >= 0.0).then(|| Receiver {
                part: *part,
                threshold,
                source: Provenance::PartDb {
                    file: entry.file.clone(),
                    entry: entry.entry.clone(),
                },
            })
        })
        .collect()
}

fn judge(cx: &Ctx, bus: &Bus, ohms: Ohms) -> Option<Finding> {
    let receivers = receivers(cx, bus);
    let threshold = receivers.iter().map(|r| r.threshold).reduce(f64::max)?;
    let [a, b] = [0, 1].map(|line| pulls(cx, line, &bus.lines));
    if a.optional || b.optional {
        return None;
    }
    let fault = if a.up.is_empty() || b.down.is_empty() {
        misplaced(cx, bus, &a, &b)
    } else {
        weak(cx, bus, ohms, &a, &b, threshold)?
    };
    let of = designators(cx, receivers.iter().map(|r| r.part));
    let mut f = cx
        .finding(&META)
        .parts(receivers.iter().map(|r| r.part))
        .related_nets(bus.lines.iter().flatten().copied())
        .related_parts(fault.parts)
        .message(format!(
            "RS-485 bus of {of}: {}; on an idle bus its receiver output is undefined",
            fault.text
        ));
    for r in receivers {
        f = f.fact(
            format!("{} certainly reads high above", designators(cx, [r.part])),
            format_si(r.threshold, Unit::Volt),
            r.source,
        );
    }
    if let Some((rail, volts, source)) = fault.supply {
        f = f.related_nets([rail]).fact(
            cx.board().net(rail).name.clone(),
            format_si(volts, Unit::Volt),
            source,
        );
    }
    Some(
        f.fix("a transceiver with a fail-safe receiver, or at one node of the bus a resistor from A to the supply and one from B to ground")
            .build(),
    )
}

/// The resistors that pull the line of this index
pub(super) fn pulls(cx: &Ctx, line: usize, lines: &[BTreeSet<NetId>; 2]) -> Pulls {
    let power = cx.power();
    let on_bus = |net: NetId| lines.iter().any(|l| l.contains(&net));
    let mut out = Pulls::default();
    let mut add = |part: PartId, ohms: Option<f64>, rail: NetId| {
        let pull = Pull { part, ohms, rail };
        if power.is_ground(rail) {
            out.down.push(pull);
        } else {
            out.up.push(pull);
        }
    };
    let mut optional = false;
    for net in &lines[line] {
        for edge in cx.conduction().edges_at(*net) {
            let far = edge.far(*net);
            if on_bus(far) {
                continue;
            }
            match edge.element {
                Element::Resistor(ohms) if power.is_power_net(far) => add(edge.part, ohms, far),
                Element::Resistor(ohms) => match behind(cx, edge.part, far, &on_bus) {
                    Behind::Rail(rail, more) => {
                        add(edge.part, ohms.zip(more).map(|(a, b)| a + b), rail);
                    }
                    Behind::Switched => optional = true,
                    Behind::Nothing => {}
                },
                Element::Switch | Element::PassGate | Element::Transistor { .. } => {
                    let mut next = cx.conduction().edges_at(far);
                    optional |= next.any(|e| {
                        matches!(e.element, Element::Resistor(_)) && power.is_power_net(e.far(far))
                    });
                }
                _ => {}
            }
        }
    }
    out.optional = optional;
    out
}

/// What is behind a resistor on a line
enum Behind {
    /// A rail or ground, over this resistance; `None` when a value does not read
    Rail(NetId, Option<f64>),
    /// Something that may connect a rail or drive the resistor
    Switched,
    Nothing,
}

/// Where a resistor of a line leads from the net at its other end; back to the bus it is a termination
fn behind(cx: &Ctx, resistor: PartId, net: NetId, on_bus: &impl Fn(NetId) -> bool) -> Behind {
    let b = cx.board();
    let power = cx.power();
    let next: Vec<_> = cx
        .conduction()
        .edges_at(net)
        .filter(|e| e.part != resistor)
        .collect();
    if next.iter().any(|e| on_bus(e.far(net))) {
        return Behind::Nothing;
    }
    for edge in next {
        let more = match edge.element {
            Element::Resistor(ohms) => ohms,
            Element::Ferrite | Element::Inductor | Element::Fuse | Element::Short => Some(0.0),
            _ => continue,
        };
        let far = edge.far(net);
        if power.is_power_net(far) {
            return Behind::Rail(far, more);
        }
    }
    let active = net_pins(b, net).any(|p| {
        let part = b.pin(p).part;
        let class = cx.classes().get(part);
        cx.fitted(part)
            && !class.is_resistor()
            && !class.is_capacitor()
            && !class.is_diode()
            && class != PartClass::TestPoint
    });
    if active {
        Behind::Switched
    } else {
        Behind::Nothing
    }
}

/// A bus without a pull-up on A or without a pull-down on B
fn misplaced(cx: &Ctx, bus: &Bus, a: &Pulls, b: &Pulls) -> Fault {
    let parts = |pulls: &[Pull]| -> Vec<PartId> { pulls.iter().map(|p| p.part).collect() };
    let sides = [
        (&a.up, "A up"),
        (&a.down, "A down"),
        (&b.up, "B up"),
        (&b.down, "B down"),
    ];
    let present: Vec<String> = sides
        .iter()
        .filter(|(pulls, _)| !pulls.is_empty())
        .map(|(pulls, what)| {
            let verb = if pulls.len() == 1 { "pulls" } else { "pull" };
            format!("{} {verb} {what}", designators(cx, parts(pulls)))
        })
        .collect();
    let mut named: Vec<PartId> = sides.iter().flat_map(|(pulls, _)| parts(pulls)).collect();
    let text = if present.is_empty() {
        let unfitted = unfitted(cx, bus);
        let tail = match unfitted.len() {
            0 => String::new(),
            1 => format!(", {} is not fitted", designators(cx, unfitted.clone())),
            _ => format!(", {} are not fitted", designators(cx, unfitted.clone())),
        };
        named.extend(unfitted);
        format!("no resistors on this board pull A up and B down{tail}")
    } else {
        format!(
            "{}; A needs a pull-up and B a pull-down",
            and_list(&present)
        )
    };
    Fault {
        text,
        parts: named,
        supply: None,
    }
}

/// The resistors between a line and a rail or ground that are not fitted
fn unfitted(cx: &Ctx, bus: &Bus) -> Vec<PartId> {
    let b = cx.board();
    cx.components()
        .filter(|p| !cx.fitted(*p) && cx.classes().get(*p).is_resistor())
        .filter(|p| {
            let nets: Vec<NetId> = b
                .part(*p)
                .pins
                .iter()
                .filter_map(|q| b.pin(*q).net)
                .collect();
            nets.iter().any(|n| cx.power().is_power_net(*n))
                && nets
                    .iter()
                    .any(|n| bus.lines.iter().any(|line| line.contains(n)))
        })
        .collect()
}

/// The resistance of parallel pulls; `None` when a value does not read
fn parallel(pulls: &[Pull]) -> Option<f64> {
    let conductance: Option<f64> = pulls.iter().map(|p| p.ohms.map(|r| 1.0 / r)).sum();
    conductance.map(|g| 1.0 / g)
}

/// A pair that leaves less than the threshold between the lines across the termination on this board, at the rail's
/// highest voltage. The far end's termination, which halves it, is not counted.
fn weak(cx: &Ctx, bus: &Bus, ohms: Ohms, a: &Pulls, b: &Pulls, threshold: f64) -> Option<Fault> {
    if !matches!(bus.termination(cx, ohms), Termination::Fixed(_)) {
        return None;
    }
    // One with a capacitor in series takes no current from the pair
    let terminator = between(cx, &bus.lines, Current::Dc)?.ohms;
    let (up, down) = (parallel(&a.up)?, parallel(&b.down)?);
    let tree = cx.power_tree();
    // With an unknown rail among them, the pair may be strong enough
    let mut supply: Option<(NetId, f64, Provenance)> = None;
    for pull in &a.up {
        let fact = tree.voltage(pull.rail)?;
        let volts = fact.value.0.max;
        if supply.as_ref().is_none_or(|(_, most, _)| volts > *most) {
            supply = Some((pull.rail, volts, fact.source.clone()));
        }
    }
    let (rail, volts, source) = supply?;
    let idle = volts * terminator / (up + terminator + down);
    if idle >= threshold {
        return None;
    }
    let parts: Vec<PartId> = a.up.iter().chain(&b.down).map(|p| p.part).collect();
    Some(Fault {
        text: format!(
            "{} hold A only {} above B across the {} termination, where {} is needed",
            designators(cx, parts.iter().copied()),
            format_si(idle, Unit::Volt),
            format_si(terminator, Unit::Ohm),
            format_si(threshold, Unit::Volt),
        ),
        parts,
        supply: Some((rail, volts, source)),
    })
}

inventory::submit!(Registered(&Ser10));

#[cfg(test)]
mod tests {
    #[test]
    fn idle_buses() {
        // U1 has no bias, U3 has it the wrong way round, U4 a pair of 10 kΩ, U6 only a pull-up, U8 a pair of 10 kΩ
        // across two 240 Ω in parallel. Right: U2, the fail-safe U5, U7, whose pull-up is behind a jumper, and U9, whose
        // termination takes no direct current
        let found = crate::testing::fingerprints(&super::Ser10, "ser-10_rs485_idle_bias");
        assert_eq!(
            found,
            [
                "SER-10:part U1",
                "SER-10:part U3",
                "SER-10:part U4",
                "SER-10:part U6",
                "SER-10:part U8",
            ],
            "{found:?}"
        );
    }
}
