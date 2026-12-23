//! Resistance between nets (RPT-12): what an ohmmeter between two nets shows, through resistors, windings, contacts
//! and switched-on MOSFETs, with the ways beside the shortest one.
//!
//! `solve` works out a network of resistances, on plain numbers. The network comes from
//! `erc_analysis::conduction`. A diode, a Zener diode or a bipolar transistor has no resistance that one number
//! gives, so it is no part of the network.

use crate::circuit::Circuit;
use crate::entry::{Cell, Entry, Figure, Input, Table, Value};
use crate::input::{InputKind, InputSpec, Inputs};
use crate::reading::{Known, Missing, Reading, Spread, compute};
use crate::registry::{Answer, Calculation};
use crate::unit::Unit;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_model::passive::PassiveParam;
use erc_model::system::JOIN;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// A part with less than this share of the resistance is counted but not listed
const SHARE_MIN: f64 = 1e-3;
/// With less than this share a part carries no current: what is left is the rounding of the arithmetic
const SHARE_NONE: f64 = 1e-9;
/// Two results closer than this, as a share of one, are the same
const SAME: f64 = 1e-9;
/// Parts of unknown resistance are left to the ends of the result when they move it by less than this share
const UNKNOWN_SPAN_MAX: f64 = 0.01;
/// Below this resistance the copper of the board counts too, ohms
const COPPER_MATTERS: f64 = 1.0;
/// The resistance of a closed contact when nobody gives one, ohms
const CONTACT_ASSUMED: Spread = Spread {
    low: 0.0,
    nominal: 0.05,
    high: 0.1,
};
/// How many ICs a note names
const NAMES_MAX: usize = 5;
/// The search for the lowest way counts in nanoohms
const NANO: f64 = 1e9;
/// What the search takes for a resistor without a value, ohms
const UNKNOWN_RESISTOR: f64 = 1e3;
/// What the search takes for any other part of unknown resistance, ohms
const UNKNOWN_CHANNEL: f64 = 0.1;
/// The data of a MOSFET's on-resistance with the gate voltage it holds at, V; the first that a part has counts.
/// `rds_on` holds at `rds_on_vgs`, the lowest gate voltage that the datasheet specifies.
const ON_RESISTANCES: [(&str, Option<f64>); 3] = [
    ("rds_on", None),
    ("rds_on_4v5", Some(4.5)),
    ("rds_on_10v", Some(10.0)),
];

/// The resistance between two nets through resistors, connectors, FETs and switches.
pub static CALC: Calculation = Calculation {
    name: "resistance",
    title: "Resistance between nets",
    summary: "The resistance between two nets through resistors, connectors, FETs and switches.",
    features: &["RPT-12"],
    inputs: INPUTS,
    run,
};

const INPUTS: &[InputSpec] = &[
    InputSpec {
        key: "from",
        title: "From net",
        help: "The net where the resistance starts. Without both nets there is no resistance to compute.",
        kind: InputKind::Net,
    },
    InputSpec {
        key: "to",
        title: "To net",
        help: "The net where the resistance ends. Without both nets there is no resistance to compute.",
        kind: InputKind::Net,
    },
    InputSpec {
        key: "contact",
        title: "Contact resistance",
        help: "The resistance of one closed switch, button or jumper. Without it, 50 mΩ counts, from 0 Ω to 100 mΩ.",
        kind: InputKind::Number {
            unit: Unit::Ohm,
            default: None,
            min: 0.0,
            max: 1e3,
        },
    },
];

/// A resistance between two nodes of a network
#[derive(Clone, Copy, Debug, PartialEq)]
struct Branch {
    /// The nodes, by any numbers
    ends: (usize, usize),
    /// 0 joins the nodes, infinity leaves them apart
    ohms: f64,
}

/// The resistance of a network between two of its nodes
#[derive(Clone, Debug, PartialEq)]
struct Solved {
    /// The resistance between the two nodes, ohms
    ohms: f64,
    /// For each branch, the share of the power that it turns into heat, which is its share of the resistance. They
    /// add up to 1. A branch that is 1 % larger raises the resistance by its share of 1 %.
    shares: Vec<f64>,
}

/// The conductance from one node to each of its neighbours, siemens
type Star = BTreeMap<usize, f64>;

/// The resistance between two nodes of a network; `None` when nothing connects them.
///
/// Takes out one node after the other by the star-mesh transform, which is Kirchhoff's current law solved for that
/// node: neighbours with the conductances g and h to a node get g·h / Σg between them. The voltages at 1 A then
/// follow from the last node taken out back to the first.
fn solve(branches: &[Branch], from: usize, to: usize) -> Option<Solved> {
    let joined = joined_nodes(branches);
    let (from, to) = (root(&joined, from), root(&joined, to));
    if from == to {
        return Some(Solved {
            ohms: 0.0,
            shares: vec![0.0; branches.len()],
        });
    }
    let ends = |branch: &Branch| (root(&joined, branch.ends.0), root(&joined, branch.ends.1));
    let mut stars: BTreeMap<usize, Star> = BTreeMap::new();
    for branch in branches.iter().filter(|b| b.ohms.is_finite()) {
        let (a, b) = ends(branch);
        if a != b {
            for (near, far) in [(a, b), (b, a)] {
                *stars.entry(near).or_default().entry(far).or_insert(0.0) += 1.0 / branch.ohms;
            }
        }
    }
    let reached = reached(&stars, from);
    stars.retain(|node, _| reached.contains(node));
    let gone = take_out(&mut stars, [from, to]);
    let ohms = 1.0 / stars.get(&from)?.get(&to)?;
    let mut volts = BTreeMap::from([(from, ohms), (to, 0.0)]);
    for (node, star) in gone.iter().rev() {
        let sum: f64 = star.iter().map(|(far, siemens)| siemens * volts[far]).sum();
        volts.insert(*node, sum / star.values().sum::<f64>());
    }
    let share = |branch: &Branch| {
        let (a, b) = ends(branch);
        match (volts.get(&a), volts.get(&b)) {
            (Some(high), Some(low)) if a != b && branch.ohms.is_finite() => {
                (high - low).powi(2) / (branch.ohms * ohms)
            }
            _ => 0.0,
        }
    };
    Some(Solved {
        ohms,
        shares: branches.iter().map(share).collect(),
    })
}

