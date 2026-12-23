//! What ends a CAN or RS-485 bus on this board

use super::reader::Reader;
use crate::buses::{InterfaceKind, Line, Member, Termination, Terminator};
use crate::conduction::Element;
use crate::interface::termination_pins;
use erc_model::{NetId, PartClass, PartId, natural_cmp};
use std::collections::BTreeSet;

/// Most parts between the two lines of a bus
const PARTS_MAX: usize = 6;
/// Most steps of one search, so that a net with many parts ends it
const STEPS_MAX: usize = 20_000;
/// Largest resistance between the lines that ends the bus, ohms; more of it only sets the idle level
const TERMINATION_OHMS_MAX: f64 = 1000.0;
/// Above this a resistor ends the bus only together with those parallel to it, ohms
const WHOLE_OHMS_MIN: f64 = 150.0;

/// A way between the two lines of a bus over at least one resistor
#[derive(Clone, Debug)]
struct Bridge {
    resistors: BTreeSet<PartId>,
    /// `None` when a value does not read
    ohms: Option<f64>,
    /// The parts that switch it on and off
    switches: BTreeSet<PartId>,
}

/// How a way passes a part
#[derive(Clone, Copy, Debug)]
enum Step {
    Resistor(Option<f64>),
    Through,
    Switched,
}

/// The termination of an interface with these lines and members
pub(super) fn termination(
    reader: &Reader<'_>,
    kind: InterfaceKind,
    lines: &[Line],
    members: &[Member],
) -> Termination {
    let pairs: &[[&str; 2]] = match kind {
        InterfaceKind::Can => &[["CAN_H", "CAN_L"]],
        InterfaceKind::Rs485 => &[["A", "B"], ["Y", "Z"]],
        InterfaceKind::Ddr => {
            return Termination::Unknown(
                "Neither resistors to the termination rail nor terminations in the memory are read"
                    .to_owned(),
            );
        }
        _ => return Termination::NotNeeded,
    };
    let nets = |signal: &str| -> BTreeSet<NetId> {
        let of_signal = lines.iter().filter(|l| l.signal == signal);
        of_signal.map(|l| l.net).collect()
    };
    let mut switched: Vec<Bridge> = Vec::new();
    let mut fixed: Vec<Bridge> = Vec::new();
    // Whether the pair a receiver listens to, the first, has no end of its own
    let mut is_receiver_open = false;
    let mut lacking: Vec<&str> = Vec::new();
    let mut is_whole = true;
    for (i, pair) in pairs.iter().enumerate() {
        let [from, to] = pair.map(nets);
        // Only a full-duplex bus has a second pair
        if i > 0 && from.is_empty() && to.is_empty() {
            continue;
        }
        let sides = [(pair[0], &from), (pair[1], &to)];
        let empty = sides.iter().filter(|(_, nets)| nets.is_empty());
        lacking.extend(empty.map(|(signal, _)| *signal));
        let mut search = Search {
            reader,
            from: &from,
            to: &to,
            bridges: Vec::new(),
            steps: 0,
        };
        for net in &from {
            search.go(*net, &mut Vec::new(), &mut vec![*net]);
        }
        is_whole &= search.steps < STEPS_MAX;
        let mut bridges = search.bridges;
        bridges.retain(|b| b.ohms.is_none_or(|ohms| ohms <= TERMINATION_OHMS_MAX));
        is_receiver_open |= i == 0 && bridges.is_empty() && !from.is_empty() && !to.is_empty();
        for bridge in bridges {
            let to = if bridge.switches.is_empty() {
                &mut fixed
            } else {
                &mut switched
            };
            to.push(bridge);
        }
    }
    if is_receiver_open && !(fixed.is_empty() && switched.is_empty()) {
        let all = fixed.iter().chain(&switched);
        let parts: BTreeSet<PartId> = all.flat_map(|b| b.resistors.iter().copied()).collect();
        let parts = designators(reader, &parts);
        return Termination::Unknown(format!("{parts} between Y and Z, nothing between A and B"));
    }
    if !fixed.is_empty() {
        return Termination::Fitted(terminators(fixed));
    }
    if !switched.is_empty() {
        return Termination::Unknown(switchable(reader, &switched));
    }
    if !lacking.is_empty() {
        let verb = if lacking.len() == 1 { "is" } else { "are" };
        let signals = lacking.join(" and ");
        return Termination::Unknown(format!("{signals} {verb} not found on this board"));
    }
    if !is_whole {
        return Termination::Unknown("Too many parts lie between the lines to follow".to_owned());
    }
    let own: BTreeSet<PartId> = members.iter().map(|m| m.part).collect();
    let own: Vec<String> = own.iter().filter_map(|p| inside(reader, *p)).collect();
    if !own.is_empty() {
        return Termination::Unknown(own.join("; "));
    }
    Termination::Missing
}

/// Why a termination behind switches is not known
fn switchable(reader: &Reader<'_>, switched: &[Bridge]) -> String {
    let all = |of: fn(&Bridge) -> &BTreeSet<PartId>| -> BTreeSet<PartId> {
        switched
            .iter()
            .flat_map(|b| of(b).iter().copied())
            .collect()
    };
    let resistors = designators(reader, &all(|b| &b.resistors));
    let switches = designators(reader, &all(|b| &b.switches));
    format!("{resistors} can be switched on and off by {switches}")
}

fn designators(reader: &Reader<'_>, parts: &BTreeSet<PartId>) -> String {
    let board = reader.inputs.view.board;
    let names = parts.iter().map(|p| board.part(*p).designator.as_str());
    let mut names: Vec<&str> = names.collect();
    names.sort_by(|a, b| natural_cmp(a, b));
    names.join(", ")
}

