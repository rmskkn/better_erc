//! The termination of a bus between its two lines, and what the project states of the node's place on the bus.

use super::bus_transceiver::{terminates_itself, wired};
use super::line_resistance::{Between, Current, between};
use crate::meta::{CheckMeta, Severity};
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

/// The most parts on a way from one line to the other: a relay contact, two halves and the contact back, and two more
const PARTS_MAX: usize = 6;
/// The most steps of the search, so a part with hundreds of pins on a line cannot stall it
const STEPS_MAX: usize = 20_000;

/// The most resistors in parallel that make up a termination behind a switch
const PARALLEL_MAX: f64 = 4.0;

/// How a termination goes on a node that can sit anywhere on a CAN or RS-485 bus
pub(super) const SWITCHED: &str = "120 Ω behind a switch, a mechanical relay or a solder jumper";

/// A bus as this board carries it
pub(super) struct Bus {
    pub transceivers: Vec<PartId>,
    /// The nets of the high line and of the low line, over the parts in series with them
    pub lines: [BTreeSet<NetId>; 2],
    /// The connectors that carry both lines
    pub connectors: Vec<PartId>,
}

/// The place on the bus the project states for a connector
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub connector: PartId,
    pub end: bool,
}

/// What joins the lines of a bus
pub(super) enum Termination {
    /// Always, up to the largest resistance that counts; one under the least terminates the bus more than once
    Fixed(Between),
    /// Through a switch, a jumper, a relay, a header or the transceiver itself, or by a value that does not read
    Selectable,
    None,
}

/// The resistances that count as a termination and as a part in series
#[derive(Clone, Copy)]
pub(super) struct Ohms {
    pub min: f64,
    pub max: f64,
    pub series_max: f64,
}

/// The buses of `transceivers`, those on the same nets together. One whose two lines meet is left out.
pub(super) fn buses(
    cx: &Ctx,
    transceivers: Vec<PartId>,
    lines: fn(&Ctx, PartId) -> Option<[NetId; 2]>,
    ohms: Ohms,
) -> Vec<Bus> {
    let mut by_lines: BTreeMap<[BTreeSet<NetId>; 2], Vec<PartId>> = BTreeMap::new();
    for part in transceivers {
        let Some(nets) = lines(cx, part) else {
            continue;
        };
        if nets.iter().any(|n| cx.power().is_power_net(*n)) {
            continue;
        }
        let nets = nets.map(|n| wired(cx, n, ohms.series_max));
        if nets[0].is_disjoint(&nets[1]) {
            by_lines.entry(nets).or_default().push(part);
        }
    }
    by_lines
        .into_iter()
        .map(|(lines, transceivers)| {
            let on = |line: &BTreeSet<NetId>| -> BTreeSet<PartId> {
                line.iter()
                    .flat_map(|n| net_pins(cx.board(), *n))
                    .map(|p| cx.board().pin(p).part)
                    .filter(|p| cx.fitted(*p) && is_connector(cx, *p))
                    .collect()
            };
            let connectors = on(&lines[0])
                .intersection(&on(&lines[1]))
                .copied()
                .collect();
            Bus {
                transceivers,
                lines,
                connectors,
            }
        })
        .collect()
}

pub(super) fn is_connector(cx: &Ctx, part: PartId) -> bool {
    let class = cx.classes().get(part);
    class.is_connector() || class == PartClass::Mated
}

impl Bus {
    /// The place the project states for a connector of the bus (`connectors.REF.bus_end`); an end wins over a middle.
    /// A bus with connectors and no statement is noted, for `check` is quiet on it.
    pub fn place(&self, cx: &Ctx, check: &str) -> Option<Place> {
        let place = self.stated_place(cx);
        if let (None, Some(first)) = (place, self.connectors.first()) {
            cx.note(format!(
                "{check}: the project file does not say whether this board ends the bus on {0}: set `connectors.{0}.bus_end`",
                cx.board().part(*first).designator
            ));
        }
        place
    }

    /// The place as [`Bus::place`] has it, with no note
    pub fn stated_place(&self, cx: &Ctx) -> Option<Place> {
        let b = cx.board();
        let stated: Vec<Place> = self
            .connectors
            .iter()
            .filter_map(|c| {
                let facts = cx.config().connectors.get(&b.part(*c).designator)?;
                Some(Place {
                    connector: *c,
                    end: facts.bus_end?,
                })
            })
            .collect();
        stated.iter().find(|p| p.end).or(stated.first()).copied()
    }