/// For each node that a branch of 0 Ω joins to another, that other one
fn joined_nodes(branches: &[Branch]) -> BTreeMap<usize, usize> {
    let mut joined = BTreeMap::new();
    for branch in branches.iter().filter(|b| b.ohms == 0.0) {
        let (a, b) = (root(&joined, branch.ends.0), root(&joined, branch.ends.1));
        if a != b {
            joined.insert(a, b);
        }
    }
    joined
}

/// The node that stands for all those joined to `node`
fn root(joined: &BTreeMap<usize, usize>, mut node: usize) -> usize {
    while let Some(next) = joined.get(&node) {
        node = *next;
    }
    node
}

/// The nodes connected to `from`, with itself
fn reached(stars: &BTreeMap<usize, Star>, from: usize) -> BTreeSet<usize> {
    let mut reached = BTreeSet::from([from]);
    let mut open = vec![from];
    while let Some(node) = open.pop() {
        for far in stars.get(&node).into_iter().flat_map(Star::keys) {
            if reached.insert(*far) {
                open.push(*far);
            }
        }
    }
    reached
}

/// Takes every node but `keep` out of the network, one with the fewest neighbours first. Gives them in that order,
/// each with its neighbours at the time.
fn take_out(stars: &mut BTreeMap<usize, Star>, keep: [usize; 2]) -> Vec<(usize, Star)> {
    let inner = stars.iter().filter(|(node, _)| !keep.contains(node));
    let mut order: BTreeSet<(usize, usize)> =
        inner.map(|(node, star)| (star.len(), *node)).collect();
    let mut gone = Vec::with_capacity(order.len());
    while let Some((_, node)) = order.pop_first() {
        let Some(star) = stars.remove(&node) else {
            continue;
        };
        let all: f64 = star.values().sum();
        for (near, g) in &star {
            let Some(own) = stars.get_mut(near) else {
                continue;
            };
            let before = own.len();
            own.remove(&node);
            for (far, h) in star.iter().filter(|(far, _)| *far != near) {
                *own.entry(*far).or_insert(0.0) += g * h / all;
            }
            if order.remove(&(before, *near)) {
                order.insert((own.len(), *near));
            }
        }
        gone.push((node, star));
    }
    gone
}

fn run(cx: &Circuit, inputs: &Inputs) -> Answer {
    let (Some(from), Some(to)) = (inputs.net("from"), inputs.net("to")) else {
        return Answer::none(
            "Give the two nets as `from` and `to`: the resistance is between them.",
        );
    };
    if from == to {
        let name = cx.net_name(from);
        return Answer::none(format!(
            "`from` and `to` are the same net, {name}: there is no part between them."
        ));
    }
    let contact = inputs.known("contact", "Contact resistance");
    let network = Network::of(cx, from, to, &contact.unwrap_or_else(assumed_contact));
    match network.lowest_way() {
        Some(way) => Answer::of(vec![Found::of(&network, way).entry()], ""),
        None => Answer::none(network.why_none()),
    }
}

/// A closed contact as nobody states it
fn assumed_contact() -> Known {
    Known::assumed(
        "Contact resistance",
        CONTACT_ASSUMED,
        Unit::Ohm,
        "at most 100 mΩ for a closed contact in good condition; the input `contact` states another value",
    )
}

/// The resistance of a channel, and whether something has to close it
struct Channel {
    ohms: Reading,
    is_switched: bool,
}

/// A channel that always conducts
fn fixed(ohms: Reading) -> Channel {
    Channel {
        ohms,
        is_switched: false,
    }
}

/// A channel that conducts only when it is on
fn switched(ohms: Reading) -> Channel {
    Channel {
        ohms,
        is_switched: true,
    }
}

/// The resistance of an edge of the conduction graph; `None` for one that has none: a capacitor blocks a direct
/// current, and the voltage across a diode or a bipolar transistor does not follow the current
fn channel(cx: &Circuit, edge: &Edge, contact: &Known) -> Option<Channel> {
    let part = edge.part;
    let name = cx.part_name(part);
    Some(match edge.element {
        Element::Resistor(_) => fixed(resistor(cx, part)),
        Element::Inductor | Element::Ferrite => fixed(winding(cx, part)),
        Element::Short => {
            let rule = "a net tie, a closed jumper or pins joined in the part".to_owned();
            let source = Provenance::Derived { rule };
            fixed(Ok(Known::input(
                name,
                Spread::exact(0.0),
                Unit::Ohm,
                source,
            )))
        }
        Element::Fuse => fixed(Err(Missing::new(format!(
            "No source states the resistance of the fuse {name}: its datasheet does, but part files have no figure for it."
        )))),
        Element::Switch => switched(Ok(contact.clone())),
        Element::PassGate => switched(Err(Missing::new(format!(
            "No source states the on-resistance of {name}: its datasheet does, but part files have no figure for that of an analog switch."
        )))),
        Element::Transistor { .. } => match cx.classes.get(part) {
            _ if is_mosfet(cx, part) => switched(mosfet(cx, part)),
            _ => return None,
        },
        Element::Capacitor(_)
        | Element::Diode
        | Element::Zener
        | Element::Clamp
        | Element::BodyDiode
        | Element::Buffered
        | Element::Isolated
        | Element::Coupled => return None,
    })
}

fn resistor(cx: &Circuit, part: PartId) -> Reading {
    let known = cx.main_value(part)?;
    if known.unit != Unit::Ohm {
        return Err(Missing::new(format!(
            "The value of {} is no resistance.",
            cx.part_name(part)
        )));
    }
    Ok(known)
}