/// `U1 has a termination inside, switched by its pin TERM`, for an IC with such a pin
fn inside(reader: &Reader<'_>, part: PartId) -> Option<String> {
    let board = reader.inputs.view.board;
    if !reader.inputs.classes.get(part).is_ic() {
        return None;
    }
    let pins = termination_pins(board, part);
    let names: Vec<&str> = pins.iter().map(|p| board.pin(*p).name.as_str()).collect();
    let word = match names.len() {
        0 => return None,
        1 => "pin",
        _ => "pins",
    };
    let part = &board.part(part).designator;
    let names = names.join(" and ");
    Some(format!(
        "{part} has a termination inside, switched by its {word} {names}"
    ))
}

/// The terminations that fixed bridges make: each one that ends the bus alone, and the large ones in parallel as one
fn terminators(bridges: Vec<Bridge>) -> Vec<Terminator> {
    let mut out: Vec<Bridge> = Vec::new();
    let mut parallel: Option<Bridge> = None;
    for bridge in bridges {
        // Ways that share a resistor are one network, whose resistance is not worked out
        let shared = |b: &Bridge| !b.resistors.is_disjoint(&bridge.resistors);
        if let Some(known) = out.iter_mut().chain(&mut parallel).find(|b| shared(b)) {
            if known.resistors != bridge.resistors {
                known.resistors.extend(bridge.resistors);
                known.ohms = None;
            }
            continue;
        }
        match (&mut parallel, bridge.ohms) {
            (Some(known), Some(ohms)) if ohms > WHOLE_OHMS_MIN => {
                known.resistors.extend(bridge.resistors);
                known.ohms = known.ohms.map(|r| r * ohms / (r + ohms));
            }
            (None, Some(ohms)) if ohms > WHOLE_OHMS_MIN => parallel = Some(bridge),
            _ => out.push(bridge),
        }
    }
    out.extend(parallel);
    let mut out: Vec<Terminator> = out
        .into_iter()
        .map(|b| Terminator {
            parts: b.resistors.into_iter().collect(),
            ohms: b.ohms,
        })
        .collect();
    out.sort_by(|a, b| a.parts.cmp(&b.parts));
    out
}

/// A search for the ways from the nets of one line to those of the other
struct Search<'a> {
    reader: &'a Reader<'a>,
    from: &'a BTreeSet<NetId>,
    to: &'a BTreeSet<NetId>,
    bridges: Vec<Bridge>,
    steps: usize,
}

impl Search<'_> {
    /// Follows every way on from `net`; `way` and `seen` are the parts and the nets passed up to it
    fn go(&mut self, net: NetId, way: &mut Vec<(PartId, Step)>, seen: &mut Vec<NetId>) {
        if way.len() >= PARTS_MAX {
            return;
        }
        for (part, step, far) in self.ways(net) {
            self.steps += 1;
            if self.steps >= STEPS_MAX {
                return;
            }
            let is_end = self.reader.inputs.power.is_power_net(far);
            if is_end || seen.contains(&far) || self.from.contains(&far) {
                continue;
            }
            way.push((part, step));
            if self.to.contains(&far) {
                self.keep(way);
            } else {
                seen.push(far);
                self.go(far, way, seen);
                seen.pop();
            }
            way.pop();
        }
    }

    /// The parts a current between the lines passes from `net`, and where to. A relay has no channel of its own in the
    /// conduction graph, so any two of its pins may be a contact.
    fn ways(&self, net: NetId) -> Vec<(PartId, Step, NetId)> {
        let inputs = self.reader.inputs;
        let board = inputs.view.board;
        let edges = inputs.conduction.edges_at(net).filter_map(|edge| {
            let step = match edge.element {
                Element::Resistor(ohms) => Step::Resistor(ohms),
                // A capacitor behind the resistor ends the bus for the edges
                Element::Inductor
                | Element::Ferrite
                | Element::Short
                | Element::Fuse
                | Element::Capacitor(_) => Step::Through,
                Element::Switch | Element::PassGate | Element::Transistor { .. } => Step::Switched,
                _ => return None,
            };
            Some((edge.part, step, edge.far(net)))
        });
        let mut out: Vec<(PartId, Step, NetId)> = edges.collect();
        let relays: BTreeSet<PartId> = self
            .reader
            .pins(net)
            .map(|p| board.pin(p).part)
            .filter(|p| {
                let class = inputs.classes.get(*p);
                matches!(class, PartClass::Relay | PartClass::SolidStateRelay)
            })
            .collect();
        for relay in relays {
            let nets: BTreeSet<NetId> = board
                .part(relay)
                .pins
                .iter()
                .filter_map(|p| board.pin(*p).net)
                .collect();
            let others = nets.into_iter().filter(|n| *n != net);
            out.extend(others.map(|n| (relay, Step::Switched, n)));
        }
        out
    }

    /// Keeps a way that has a resistor on it
    fn keep(&mut self, way: &[(PartId, Step)]) {
        let mut bridge = Bridge {
            resistors: BTreeSet::new(),
            ohms: Some(0.0),
            switches: BTreeSet::new(),
        };
        for (part, step) in way {
            match step {
                Step::Resistor(ohms) => {
                    bridge.resistors.insert(*part);
                    bridge.ohms = bridge.ohms.zip(*ohms).map(|(sum, ohms)| sum + ohms);
                }
                Step::Through => {}
                Step::Switched => {
                    bridge.switches.insert(*part);
                }
            }
        }
        if !bridge.resistors.is_empty() {
            self.bridges.push(bridge);
        }
    }
}