    pub fn termination(&self, cx: &Ctx, ohms: Ohms) -> Termination {
        if self.transceivers.iter().any(|t| terminates_itself(cx, *t)) {
            return Termination::Selectable;
        }
        if let Some(fixed) = between(cx, &self.lines, Current::Edge)
            && fixed.ohms <= ohms.max
        {
            return Termination::Fixed(fixed);
        }
        let wide = Ohms {
            max: ohms.max * PARALLEL_MAX,
            ..ohms
        };
        if ways(cx, &self.lines, wide).iter().any(|way| !way.fixed) {
            Termination::Selectable
        } else {
            Termination::None
        }
    }

    /// The resistors between the lines that are not fitted
    pub fn unfitted(&self, cx: &Ctx) -> Vec<PartId> {
        unfitted(cx, &self.lines)
    }
}

/// The resistors between two lines that are not fitted
pub(super) fn unfitted(cx: &Ctx, [high, low]: &[BTreeSet<NetId>; 2]) -> Vec<PartId> {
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
            nets.iter().any(|n| high.contains(n)) && nets.iter().any(|n| low.contains(n))
        })
        .collect()
}

/// The project's statement of the place as a finding's fact: its name, value and source
pub(super) fn stated(cx: &Ctx, place: Place) -> (String, bool, Provenance) {
    let reference = &cx.board().part(place.connector).designator;
    let key = format!("connectors.{reference}.bus_end");
    let file = cx.config().file.clone().unwrap_or_default();
    (
        format!("{reference} ends the bus"),
        place.end,
        Provenance::ProjectFile { file, key },
    )
}

/// The finding of a bus end without a termination
pub(super) fn missing(
    cx: &Ctx,
    meta: &'static CheckMeta,
    bus: &Bus,
    place: Place,
    bus_name: &str,
    fix: &str,
) -> Finding {
    let b = cx.board();
    let connector = &b.part(place.connector).designator;
    let unfitted = bus.unfitted(cx);
    let tail = if unfitted.is_empty() {
        String::new()
    } else {
        let names = designators(cx, unfitted.iter().copied());
        format!("; {names} between the lines is not fitted")
    };
    let (name, value, source) = stated(cx, place);
    cx.finding(meta)
        .parts(bus.transceivers.iter().copied())
        .part(place.connector)
        .related_nets(bus.lines.iter().flatten().copied())
        .related_parts(unfitted)
        .message(format!(
            "{bus_name} bus of {} on {connector}: this board ends the bus, but no termination joins its lines{tail}",
            designators(cx, bus.transceivers.iter().copied()),
        ))
        .fact(name, value, source)
        .fix(fix)
        .build()
}

pub(super) fn resistors<'a>(
    cx: &Ctx,
    parts: impl IntoIterator<Item = &'a PartId>,
) -> BTreeSet<PartId> {
    parts
        .into_iter()
        .copied()
        .filter(|p| cx.classes().get(*p).is_resistor())
        .collect()
}

/// The warning on a fixed termination of a node in the middle of the bus. `effect` is what a third termination does.
pub(super) fn extra(
    cx: &Ctx,
    meta: &'static CheckMeta,
    bus: &Bus,
    place: Place,
    bus_name: &str,
    fixed: &Between,
    effect: &str,
) -> Finding {
    let resistors = resistors(cx, &fixed.parts);
    let names = designators(cx, resistors.iter().copied());
    let terminate = if resistors.len() == 1 {
        "terminates"
    } else {
        "terminate"
    };
    let (name, value, source) = stated(cx, place);
    cx.finding(meta)
        .severity(Severity::Warning)
        .parts(bus.transceivers.iter().copied())
        .part(place.connector)
        .parts(resistors)
        .related_nets(bus.lines.iter().flatten().copied())
        .message(format!(
            "{bus_name} bus of {} on {}: this board sits in the middle of the bus, but {names} always {terminate} it with {}: a third termination {effect}",
            designators(cx, bus.transceivers.iter().copied()),
            cx.board().part(place.connector).designator,
            format_si(fixed.ohms, Unit::Ohm),
        ))
        .fact(name, value, source)
        .fix("leave the termination to the two ends of the bus, or put it behind a switch, a mechanical relay or a solder jumper")
        .build()
}