/// The resistance of a winding. Datasheets give the highest one, so the low end is 0 Ω.
fn winding(cx: &Circuit, part: PartId) -> Reading {
    let stated = cx.param(part, PassiveParam::Dcr, Unit::Ohm, f64::max)?;
    let highest = stated.spread.high;
    let mut known = stated;
    known.spread = Spread::new(0.0, highest, highest);
    Ok(known)
}

/// Whether a transistor is a MOSFET: by its class, or when no source states the kind, by a gate among its pins
fn is_mosfet(cx: &Circuit, part: PartId) -> bool {
    match cx.classes.get(part) {
        PartClass::Mosfet { .. } => true,
        PartClass::Transistor => gates(cx, part).next().is_some(),
        _ => false,
    }
}

/// The gate pins of a transistor, by their names (`G`, `G1`, `1G`, `GATE`) or by the pin model
fn gates<'a>(cx: &'a Circuit, part: PartId) -> impl Iterator<Item = PinId> + 'a {
    let board = cx.board();
    let pins = board.part(part).pins.iter().copied();
    pins.filter(move |pin| {
        let name = board.pin(*pin).name.as_str();
        let name = name.trim_matches(|c: char| c.is_ascii_digit() || c == '_');
        let is_named = ["G", "GATE"].iter().any(|g| name.eq_ignore_ascii_case(g));
        is_named || cx.pins.what(*pin) == Some(PinUse::Gate)
    })
}

/// Whether several elements of one part connect the nets of an edge. The conduction graph has one edge for them, so
/// one element's resistance is too high.
fn is_paralleled(cx: &Circuit, edges: &[Edge], edge: &Edge) -> bool {
    let board = cx.board();
    let own = || edges.iter().filter(|e| e.part == edge.part);
    match edge.element {
        Element::Resistor(_) => {
            let pins = || board.part(edge.part).pins.iter().map(|p| board.pin(*p));
            let connected = pins().filter(|p| p.net.is_some()).count();
            let on = |net: NetId| pins().filter(|p| p.net == Some(net)).count();
            let (a, b) = (on(edge.a), on(edge.b));
            // A bussed array has one pin more than elements, any other two pins for each
            let is_bussed = pins().any(|p| p.name.to_lowercase().starts_with("com"));
            match is_bussed {
                true => a.max(b) > 1 && own().count() + 1 < connected,
                false => a.min(b) > 1 && own().count() * 2 < connected,
            }
        }
        Element::Transistor {
            control: Some(gate),
        } => {
            let on_gate = gates(cx, edge.part).filter(|p| board.pin(*p).net == Some(gate));
            let same = own().filter(|e| e.element == edge.element);
            same.count() < on_gate.count()
        }
        _ => false,
    }
}

/// The edges of the shunts with four terminals (`Device:R_Shunt`), which the conduction graph has none for: the
/// resistor between the current pins 1 and 4, and each sense pin joined to its current pin
fn four_terminal_shunts(cx: &Circuit) -> Vec<Edge> {
    let board = cx.board();
    let mut out = Vec::new();
    for part in cx.view.fitted_components() {
        let inst = board.part(part);
        let is_shunt = cx.classes.get(part).is_resistor()
            && inst.lib_id.ends_with("R_Shunt")
            && inst.pins.len() == 4
            && !cx.conduction.edges.iter().any(|e| e.part == part);
        if !is_shunt {
            continue;
        }
        let pin = |number: &str| {
            let mut pins = inst.pins.iter().copied();
            pins.find(|p| board.pin(*p).number == number)
        };
        let resistor = Element::Resistor(cx.values.get(part).value);
        let channels = [
            (resistor, "1", "4"),
            (Element::Short, "1", "2"),
            (Element::Short, "4", "3"),
        ];
        for (element, a, b) in channels {
            let (Some(pin_a), Some(pin_b)) = (pin(a), pin(b)) else {
                continue;
            };
            let (Some(a), Some(b)) = (board.pin(pin_a).net, board.pin(pin_b).net) else {
                continue;
            };
            if a != b {
                out.push(Edge {
                    part,
                    element,
                    a,
                    b,
                    pins: (pin_a, pin_b),
                });
            }
        }
    }
    out
}

/// The on-resistance of a MOSFET as its datasheet gives it, at 25 °C
struct OnResistance {
    spread: Spread,
    /// Whether the datasheet gives a highest value, not only a typical one
    has_max: bool,
    /// The gate voltage it holds at, V
    gate: Option<f64>,
    doc: String,
}

fn on_resistance(cx: &Circuit, part: PartId) -> Option<OnResistance> {
    let figures = &cx.data.get(part)?.data.figures;
    ON_RESISTANCES.iter().find_map(|(key, gate)| {
        let figure = figures.get(*key)?;
        let high = figure.max.or(figure.typ)?;
        let nominal = figure.typ.unwrap_or(high);
        // A typical value is no lower limit
        Some(OnResistance {
            spread: Spread::new(figure.min.unwrap_or(0.0), nominal, high),
            has_max: figure.max.is_some(),
            gate: gate.or_else(|| figures.get("rds_on_vgs")?.min),
            doc: figure.doc.clone(),
        })
    })
}

fn mosfet(cx: &Circuit, part: PartId) -> Reading {
    let name = cx.part_name(part);
    let on = on_resistance(cx, part).ok_or_else(|| {
        Missing::new(format!(
            "No source states the on-resistance of {name}: a part file for its MPN with the figure `rds_on` would."
        ))
    })?;
    let source = Provenance::Datasheet { doc: on.doc };
    let name = format!("{name} on-resistance");
    Ok(Known::input(name, on.spread, Unit::Ohm, source))
}

/// The parts of a board that conduct, as a network between two nets
struct Network<'a> {
    cx: &'a Circuit<'a>,
    from: NetId,
    to: NetId,
    edges: Vec<Edge>,
    /// For each edge its resistance, when it has one
    channels: Vec<Option<Channel>>,
    /// The edges at each net
    at: BTreeMap<NetId, Vec<usize>>,
}

/// A net that the search came to
#[derive(Clone, Copy)]
struct Step {
    net: NetId,
    /// The edge it came over, and the step before
    came: Option<(usize, usize)>,
}

impl<'a> Network<'a> {
    fn of(cx: &'a Circuit<'a>, from: NetId, to: NetId, contact: &Known) -> Network<'a> {
        let mut edges = cx.conduction.edges.clone();
        edges.extend(four_terminal_shunts(cx));
        let mut at: BTreeMap<NetId, Vec<usize>> = BTreeMap::new();
        for (i, edge) in edges.iter().enumerate() {
            at.entry(edge.a).or_default().push(i);
            at.entry(edge.b).or_default().push(i);
        }
        let channel_of = |edge: &Edge| {
            let mut channel = channel(cx, edge, contact)?;
            if channel.ohms.is_ok() && is_paralleled(cx, &edges, edge) {
                channel.ohms = Err(Missing::new(format!(
                    "Several elements of {} connect {} and {}: together they have less than the resistance of one, and how many there are is not worked out.",
                    cx.part_name(edge.part),
                    cx.net_name(edge.a),
                    cx.net_name(edge.b),
                )));
            }
            Some(channel)
        };
        let channels = edges.iter().map(channel_of).collect();
        Network {
            cx,
            from,
            to,
            edges,
            channels,
            at,
        }
    }

    /// The way with the least resistance between the nets, as edges from the first net on. A way over a ground comes
    /// last, and one that has to switch something to the ground after all others: the low side of a half bridge is
    /// not on when the high side is.
    fn lowest_way(&self) -> Option<Vec<usize>> {
        let any = |i: usize| self.channels[i].as_ref().map(|c| self.cost(i, c));
        let always = |i: usize| {
            let channel = self.channels[i].as_ref().filter(|c| !c.is_switched);
            channel.map(|c| self.cost(i, c))
        };
        let is_no_ground = |net: NetId| !self.cx.power.is_ground(net);
        self.search(any, is_no_ground)
            .or_else(|| self.search(always, |_| true))
            .or_else(|| self.search(any, |_| true))
    }

    /// What the search counts for an edge, nanoohms; every part costs something, so that fewer parts win
    fn cost(&self, edge: usize, channel: &Channel) -> u64 {
        let ohms = match (&channel.ohms, self.edges[edge].element) {
            (Ok(known), _) => known.spread.nominal,
            (Err(_), Element::Resistor(_)) => UNKNOWN_RESISTOR,
            (Err(_), _) => UNKNOWN_CHANNEL,
        };
        ((ohms * NANO) as u64).saturating_add(1)
    }

    /// The pin of a switch or mux at a net: of the throws on one pin, one conducts at a time
    fn throw(&self, edge: usize, net: NetId) -> Option<PinId> {
        let edge = &self.edges[edge];
        matches!(edge.element, Element::Switch | Element::PassGate).then(|| edge.pin_at(net))
    }

    /// The way of the least `cost` from the first net to the second, by Dijkstra's algorithm. An edge without a cost
    /// is not taken, and a net that is not `passable` not left. No way passes a net twice, nor goes from one throw of
    /// a switch to another.
    fn search(
        &self,
        cost: impl Fn(usize) -> Option<u64>,
        passable: impl Fn(NetId) -> bool,
    ) -> Option<Vec<usize>> {
        let mut steps = vec![Step {
            net: self.from,
            came: None,
        }];
        let mut queue = BinaryHeap::from([Reverse((0u64, 0usize))]);
        // A net reached over a throw does not lead to the other throws, so it is left once more when it is reached
        // in another way
        let mut left: BTreeMap<NetId, Vec<Option<PinId>>> = BTreeMap::new();
        while let Some(Reverse((sum, at))) = queue.pop() {
            let Step { net, came } = steps[at];
            if net == self.to {
                return Some(way_to(&steps, at));
            }
            if net != self.from && !passable(net) {
                continue;
            }
            let throw = came.and_then(|(edge, _)| self.throw(edge, net));
            let before = left.entry(net).or_default();
            if before.len() > 1 || before.contains(&None) || before.contains(&throw) {
                continue;
            }
            before.push(throw);
            for &edge in self.at.get(&net).into_iter().flatten() {
                let far = self.edges[edge].far(net);
                let is_other_throw = throw.is_some() && self.throw(edge, net) == throw;
                if is_other_throw || is_passed(&steps, at, far) {
                    continue;
                }
                if let Some(cost) = cost(edge) {
                    queue.push(Reverse((sum.saturating_add(cost), steps.len())));
                    steps.push(Step {
                        net: far,
                        came: Some((edge, at)),
                    });
                }
            }
        }
        None
    }

    /// The switches that are on when the way conducts: those on it, and the transistors that turn on with them
    fn switched_on(&self, way: &[usize]) -> Vec<usize> {
        let is_switched = |i: &usize| self.channels[*i].as_ref().is_some_and(|c| c.is_switched);
        let on_way: Vec<usize> = way.iter().copied().filter(is_switched).collect();
        let others = (0..self.edges.len()).filter(|i| !on_way.contains(i) && is_switched(i));
        let with: Vec<usize> = others
            .filter(|i| on_way.iter().any(|on| self.goes_with(*on, *i)))
            .collect();
        [on_way, with].concat()
    }

    /// Whether a transistor is on when another is: one of the same kind between the same nets, or on the same gate
    /// signal. Two on one gate only count when it is known that not one is N-channel and one P-channel.
    fn goes_with(&self, on: usize, other: usize) -> bool {
        let (on, other) = (&self.edges[on], &self.edges[other]);
        let (Element::Transistor { control }, Element::Transistor { control: gate }) =
            (on.element, other.element)
        else {
            return false;
        };
        let classes = self.cx.classes;
        if classes.get(on.part) != classes.get(other.part) {
            return false;
        }
        // The graph gives a MOSFET its body diode only when its channel type is known
        let has_type = |part: PartId| {
            let mut own = self.edges.iter().filter(|e| e.part == part);
            own.any(|e| e.element == Element::BodyDiode)
        };
        let same_nets = [(on.a, on.b), (on.b, on.a)].contains(&(other.a, other.b));
        let same_gate = gate.is_some_and(|g| !self.cx.power.is_power_net(g)) && gate == control;
        same_nets || (same_gate && has_type(on.part) && has_type(other.part))
    }

    /// The network of the edges `used` at the resistance that `pick` gives each
    fn solved(&self, used: &[usize], pick: impl Fn(usize, &Reading) -> f64) -> Option<Solved> {
        let branch = |i: &usize| Branch {
            ends: (self.edges[*i].a.index(), self.edges[*i].b.index()),
            ohms: self.channels[*i]
                .as_ref()
                .map_or(f64::INFINITY, |c| pick(*i, &c.ohms)),
        };
        let branches: Vec<Branch> = used.iter().map(branch).collect();
        solve(&branches, self.from.index(), self.to.index())
    }

    /// The resistance with only the edges `used`; `None` when they do not connect the nets.
    ///
    /// The ends are those of all parts at once: by Rayleigh's monotonicity law no resistance of a network falls when
    /// one of its resistors rises (Doyle and Snell, "Random Walks and Electric Networks"). A part of unknown
    /// resistance is something between a wire and a gap, which gives the ends in the same way.
    fn measured(&self, used: &[usize], way: &[usize]) -> Option<Measured> {
        let at = |of: fn(&Spread) -> f64, unknown: f64| {
            self.solved(used, |_, r| r.as_ref().map_or(unknown, |k| of(&k.spread)))
        };
        let low = at(|s| s.low, 0.0)?;
        let as_wires = at(|s| s.nominal, 0.0)?;
        let as_gaps = at(|s| s.nominal, f64::INFINITY);
        let high = at(|s| s.high, f64::INFINITY);
        let shares: BTreeMap<usize, f64> = match &as_gaps {
            Some(solved) => used.iter().copied().zip(solved.shares.clone()).collect(),
            None => BTreeMap::new(),
        };
        let is_settled = as_gaps
            .as_ref()
            .is_some_and(|g| g.ohms - as_wires.ohms <= SAME * g.ohms);
        let unknown = match is_settled {
            true => None,
            false => self.main_unknown(used, way),
        };
        let known = |spread: Spread| Known {
            spread,
            unit: Unit::Ohm,
            inputs: self.inputs(way, &shares),
        };
        let ohms = match (as_gaps, high) {
            (Some(gaps), Some(high))
                if gaps.ohms - as_wires.ohms <= UNKNOWN_SPAN_MAX * gaps.ohms =>
            {
                let middle = f64::midpoint(gaps.ohms, as_wires.ohms);
                let end = |ohms: f64| match (ohms - middle).abs() <= SAME * middle {
                    true => middle,
                    false => ohms,
                };
                Ok(known(Spread::new(end(low.ohms), middle, end(high.ohms))))
            }
            _ => Err(self.missing(unknown, way)),
        };
        let at_least = (ohms.is_err() && low.ohms > 0.0).then(|| known(Spread::exact(low.ohms)));
        Some(Measured {
            ohms,
            at_least,
            shares,
            unknown,
        })
    }

    fn is_unknown(&self, edge: usize) -> bool {
        self.channels[edge]
            .as_ref()
            .is_some_and(|c| c.ohms.is_err())
    }

    /// The part of unknown resistance that matters most: the first on the way, else the one that alone would lower
    /// the result the most
    fn main_unknown(&self, used: &[usize], way: &[usize]) -> Option<usize> {
        let on_way = way.iter().copied().find(|i| self.is_unknown(*i));
        on_way.or_else(|| {
            let with_wire = |wire: usize| {
                let gap = |i: usize| if i == wire { 0.0 } else { f64::INFINITY };
                let pick = |i: usize, r: &Reading| {
                    r.as_ref().map_or_else(|_| gap(i), |k| k.spread.nominal)
                };
                self.solved(used, pick).map_or(f64::INFINITY, |s| s.ohms)
            };
            let unknown = used.iter().copied().filter(|i| self.is_unknown(*i));
            let each = unknown.map(|i| (i, with_wire(i)));
            each.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
        })
    }

    /// Why the resistance is not known: the reason of the main part, and how many more there are on the way
    fn missing(&self, main: Option<usize>, way: &[usize]) -> Missing {
        let channel = main.and_then(|i| self.channels[i].as_ref());
        let Some(Err(reason)) = channel.map(|c| &c.ohms) else {
            return Missing::new("The network gives no finite resistance.");
        };
        let main = main.map(|i| self.edges[i].part);
        let others = way.iter().filter(|i| self.is_unknown(**i));
        let mut others: BTreeSet<PartId> = others.map(|i| self.edges[*i].part).collect();
        others.retain(|part| Some(*part) != main);
        if others.is_empty() {
            return reason.clone();
        }
        let others = names(self.cx, others);
        Missing::new(format!("{reason} The same is missing for {others}."))
    }

    /// The sources of the resistances that make up the result, those on the way first
    fn inputs(&self, way: &[usize], shares: &BTreeMap<usize, f64>) -> Vec<Input> {
        let beside = shares.iter().filter(|(_, share)| **share >= SHARE_MIN);
        let mut inputs: Vec<Input> = Vec::new();
        for i in way.iter().chain(beside.map(|(i, _)| i)) {
            let Some(Ok(known)) = self.channels[*i].as_ref().map(|c| &c.ohms) else {
                continue;
            };
            for input in &known.inputs {
                if !inputs.contains(input) {
                    inputs.push(input.clone());
                }
            }
        }
        inputs
    }

    /// Why there is no resistance: what is between the nets instead
    fn why_none(&self) -> String {
        let cx = self.cx;
        let (from, to) = (cx.net_name(self.from), cx.net_name(self.to));
        // One part without a resistance costs more than any number of others, so that the fewest are named
        let cost = |i: usize| {
            Some(match self.channels[i] {
                Some(_) => 1,
                None => self.edges.len() as u64 + 1,
            })
        };
        let way = self.search(cost, |net| !cx.power.is_ground(net));
        let blocks = way.unwrap_or_default().into_iter();
        let blocks = blocks.filter(|i| self.channels[*i].is_none()).map(|i| {
            let edge = &self.edges[i];
            format!("{} ({})", cx.part_name(edge.part), kind(edge.element))
        });
        let blocks: Vec<String> = blocks.collect();
        if blocks.is_empty() {
            return format!(
                "No resistor, winding, fuse, contact or MOSFET connects {from} and {to}. ICs, relays, load switches and potentiometers are not followed."
            );
        }
        format!(
            "No resistance connects {from} and {to}: the way between them passes {}, which no resistance describes.",
            blocks.join(", ")
        )
    }
}