/// The suggestion on a fixed termination of a bus that leaves the board, where the project states no place
pub(super) fn unstated(
    cx: &Ctx,
    meta: &'static CheckMeta,
    bus: &Bus,
    bus_name: &str,
    fixed: &Between,
) -> Option<Finding> {
    let connector = *bus.connectors.first()?;
    let resistors = resistors(cx, &fixed.parts);
    let reference = &cx.board().part(connector).designator;
    let terminate = if resistors.len() == 1 {
        "terminates"
    } else {
        "terminate"
    };
    Some(
        cx.finding(meta)
            .severity(Severity::Suggestion)
            .parts(bus.transceivers.iter().copied())
            .part(connector)
            .parts(resistors.iter().copied())
            .related_nets(bus.lines.iter().flatten().copied())
            .message(format!(
                "{bus_name} bus of {} leaves the board on {reference}, and {} always {terminate} it with {}: that is right only at an end of the bus",
                designators(cx, bus.transceivers.iter().copied()),
                designators(cx, resistors.iter().copied()),
                format_si(fixed.ohms, Unit::Ohm),
            ))
            .fix(format!(
                "{SWITCHED}; on a board that always ends the bus, set `connectors.{reference}.bus_end = true`"
            ))
            .build(),
    )
}

/// The suggestion on one fixed resistance that stands for both terminations, about 60 Ω, where the bus leaves the
/// board. Two resistors of 120 Ω side by side are no such one.
pub(super) fn doubled(
    cx: &Ctx,
    meta: &'static CheckMeta,
    bus: &Bus,
    place: Option<Place>,
    bus_name: &str,
    ohms: Ohms,
) -> Option<Finding> {
    let connector = place
        .map(|p| p.connector)
        .or(bus.connectors.first().copied())?;
    let way = ways(cx, &bus.lines, ohms)
        .into_iter()
        .find(|way| way.fixed && way.ohms < ohms.min)?;
    let resistors = resistors(cx, &way.parts);
    let finding = cx
        .finding(meta)
        .severity(Severity::Suggestion)
        .parts(bus.transceivers.iter().copied())
        .part(connector)
        .parts(resistors.iter().copied())
        .related_nets(bus.lines.iter().flatten().copied())
        .message(format!(
            "{bus_name} bus of {} leaves the board on {}, but {} puts both of its terminations here ({}): the far end of the cable reflects, and a termination there would be a third",
            designators(cx, bus.transceivers.iter().copied()),
            cx.board().part(connector).designator,
            designators(cx, resistors.iter().copied()),
            format_si(way.ohms, Unit::Ohm),
        ))
        .fix(SWITCHED);
    let finding = match place {
        Some(place) => {
            let (name, value, source) = stated(cx, place);
            finding.fact(name, value, source)
        }
        None => finding,
    };
    Some(finding.build())
}

/// A way from the high line to the low line through a resistance
pub(super) struct Way {
    pub parts: Vec<PartId>,
    /// The nets between the parts, those on the lines included: part `i` joins net `i` and net `i + 1`
    pub nets: Vec<NetId>,
    pub ohms: f64,
    /// Nothing on it opens, and every value reads
    pub fixed: bool,
}

/// A step along a way: over a part to its net
struct Step {
    part: PartId,
    to: NetId,
    /// `None` when the value does not read
    ohms: Option<f64>,
    fixed: bool,
    /// Over a part whose contacts no source pairs
    unpaired: bool,
}

struct Walk {
    way: Way,
    /// The one unpaired part it passed, and how often
    unpaired: Option<(PartId, usize)>,
}