/// The edges from the start to a step
fn way_to(steps: &[Step], mut at: usize) -> Vec<usize> {
    let mut way = Vec::new();
    while let Some((edge, before)) = steps[at].came {
        way.push(edge);
        at = before;
    }
    way.reverse();
    way
}

/// Whether the way to a step passes a net, or ends there
fn is_passed(steps: &[Step], mut at: usize, net: NetId) -> bool {
    loop {
        if steps[at].net == net {
            return true;
        }
        match steps[at].came {
            Some((_, before)) => at = before,
            None => return false,
        }
    }
}

/// What a part without a resistance is, for a note
fn kind(element: Element) -> &'static str {
    match element {
        Element::Capacitor(_) => "a capacitor",
        Element::Diode => "a diode",
        Element::BodyDiode => "a body diode",
        Element::Zener => "a Zener diode",
        Element::Clamp => "a voltage clamp",
        Element::Transistor { .. } => "a bipolar transistor",
        Element::Buffered => "a buffer",
        Element::Isolated => "an isolator",
        Element::Coupled => "a transformer",
        Element::Resistor(_)
        | Element::Inductor
        | Element::Ferrite
        | Element::Short
        | Element::Fuse
        | Element::Switch
        | Element::PassGate => "a part with a resistance",
    }
}