/// The ways between the lines with half the least termination or more, up to the largest. An unread value makes a way
/// that is not fixed.
pub(super) fn ways(cx: &Ctx, lines: &[BTreeSet<NetId>; 2], ohms: Ohms) -> Vec<Way> {
    let [high, low] = lines;
    let mut open: Vec<Walk> = high
        .iter()
        .map(|net| Walk {
            way: Way {
                parts: Vec::new(),
                nets: vec![*net],
                ohms: 0.0,
                fixed: true,
            },
            unpaired: None,
        })
        .collect();
    let paired: BTreeSet<PartId> = cx.conduction().edges.iter().map(|e| e.part).collect();
    let mut out = Vec::new();
    for _ in 0..STEPS_MAX {
        let Some(walk) = open.pop() else { break };
        let Some(&net) = walk.way.nets.last() else {
            continue;
        };
        for step in steps(cx, net, lines, &paired) {
            if high.contains(&step.to)
                || walk.way.nets.contains(&step.to)
                || cx.power().is_power_net(step.to)
            {
                continue;
            }
            let unpaired = match (step.unpaired, walk.unpaired) {
                (false, before) => before,
                (true, None) => Some((step.part, 1)),
                // Out through one contact of a relay and back through the other
                (true, Some((part, 1))) if part == step.part => Some((part, 2)),
                (true, Some(_)) => continue,
            };
            let mut parts = walk.way.parts.clone();
            parts.push(step.part);
            let mut nets = walk.way.nets.clone();
            nets.push(step.to);
            let way = Way {
                parts,
                nets,
                ohms: walk.way.ohms + step.ohms.unwrap_or(0.0),
                fixed: walk.way.fixed && step.fixed && step.ohms.is_some(),
            };
            if way.ohms > ohms.max {
                continue;
            }
            if low.contains(&step.to) {
                if way.ohms >= ohms.min / 2.0 || unread(cx, &way.parts) {
                    out.push(way);
                }
            } else if way.parts.len() < PARTS_MAX {
                open.push(Walk { way, unpaired });
            }
        }
    }
    out
}

/// Whether the value of a resistor among `parts` does not read
pub(super) fn unread(cx: &Ctx, parts: &[PartId]) -> bool {
    parts
        .iter()
        .any(|p| cx.classes().get(*p).is_resistor() && cx.values().get(*p).value.is_none())
}

/// The nets one part away from `net` that a termination may lead over
fn steps(
    cx: &Ctx,
    net: NetId,
    lines: &[BTreeSet<NetId>; 2],
    paired: &BTreeSet<PartId>,
) -> Vec<Step> {
    let b = cx.board();
    let mut out: Vec<Step> = cx
        .conduction()
        .edges_at(net)
        .filter_map(|e| {
            let (ohms, fixed) = match e.element {
                Element::Resistor(ohms) => (ohms, true),
                Element::Inductor
                | Element::Ferrite
                | Element::Short
                | Element::Fuse
                | Element::Capacitor(_) => {
                    (Some(0.0), cx.classes().get(e.part) != PartClass::Jumper)
                }
                Element::Switch | Element::PassGate | Element::Transistor { .. } => {
                    (Some(0.0), false)
                }
                _ => return None,
            };
            Some(Step {
                part: e.part,
                to: e.far(net),
                ohms,
                fixed,
                unpaired: false,
            })
        })
        .collect();
    let entered: BTreeSet<PartId> = net_pins(b, net).map(|p| b.pin(p).part).collect();
    for part in entered {
        if !cx.fitted(part) || paired.contains(&part) || !may_switch(cx, part, lines) {
            continue;
        }
        let nets: BTreeSet<NetId> = b
            .part(part)
            .pins
            .iter()
            .filter_map(|p| b.pin(*p).net)
            .collect();
        out.extend(nets.into_iter().map(|to| Step {
            part,
            to,
            ohms: Some(0.0),
            fixed: false,
            unpaired: true,
        }));
    }
    out
}

/// A part that may switch a termination though its contacts are not paired: a relay, a switch, a header for a jumper,
/// an IC. An IC on both lines is a transceiver or a protection array.
fn may_switch(cx: &Ctx, part: PartId, lines: &[BTreeSet<NetId>; 2]) -> bool {
    let b = cx.board();
    match cx.classes().get(part) {
        PartClass::Relay
        | PartClass::SolidStateRelay
        | PartClass::Switch { .. }
        | PartClass::AnalogSwitch
        | PartClass::LoadSwitch
        | PartClass::Isolator
        | PartClass::Jumper
        | PartClass::Connector { .. }
        | PartClass::Mated => true,
        PartClass::Ic | PartClass::Unknown => !lines.iter().all(|line| {
            let mut pins = b.part(part).pins.iter();
            pins.any(|p| b.pin(*p).net.is_some_and(|n| line.contains(&n)))
        }),
        _ => false,
    }
}