/// The designators of parts, each once
fn names(cx: &Circuit, parts: impl IntoIterator<Item = PartId>) -> String {
    let mut names: Vec<&str> = Vec::new();
    for part in parts {
        let name = cx.part_name(part);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names.join(", ")
}

/// The resistance of a network, with what is known of its parts
struct Measured {
    ohms: Reading,
    /// When it is not known: the value with the unknown parts as wires
    at_least: Option<Known>,
    /// The share of each edge in the resistance, without the unknown parts
    shares: BTreeMap<usize, f64>,
    /// The unknown part that matters most, when one does
    unknown: Option<usize>,
}

/// The network with its lowest way and what follows from that: everything an entry shows
struct Found<'a> {
    network: &'a Network<'a>,
    /// The edges of the lowest way, and the nets on it with both ends
    way: Vec<usize>,
    nets: Vec<NetId>,
    /// The switches taken as on
    on: Vec<usize>,
    measured: Option<Measured>,
    /// The edges that the entry lists: the way, then those beside it by their share
    listed: Vec<usize>,
}

impl<'a> Found<'a> {
    fn of(network: &'a Network<'a>, way: Vec<usize>) -> Found<'a> {
        let mut nets = vec![network.from];
        for i in &way {
            let last = nets[nets.len() - 1];
            nets.push(network.edges[*i].far(last));
        }
        let on = network.switched_on(&way);
        let conducts = |i: &usize| {
            let channel = network.channels[*i].as_ref();
            channel.is_some_and(|c| !c.is_switched || on.contains(i))
        };
        let used: Vec<usize> = (0..network.edges.len()).filter(conducts).collect();
        let measured = network.measured(&used, &way);
        let mut listed = way.clone();
        if let Some(measured) = &measured {
            let mut beside: Vec<(usize, f64)> =
                measured.shares.iter().map(|(i, s)| (*i, *s)).collect();
            beside.retain(|(i, share)| *share >= SHARE_MIN && !way.contains(i));
            beside.sort_by(|a, b| b.1.total_cmp(&a.1));
            listed.extend(beside.into_iter().map(|(i, _)| i));
            listed.extend(measured.unknown.filter(|i| !way.contains(i)));
        }
        Found {
            network,
            way,
            nets,
            on,
            measured,
            listed,
        }
    }

    fn part(&self, edge: usize) -> PartId {
        self.network.edges[edge].part
    }

    /// The nets of an edge, along the way when it is on it
    fn ends(&self, edge: usize) -> (NetId, NetId) {
        match self.way.iter().position(|i| *i == edge) {
            Some(at) => (self.nets[at], self.nets[at + 1]),
            None => (self.network.edges[edge].a, self.network.edges[edge].b),
        }
    }

    /// The nets of everything listed
    fn all_nets(&self) -> Vec<NetId> {
        let mut nets = self.nets.clone();
        for (a, b) in self.listed.iter().map(|i| self.ends(*i)) {
            for net in [a, b] {
                if !nets.contains(&net) {
                    nets.push(net);
                }
            }
        }
        nets
    }

    /// The resistance, when it is known
    fn ohms(&self) -> Option<Spread> {
        let known = self.measured.as_ref()?.ohms.as_ref().ok()?;
        Some(known.spread)
    }

    fn entry(&self) -> Entry {
        let Network { cx, from, to, .. } = *self.network;
        let title = format!("{} to {}", cx.net_name(from), cx.net_name(to));
        let mut entry = Entry::new(title)
            .about([from, to])
            .about(self.listed.iter().map(|i| self.part(*i)))
            .about(self.all_nets());
        entry.figures = self.figures();
        entry.tables.push(self.parts());
        entry.notes = self.notes();
        entry
    }

    fn figures(&self) -> Vec<Figure> {
        let network = self.network;
        let not_connected = || Err(Missing::new("The network gives no finite resistance."));
        let whole = self.measured.as_ref();
        let mut figures = vec![Figure::new(
            "Resistance",
            "The resistance between the two nets with every way that conducts, as an ohmmeter shows it with the ICs out of the board.",
            &whole.map_or_else(not_connected, |m| m.ohms.clone()),
        )];
        if let Some(least) = whole.and_then(|m| m.at_least.clone()) {
            figures.push(Figure::new(
                "At least",
                "The resistance with the parts of unknown resistance as wires: the real one is not lower.",
                &Ok(least),
            ));
        }
        let ohms = |i: &usize| network.channels[*i].as_ref().map(|c| &c.ohms);
        let on_way: Vec<&Reading> = self.way.iter().filter_map(ohms).collect();
        figures.push(Figure::new(
            "Lowest way",
            "The sum of the resistances along the one way with the least resistance, without the ways beside it.",
            &compute(Unit::Ohm, &on_way, |r| r.iter().sum()),
        ));
        if !self.on.is_empty() {
            figures.push(self.switched_off());
        }
        figures
    }

    fn switched_off(&self) -> Figure {
        let network = self.network;
        let is_fixed = |i: &usize| {
            let channel = network.channels[*i].as_ref();
            channel.is_some_and(|c| !c.is_switched)
        };
        let used: Vec<usize> = (0..network.edges.len()).filter(is_fixed).collect();
        let name = "With every switch off";
        let help = "The resistance that stays when no switch, jumper or transistor conducts, without leakage and body diodes.";
        match network.measured(&used, &[]) {
            Some(measured) => Figure::new(name, help, &measured.ohms),
            None => Figure::of(name, help, Value::text("no connection"), Vec::new()),
        }
    }

    fn parts(&self) -> Table {
        let mut table = Table::new(
            "Parts",
            &[
                (
                    "Part",
                    "Those on the lowest way in their order, then those beside it",
                ),
                ("Resistance", "The resistance of the part while it conducts"),
                ("From", "The net on its one side"),
                ("To", "The net on its other side"),
                (
                    "Share",
                    "How much of the resistance the part makes: a part that is 1 % larger raises the result by this share of 1 %",
                ),
            ],
        );
        for i in &self.listed {
            let (a, b) = self.ends(*i);
            let ohms = self.network.channels[*i].as_ref().map(|c| c.ohms.clone());
            table.row(vec![
                Cell::item(self.part(*i)),
                ohms.map_or_else(|| Cell::text("none"), Cell::from),
                Cell::item(a),
                Cell::item(b),
                self.share(*i).into(),
            ]);
        }
        table
    }

    fn share(&self, edge: usize) -> Value {
        let share = self.measured.as_ref().and_then(|m| m.shares.get(&edge));
        match (self.ohms(), share) {
            (Some(_), Some(share)) if !self.network.is_unknown(edge) => {
                Value::number(Spread::exact(share * 100.0), Unit::Percent)
            }
            (Some(_), _) => Value::unknown("The resistance of the part is not known."),
            (None, _) => Value::unknown("The resistance between the nets is not known."),
        }
    }

    fn notes(&self) -> Vec<String> {
        let mut notes = Vec::new();
        notes.extend(self.note_on_switches());
        notes.extend(self.notes_on_values());
        notes.extend(self.note_on_unknown());
        notes.extend(self.note_on_unlisted());
        notes.extend(self.note_on_semiconductors());
        notes.extend(self.notes_on_nets());
        notes
    }

    fn note_on_switches(&self) -> Option<String> {
        if self.on.is_empty() {
            return None;
        }
        let on = names(self.network.cx, self.on.iter().map(|i| self.part(*i)));
        Some(format!(
            "Taken as on: {on}, which the lowest way needs or which turn on together with those. Every other switch and transistor counts as off."
        ))
    }

    /// Under which conditions the values of MOSFETs and thermistors hold
    fn notes_on_values(&self) -> Vec<String> {
        let cx = self.network.cx;
        let parts: BTreeSet<PartId> = self.listed.iter().map(|i| self.part(*i)).collect();
        let note = |part: PartId| {
            let name = cx.part_name(part);
            match cx.classes.get(part) {
                PartClass::Thermistor { .. } => Some(format!(
                    "{name} is a thermistor: its value is the one at 25 °C."
                )),
                _ if is_mosfet(cx, part) => {
                    let on = on_resistance(cx, part)?;
                    let which = if on.has_max { "highest" } else { "typical" };
                    let gate = on.gate.map_or_else(String::new, |volts| {
                        format!(" with {} from gate to source", Unit::Volt.show(volts))
                    });
                    Some(format!(
                        "The on-resistance of {name} is the {which} one of its datasheet at 25 °C{gate}. A hot channel has more."
                    ))
                }
                PartClass::Inductor | PartClass::FerriteBead => Some(format!(
                    "The resistance stated for {name} counts as the highest one: a real winding may have less."
                )),
                _ => None,
            }
        };
        parts.into_iter().filter_map(note).collect()
    }

    /// The part of unknown resistance that the ends of a known result allow for
    fn note_on_unknown(&self) -> Option<String> {
        self.ohms()?;
        let unknown = self.measured.as_ref()?.unknown?;
        let name = self.network.cx.part_name(self.part(unknown));
        Some(format!(
            "The resistance of {name} is not known. It hardly matters: the ends hold for any value of it."
        ))
    }

    fn note_on_unlisted(&self) -> Option<String> {
        let shares = &self.measured.as_ref()?.shares;
        let small = shares
            .iter()
            .filter(|(i, share)| **share > SHARE_NONE && !self.listed.contains(i));
        let small: BTreeSet<PartId> = small.map(|(i, _)| self.part(*i)).collect();
        let count = small.len();
        let parts = if count == 1 { "part" } else { "parts" };
        (count > 0).then(|| {
            format!(
                "Counted but not listed: {count} {parts} with a share below {} each.",
                Unit::Percent.show(SHARE_MIN * 100.0)
            )
        })
    }

    /// Diodes, clamps and bipolar transistors across the way, or a stretch of it
    fn note_on_semiconductors(&self) -> Option<String> {
        let network = self.network;
        let is_across = |edge: &&Edge| {
            let conducts = matches!(
                edge.element,
                Element::Diode
                    | Element::Zener
                    | Element::Clamp
                    | Element::BodyDiode
                    | Element::Transistor { .. }
            );
            conducts && self.nets.contains(&edge.a) && self.nets.contains(&edge.b)
        };
        let across = network.edges.iter().zip(&network.channels);
        let across = across.filter(|(_, channel)| channel.is_none());
        let across = across.map(|(edge, _)| edge).filter(is_across);
        let is_on = |part: PartId| self.on.iter().any(|i| self.part(*i) == part);
        let parts: BTreeSet<PartId> = across.map(|e| e.part).filter(|p| !is_on(*p)).collect();
        (!parts.is_empty()).then(|| {
            format!(
                "Not counted across the way: {}. Such a part conducts only above its forward or breakdown voltage, or when it is driven.",
                names(network.cx, parts)
            )
        })
    }

    /// What the nets add that is no part of the network: ICs, mated connectors, copper
    fn notes_on_nets(&self) -> Vec<String> {
        let cx = self.network.cx;
        let mut notes = Vec::new();
        let inner = self
            .nets
            .iter()
            .skip(1)
            .take(self.nets.len().saturating_sub(2));
        let grounds: Vec<&str> = inner
            .filter(|net| cx.power.is_ground(**net))
            .map(|net| cx.net_name(*net))
            .collect();
        if !grounds.is_empty() {
            notes.push(format!(
                "The lowest way passes the ground {}.",
                grounds.join(", ")
            ));
        }
        let nets = self.all_nets();
        let joined = nets.iter().map(|net| cx.net_name(*net));
        let joined: Vec<&str> = joined.filter(|name| name.contains(JOIN)).collect();
        if !joined.is_empty() {
            notes.push(format!(
                "Mated connectors join the boards at {}. The resistance of their contacts is not counted.",
                joined.join("; ")
            ));
        }
        notes.extend(self.note_on_ics(&nets));
        if self
            .ohms()
            .is_some_and(|ohms| ohms.nominal < COPPER_MATTERS)
        {
            notes.push(
                "At a resistance this low the copper of the board counts too, and is not in the figures."
                    .to_owned(),
            );
        }
        notes
    }

    fn note_on_ics(&self, nets: &[NetId]) -> Option<String> {
        let cx = self.network.cx;
        let listed: BTreeSet<PartId> = self.listed.iter().map(|i| self.part(*i)).collect();
        let pins = nets.iter().flat_map(|net| net_pins(cx.board(), *net));
        let parts: BTreeSet<PartId> = pins.map(|pin| cx.board().pin(pin).part).collect();
        let is_ic = |part: &PartId| {
            cx.view.fitted(*part) && cx.classes.get(*part).is_ic() && !listed.contains(part)
        };
        let ics: Vec<PartId> = parts.into_iter().filter(is_ic).collect();
        if ics.is_empty() {
            return None;
        }
        let named = names(cx, ics.iter().copied().take(NAMES_MAX));
        let more = match ics.len().saturating_sub(NAMES_MAX) {
            0 => String::new(),
            more => format!(" and {more} more"),
        };
        Some(format!(
            "Not counted: what the ICs on these nets take or conduct ({named}{more})."
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} is not {b}");
    }

    fn network(branches: &[(usize, usize, f64)]) -> Vec<Branch> {
        let branch = |(a, b, ohms): &(usize, usize, f64)| Branch {
            ends: (*a, *b),
            ohms: *ohms,
        };
        branches.iter().map(branch).collect()
    }

    #[test]
    fn in_series_and_in_parallel() {
        // 1 kΩ, then 2 kΩ parallel to 2 kΩ: 2 kΩ, half of it in the first
        let of = network(&[(0, 1, 1e3), (1, 2, 2e3), (2, 1, 2e3)]);
        let solved = solve(&of, 0, 2).expect("they connect");
        close(solved.ohms, 2e3);
        close(solved.shares[0], 0.5);
        close(solved.shares[1], 0.25);
        close(solved.shares[2], 0.25);
    }

    #[test]
    fn a_bridge_that_series_and_parallel_do_not_solve() {
        // Node equations at 1 V over 1 Ω and 2 Ω at the top, 3 Ω across, 4 Ω and 5 Ω at the bottom:
        // 19 u - 4 v = 12 and 31 v - 10 u = 15 give u = 432 / 549 and v = 405 / 549.
        // The current is (1 - u) / 1 + (1 - v) / 2 = 117 / 549 + 72 / 549 = 189 / 549
        let of = network(&[
            (0, 1, 1.0),
            (0, 2, 2.0),
            (1, 2, 3.0),
            (1, 3, 4.0),
            (2, 3, 5.0),
        ]);
        let solved = solve(&of, 0, 3).expect("they connect");
        close(solved.ohms, 549.0 / 189.0);
        close(solved.shares.iter().sum(), 1.0);
    }

    #[test]
    fn a_balanced_bridge_has_no_current_across() {
        let of = network(&[
            (0, 1, 1e3),
            (0, 2, 1e3),
            (1, 2, 7.0),
            (1, 3, 1e3),
            (2, 3, 1e3),
        ]);
        let solved = solve(&of, 0, 3).expect("they connect");
        close(solved.ohms, 1e3);
        close(solved.shares[2], 0.0);
    }

    #[test]
    fn wires_gaps_and_dead_ends() {
        // A wire from 1 to 2, a dead end at 2, an island of 7 and 8
        let of = network(&[
            (0, 1, 100.0),
            (1, 2, 0.0),
            (2, 3, 50.0),
            (2, 4, 1.0),
            (7, 8, 1.0),
        ]);
        let solved = solve(&of, 0, 3).expect("they connect");
        close(solved.ohms, 150.0);
        close(solved.shares[1], 0.0);
        close(solved.shares[3], 0.0);
        assert_eq!(solve(&of, 0, 7), None);
        assert_eq!(solve(&network(&[(0, 1, f64::INFINITY)]), 0, 1), None);
        assert_eq!(
            solve(&network(&[(0, 1, 0.0)]), 0, 1).map(|s| s.ohms),
            Some(0.0)
        );
    }
}
