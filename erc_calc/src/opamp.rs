//! Op-amps (RPT-10): the mode of each stage, its gain and bandwidth, what offset voltage and input current do to its
//! output, and the range that its input and output reach.
//!
//! A stage is an op-amp with the resistors and capacitors around its inputs. `Network` has the formulas, on plain
//! numbers: it solves the node voltages of the network, so that a T of resistors in the feedback, a difference
//! amplifier and a Sallen-Key filter need no formula of their own. `Builder` finds the network on the board.
//!
//! What is no such stage gets no entry but a note with the reason: a comparator, an op-amp without feedback or with
//! more positive than negative feedback, a loop through a transistor or a diode, an unused channel.
//!
//! The formulas are those of an op-amp with a high but finite gain: Horowitz and Hill, The Art of Electronics, 3rd
//! edition, sections 4.2 (the circuits) and 4.4 (offset, input current, bandwidth).

use crate::circuit::Circuit;
use crate::entry::{Axis, Cell, Curve, Entry, Figure, Table, Value};
use crate::input::{InputKind, InputSpec, Inputs};
use crate::reading::{Known, Missing, Reading, Spread, compute};
use crate::registry::{Answer, Calculation};
use crate::unit::Unit;
use erc_analysis::analog::{AmpUnit, amp_supplies, amp_units};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive as PinDrive;
use erc_model::{NetId, NetKind, PartClass, PartId, PinId, Provenance};
use std::cell::Cell as StdCell;
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{SQRT_2, TAU};

/// A network with more resistors and capacitors than this is no single stage
const LINKS_MAX: usize = 30;
/// A resistor up to this value straight at the output separates a load from it, ohms: what is behind it is driven by
/// the op-amp and drives nothing
const ISOLATION_MAX: f64 = 1e3;
/// An output that comes this close to both supplies counts as rail-to-rail, volts
const RAIL_TO_RAIL_ROOM: f64 = 0.1;
/// The frequencies that are searched for corners, hertz, and the steps per decade
const SEARCH: (f64, f64) = (1e-2, 1e9);
const SEARCH_STEPS: usize = 20;
/// The factor around a peak or a corner at nominal values within which it is searched at the ends of the tolerances
const REACH: f64 = 2.0;
/// Steps that close in on a corner or a peak between two searched frequencies, for a result good to better than one
/// part in a million
const CLOSING_STEPS: usize = 24;
/// A gain or a feedback share below this is none
const NEGLIGIBLE: f64 = 1e-9;
/// A gain that rises by less than this from one searched frequency to the next is flat
const FLAT: f64 = 1e-7;
/// Points of a line that bends
const CURVE_POINTS: usize = 161;

/// Op-amp stages with everything that follows from their resistors and capacitors
pub static CALC: Calculation = Calculation {
    name: "opamp",
    title: "Op-amps",
    summary: "The mode, gain, offset and output range of each op-amp stage.",
    features: &["RPT-10"],
    inputs: INPUTS,
    run,
};

const INPUTS: &[InputSpec] = &[
    InputSpec {
        key: "part",
        title: "Op-amp",
        help: "The op-amp to look at. Without it, all of them count.",
        kind: InputKind::Part,
    },
    InputSpec {
        key: "offset",
        title: "Offset voltage",
        help: "The largest input offset voltage of the op-amp by its datasheet. Without it, the output offset is unknown.",
        kind: InputKind::Number {
            unit: Unit::Volt,
            default: None,
            min: 0.0,
            max: 1.0,
        },
    },
    InputSpec {
        key: "bias",
        title: "Input current",
        help: "The largest current into or out of an input pin of the op-amp. Without it, the leakage current in the part data counts.",
        kind: InputKind::Number {
            unit: Unit::Ampere,
            default: None,
            min: 0.0,
            max: 1.0,
        },
    },
    InputSpec {
        key: "gbw",
        title: "Gain-bandwidth product",
        help: "The gain-bandwidth product of the op-amp by its datasheet. Without it, the bandwidth is unknown.",
        kind: InputKind::Number {
            unit: Unit::Hertz,
            default: None,
            min: 1.0,
            max: 1e12,
        },
    },
    InputSpec {
        key: "capacitance",
        title: "Source capacitance",
        help: "The capacitance at the inverting input of a transimpedance amplifier: that of the photodiode or sensor at its voltage, and of the op-amp's input. Without it, the bandwidth of such a stage is unknown.",
        kind: InputKind::Number {
            unit: Unit::Farad,
            default: None,
            min: 0.0,
            max: 1.0,
        },
    },
];

/// A complex number: the size and phase of a voltage or an admittance at one frequency
#[derive(Clone, Copy, Debug, PartialEq)]
struct Phasor {
    re: f64,
    im: f64,
}

impl Phasor {
    const ZERO: Phasor = Phasor::real(0.0);

    const fn real(re: f64) -> Phasor {
        Phasor { re, im: 0.0 }
    }

    fn plus(self, other: Phasor) -> Phasor {
        Phasor {
            re: self.re + other.re,
            im: self.im + other.im,
        }
    }

    fn minus(self, other: Phasor) -> Phasor {
        self.plus(other.times(Phasor::real(-1.0)))
    }

    fn times(self, other: Phasor) -> Phasor {
        Phasor {
            re: self.re * other.re - self.im * other.im,
            im: self.re * other.im + self.im * other.re,
        }
    }

    fn over(self, other: Phasor) -> Phasor {
        let square = other.re * other.re + other.im * other.im;
        let inverse = Phasor {
            re: other.re / square,
            im: -other.im / square,
        };
        self.times(inverse)
    }

    fn size(self) -> f64 {
        self.re.hypot(self.im)
    }
}

/// A node of the network
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    /// Its voltage follows from the network
    Inner(usize),
    /// Something else sets its voltage: a rail, a signal, the op-amp's output
    Source(usize),
}

/// The output of the op-amp is always the first source
const OUT: Node = Node::Source(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Resistor,
    Capacitor,
}

/// A resistor or capacitor between two nodes
#[derive(Clone, Copy, Debug, PartialEq)]
struct Link {
    kind: Kind,
    /// The place of its value among those that the formulas take: ohms or farads, the resistors first
    value: usize,
    ends: [Node; 2],
}

impl Link {
    /// Siemens at a frequency; a capacitor passes nothing at 0 Hz
    fn admittance(&self, values: &[f64], hertz: f64) -> Phasor {
        match self.kind {
            Kind::Resistor => Phasor::real(1.0 / values[self.value]),
            Kind::Capacitor if hertz == 0.0 => Phasor::ZERO,
            Kind::Capacitor => Phasor {
                re: 0.0,
                im: TAU * hertz * values[self.value],
            },
        }
    }
}

/// What drives a stage
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drive {
    /// The voltage of a source
    Source(usize),
    /// A current into the inverting input
    Current,
    /// The voltage at the non-inverting input, whatever is in front of it
    Plus,
}

/// How much each node counts in a voltage between the inputs. For an inner node it is the voltage per ampere into
/// that node.
struct Weights {
    inner: Vec<Phasor>,
    sources: Vec<Phasor>,
}

impl Weights {
    fn out(&self) -> Phasor {
        self.sources[0]
    }

    /// Volts per ampere into a node; none for a source, which takes any current
    fn ohms(&self, node: Node) -> f64 {
        match node {
            Node::Inner(at) => self.inner[at].re,
            Node::Source(_) => 0.0,
        }
    }
}

/// The resistors and capacitors around an op-amp
#[derive(Clone, Debug, PartialEq)]
struct Network {
    links: Vec<Link>,
    /// The number of inner nodes and of sources
    inner: usize,
    sources: usize,
    plus: Node,
    minus: Node,
}

impl Network {
    /// The weights of the voltage `signs[0]` × V+ + `signs[1]` × V−. The admittances are the same both ways, so one
    /// solution of the network with the signs as currents gives the weight of every node.
    fn weights(&self, values: &[f64], hertz: f64, signs: [f64; 2]) -> Weights {
        let mut matrix = vec![vec![Phasor::ZERO; self.inner]; self.inner];
        let mut right = vec![Phasor::ZERO; self.inner];
        let mut sources = vec![Phasor::ZERO; self.sources];
        for (node, sign) in [self.plus, self.minus].into_iter().zip(signs) {
            let slot = match node {
                Node::Inner(at) => &mut right[at],
                Node::Source(at) => &mut sources[at],
            };
            *slot = slot.plus(Phasor::real(sign));
        }
        for link in &self.links {
            let passes = link.admittance(values, hertz);
            for [near, far] in [link.ends, [link.ends[1], link.ends[0]]] {
                let Node::Inner(row) = near else { continue };
                matrix[row][row] = matrix[row][row].plus(passes);
                if let Node::Inner(column) = far {
                    matrix[row][column] = matrix[row][column].minus(passes);
                }
            }
        }
        let inner = solve(matrix, right);
        for link in &self.links {
            let passes = link.admittance(values, hertz);
            for [near, far] in [link.ends, [link.ends[1], link.ends[0]]] {
                if let (Node::Inner(near), Node::Source(far)) = (near, far) {
                    sources[far] = sources[far].plus(inner[near].times(passes));
                }
            }
        }
        Weights { inner, sources }
    }

    /// The weights of V− − V+
    fn difference(&self, values: &[f64], hertz: f64) -> Weights {
        self.weights(values, hertz, [-1.0, 1.0])
    }

    /// The gain from `drive` to the output. The output is A × (V+ − V−), and A falls with the frequency as
    /// GBW / f; without `gbw` it has no end.
    fn gain(&self, values: &[f64], hertz: f64, drive: Drive, gbw: Option<f64>) -> Phasor {
        let weights = self.difference(values, hertz);
        let from = match (drive, self.minus) {
            (Drive::Source(at), _) => weights.sources[at],
            (Drive::Current, Node::Inner(at)) => weights.inner[at],
            (Drive::Current, Node::Source(_)) => Phasor::ZERO,
            (Drive::Plus, _) => Phasor::real(-1.0),
        };
        let open = Phasor {
            re: 0.0,
            im: gbw.map_or(0.0, |gbw| hertz / gbw),
        };
        Phasor::ZERO.minus(from.over(weights.out().plus(open)))
    }

    /// The gain at 0 Hz, which has no phase
    fn dc_gain(&self, ohms: &[f64], drive: Drive) -> f64 {
        self.gain(ohms, 0.0, drive, None).re
    }

    /// The factor from a small voltage in series with an input to the output: 1 + Rf / Rg
    fn noise_gain(&self, ohms: &[f64]) -> f64 {
        1.0 / self.difference(ohms, 0.0).out().re
    }

    /// How far currents of the two input pins move the output when their signs are the worst: for a non-inverting
    /// stage I− × Rf and I+ × Rs × (1 + Rf / Rg)
    fn shift(&self, ohms: &[f64], [plus, minus]: [f64; 2]) -> f64 {
        let weights = self.difference(ohms, 0.0);
        let moved = weights.ohms(self.plus).abs() * plus + weights.ohms(self.minus).abs() * minus;
        moved / weights.out().re
    }

    /// Adds a capacitor from the − input to a fixed voltage, with its value at the place `value`
    fn load_minus(&mut self, value: usize) {
        self.links.push(Link {
            kind: Kind::Capacitor,
            value,
            ends: [self.minus, Node::Source(self.sources)],
        });
        self.sources += 1;
    }

    /// Whether the negative feedback outweighs the positive one at every frequency
    fn is_stable(&self, values: &[f64]) -> bool {
        let shares: Vec<f64> = search()
            .map(|hertz| self.difference(values, hertz).out().re)
            .collect();
        shares.iter().all(|share| *share > -NEGLIGIBLE)
            && shares.iter().any(|share| *share > NEGLIGIBLE)
    }

    /// The nodes that `from` reaches through links that `passes` takes, not past a source
    fn reach(&self, from: Node, passes: impl Fn(&Link) -> bool) -> BTreeSet<Node> {
        let mut found = BTreeSet::from([from]);
        let mut open = vec![from];
        while let Some(at) = open.pop() {
            if matches!(at, Node::Source(_)) {
                continue;
            }
            for link in self.links.iter().filter(|l| passes(l)) {
                let far = match link.ends {
                    [near, far] | [far, near] if near == at => far,
                    _ => continue,
                };
                if found.insert(far) {
                    open.push(far);
                }
            }
        }
        found
    }

    /// The same through resistors only: what counts at 0 Hz
    fn reach_dc(&self, from: Node) -> BTreeSet<Node> {
        self.reach(from, |link| link.kind == Kind::Resistor)
    }
}

/// Solves `matrix` × x = `right` by elimination. A part of the network that nothing holds at a voltage gets 0 when
/// nothing depends on it, else no number.
fn solve(mut matrix: Vec<Vec<Phasor>>, mut right: Vec<Phasor>) -> Vec<Phasor> {
    const LOST: f64 = 1e-14;
    let count = right.len();
    let sizes: Vec<f64> = (0..count).map(|at| matrix[at][at].size()).collect();
    let is_free = |pivot: Phasor, at: usize| pivot.size() <= LOST * sizes[at];
    for at in 0..count {
        let pivot = matrix[at][at];
        if is_free(pivot, at) {
            continue;
        }
        let (above, below) = matrix.split_at_mut(at + 1);
        let row = &above[at];
        let from = right[at];
        for (other, value) in below.iter_mut().zip(&mut right[at + 1..]) {
            let share = other[at].over(pivot);
            for (cell, own) in other.iter_mut().zip(row).skip(at) {
                *cell = cell.minus(own.times(share));
            }
            *value = value.minus(from.times(share));
        }
    }
    let mut found = vec![Phasor::ZERO; count];
    for at in (0..count).rev() {
        let pivot = matrix[at][at];
        let others = (at + 1..count).fold(Phasor::ZERO, |sum, other| {
            sum.plus(matrix[at][other].times(found[other]))
        });
        let rest = right[at].minus(others);
        found[at] = match is_free(pivot, at) {
            true if rest.size() <= NEGLIGIBLE => Phasor::ZERO,
            true => Phasor::real(f64::NAN),
            false => rest.over(pivot),
        };
    }
    found
}

/// The searched frequencies within [`REACH`] of one
fn search_near(near: f64) -> impl DoubleEndedIterator<Item = f64> {
    let (from, to) = SEARCH;
    let steps = (REACH.log10() * SEARCH_STEPS as f64).ceil() as i32;
    let around = move |i: i32| near * 10f64.powf(f64::from(i) / SEARCH_STEPS as f64);
    (-steps..=steps)
        .map(around)
        .filter(move |hertz| (from..=to).contains(hertz))
}

/// The frequencies that are searched, from the lowest up
fn search() -> impl Iterator<Item = f64> {
    let (from, to) = SEARCH;
    let last = ((to / from).log10() * SEARCH_STEPS as f64).round() as usize;
    (0..=last).map(move |i| from * 10f64.powf(i as f64 / SEARCH_STEPS as f64))
}

/// The largest gain over the frequency and where the gain is 3 dB below it
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shape {
    peak_at: f64,
    peak: f64,
    lower: Option<f64>,
    upper: Option<f64>,
}

impl Shape {
    fn of(size: impl Fn(f64) -> f64) -> Option<Shape> {
        let all: Vec<f64> = search().collect();
        let (peak_at, peak) = peak(all.iter().copied(), &size)?;
        let below = all.iter().rev().filter(|f| **f < peak_at);
        let above = all.iter().filter(|f| **f > peak_at);
        Some(Shape {
            peak_at,
            peak,
            lower: corner((peak_at, peak), below.copied(), &size),
            upper: corner((peak_at, peak), above.copied(), &size),
        })
    }

    /// The shape at other values, which move it a little: a part that is not found close to where it was is missing
    fn moved(&self, size: impl Fn(f64) -> f64) -> Option<Shape> {
        let top = peak(search_near(self.peak_at), &size)?;
        let below = |near: f64| corner(top, search_near(near).rev().filter(|f| *f < top.0), &size);
        let above = |near: f64| corner(top, search_near(near).filter(|f| *f > top.0), &size);
        Some(Shape {
            peak_at: top.0,
            peak: top.1,
            lower: self.lower.and_then(below),
            upper: self.upper.and_then(above),
        })
    }
}

/// Where the gain is the largest and how large it is, among rising frequencies and between them; none where a gain is
/// no number
fn peak(hertz: impl Iterator<Item = f64>, size: impl Fn(f64) -> f64) -> Option<(f64, f64)> {
    let points: Vec<(f64, f64)> = hertz.map(|hertz| (hertz, size(hertz))).collect();
    if points.iter().any(|(_, gain)| !gain.is_finite()) {
        return None;
    }
    // The first of equals: a flat gain is the largest from the lowest frequency on
    let mut top = 0;
    for (at, (_, gain)) in points.iter().enumerate() {
        if *gain > points[top].1 * (1.0 + FLAT) {
            top = at;
        }
    }
    let best = *points.get(top)?;
    let is_lower = |(_, gain): &(f64, f64)| gain * (1.0 + FLAT) < best.1;
    let before = top.checked_sub(1).map(|at| points[at]).filter(is_lower);
    let after = points.get(top + 1).copied().filter(is_lower);
    // The peak of a narrow band is between two of the frequencies
    let (Some(before), Some(after)) = (before, after) else {
        return Some(best);
    };
    let closer = summit((before.0, after.0), &size);
    let gain = size(closer);
    Some(if gain > best.1 { (closer, gain) } else { best })
}

/// Where the gain falls 3 dB below its peak, along frequencies that lead away from the peak
fn corner(
    (peak_at, peak): (f64, f64),
    outwards: impl Iterator<Item = f64>,
    size: impl Fn(f64) -> f64,
) -> Option<f64> {
    let level = peak / SQRT_2;
    let mut inside = peak_at;
    for hertz in outwards {
        if size(hertz) < level {
            return Some(crossing((inside, hertz), level, &size));
        }
        inside = hertz;
    }
    None
}

/// Where `size` is the largest in a range with one peak
fn summit((mut from, mut to): (f64, f64), size: impl Fn(f64) -> f64) -> f64 {
    for _ in 0..CLOSING_STEPS {
        let third = (to / from).cbrt();
        if size(from * third) < size(to / third) {
            from *= third;
        } else {
            to /= third;
        }
    }
    (from * to).sqrt()
}

/// The frequency in a range where `size` passes `level`; no number when it does not
fn crossing((mut from, mut to): (f64, f64), level: f64, size: impl Fn(f64) -> f64) -> f64 {
    let is_above = |hertz: f64| size(hertz) > level;
    let starts_above = is_above(from);
    if starts_above == is_above(to) {
        return f64::NAN;
    }
    for _ in 0..CLOSING_STEPS {
        let middle = (from * to).sqrt();
        match is_above(middle) == starts_above {
            true => from = middle,
            false => to = middle,
        }
    }
    (from * to).sqrt()
}

/// The mode of a stage
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Follower,
    NonInverting,
    Inverting,
    Summing,
    Difference,
    /// One signal on both inputs: an all-pass filter, a switchable sign
    BothInputs,
    Integrator,
    Differentiator,
    Transimpedance,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Follower => "follower",
            Mode::NonInverting => "non-inverting amplifier",
            Mode::Inverting => "inverting amplifier",
            Mode::Summing => "summing amplifier",
            Mode::Difference => "difference amplifier",
            Mode::BothInputs => "amplifier with one signal on both inputs",
            Mode::Integrator => "integrator",
            Mode::Differentiator => "differentiator",
            Mode::Transimpedance => "transimpedance amplifier",
        }
    }
}

fn run(cx: &Circuit, inputs: &Inputs) -> Answer {
    let only = inputs.part("part");
    let mut entries = Vec::new();
    let mut skipped = Vec::new();
    for part in cx.view.fitted_components() {
        if cx.classes.get(part) != PartClass::Opamp || only.is_some_and(|only| only != part) {
            continue;
        }
        for unit in amp_units(cx.board(), part) {
            match Stage::of(*cx, &unit, inputs) {
                Ok(stage) => entries.push(stage.entry()),
                Err(why) => {
                    skipped.push(format!("{} has no entry: {why}", unit.label(cx.board())));
                }
            }
        }
    }
    let mut answer = Answer::of(
        entries,
        "No op-amp with a feedback of resistors and capacitors was found.",
    );
    answer.notes.extend(skipped);
    answer
}

/// The nets that a net is one node with: through 0 Ω links, closed jumpers and beads, not past a rail or a ground
fn joined(cx: &Circuit, net: NetId) -> Vec<NetId> {
    let mut nets = vec![net];
    let mut at = 0;
    while at < nets.len() {
        let here = nets[at];
        at += 1;
        if cx.power.is_power_net(here) {
            continue;
        }
        for edge in cx.conduction.edges_at(here).filter(|e| is_joint(e)) {
            let far = edge.far(here);
            if !nets.contains(&far) {
                nets.push(far);
            }
        }
    }
    nets
}

fn is_joint(edge: &Edge) -> bool {
    match edge.element {
        Element::Resistor(ohms) => ohms == Some(0.0),
        Element::Short | Element::Ferrite => true,
        _ => false,
    }
}

/// A resistor with a resistance or a capacitor; a thermistor has no fixed one
fn link_kind(cx: &Circuit, edge: &Edge) -> Option<Kind> {
    match edge.element {
        Element::Resistor(_) if is_joint(edge) || cx.classes.get(edge.part).is_thermistor() => None,
        Element::Resistor(_) => Some(Kind::Resistor),
        Element::Capacitor(_) => Some(Kind::Capacitor),
        _ => None,
    }
}

/// Whether a diode at `net` only clamps it: to a ground that it conducts from, or to a rail that it conducts to
fn is_clamp(cx: &Circuit, part: PartId, net: NetId) -> bool {
    let clamps = |edge: &Edge| {
        let far = edge.far(net);
        let is_positive = !cx.power.is_ground(far) && cx.power.volts(far).is_none_or(|v| v > 0.0);
        let conducts_out = edge.a == net;
        edge.element == Element::Diode && cx.power.is_power_net(far) && conducts_out == is_positive
    };
    let mut edges = cx.conduction.edges_at(net).filter(|e| e.part == part);
    cx.classes.get(part).is_diode() && edges.next().is_some_and(clamps) && edges.all(clamps)
}

/// Finds the network around one op-amp, from its inputs outwards. A net that something else drives ends it.
struct Builder<'a> {
    cx: Circuit<'a>,
    /// The input pins, + first
    inputs: [PinId; 2],
    nodes: BTreeMap<NetId, Node>,
    inner: Vec<Vec<NetId>>,
    sources: Vec<Vec<NetId>>,
    links: Vec<(Kind, PartId, [Node; 2])>,
    clamps: BTreeSet<PartId>,
    /// The inner nodes with a load behind an isolation resistor at the output
    loads: BTreeSet<Node>,
}

impl<'a> Builder<'a> {
    /// The pins on `nets` of what is neither a part of a network nor without influence on it
    fn outsiders(&mut self, nets: &[NetId]) -> Vec<PinId> {
        let cx = self.cx;
        let mut found = Vec::new();
        for net in nets {
            for pin in net_pins(cx.board(), *net) {
                let part = cx.board().pin(pin).part;
                if self.inputs.contains(&pin) || !cx.view.fitted(part) {
                    continue;
                }
                if is_clamp(&cx, part, *net) {
                    self.clamps.insert(part);
                } else if !is_passive(&cx, part, *net) && !only_reads(&cx, pin) {
                    found.push(pin);
                }
            }
        }
        found
    }

    /// Whether something else sets the voltage of these joined nets. A net that ends at a single link is an input
    /// drawn without its source.
    fn is_source(&mut self, nets: &[NetId]) -> bool {
        let cx = self.cx;
        let own = |net: &NetId| {
            let pins = self.inputs.iter();
            pins.filter(|p| cx.board().pin(**p).net == Some(*net))
                .count()
        };
        let links = |net: &NetId| {
            let edges = cx.conduction.edges_at(*net);
            edges.filter(|e| link_kind(&cx, e).is_some()).count()
        };
        let ends: usize = nets.iter().map(|net| own(net) + links(net)).sum();
        nets.iter().any(|net| cx.power.is_power_net(*net))
            || ends <= 1
            || !self.outsiders(nets).is_empty()
    }

    /// Whether a small resistor joins these nets, none of them a rail, with the output
    fn is_isolated(&self, nets: &[NetId]) -> bool {
        let cx = self.cx;
        let is_isolation = |net: NetId, edge: &Edge| {
            let is_small = match edge.element {
                Element::Resistor(Some(ohms)) => ohms <= ISOLATION_MAX,
                _ => false,
            };
            is_small && self.nodes.get(&edge.far(net)) == Some(&OUT)
        };
        !nets.iter().any(|net| cx.power.is_power_net(*net))
            && nets
                .iter()
                .any(|net| cx.conduction.edges_at(*net).any(|e| is_isolation(*net, e)))
    }

    fn node(&mut self, net: NetId) -> Node {
        if let Some(node) = self.nodes.get(&net) {
            return *node;
        }
        let nets = joined(&self.cx, net);
        let known = nets.iter().find_map(|n| self.nodes.get(n).copied());
        let node = match known {
            Some(node) => node,
            None if self.is_source(&nets) => match self.is_isolated(&nets) {
                true => {
                    let load = self.add(nets.clone(), false);
                    self.loads.insert(load);
                    load
                }
                false => self.add(nets.clone(), true),
            },
            None => self.add(nets.clone(), false),
        };
        self.nodes.extend(nets.into_iter().map(|n| (n, node)));
        node
    }

    fn add(&mut self, nets: Vec<NetId>, is_source: bool) -> Node {
        let list = match is_source {
            true => &mut self.sources,
            false => &mut self.inner,
        };
        let at = list.len();
        list.push(nets.clone());
        let node = match is_source {
            true => Node::Source(at),
            false => Node::Inner(at),
        };
        self.nodes.extend(nets.into_iter().map(|n| (n, node)));
        node
    }

    /// Follows every link from the inner nodes until only sources are left
    fn grow(&mut self) -> Result<(), String> {
        let cx = self.cx;
        let mut seen: BTreeSet<(PinId, PinId)> = BTreeSet::new();
        let mut at = 0;
        while at < self.inner.len() {
            for net in self.inner[at].clone() {
                for edge in cx.conduction.edges_at(net) {
                    let Some(kind) = link_kind(&cx, edge) else {
                        continue;
                    };
                    if !seen.insert(edge.pins) {
                        continue;
                    }
                    let ends = [Node::Inner(at), self.node(edge.far(net))];
                    if ends[0] != ends[1] {
                        self.links.push((kind, edge.part, ends));
                    }
                }
            }
            if self.links.len() > LINKS_MAX {
                return Err(format!(
                    "more than {LINKS_MAX} resistors and capacitors are around its inputs."
                ));
            }
            at += 1;
        }
        Ok(())
    }
}

/// Whether a part on a net is in the network by its channels, or passes no current
fn is_passive(cx: &Circuit, part: PartId, net: NetId) -> bool {
    let class = cx.classes.get(part);
    let is_link = |e: &Edge| e.part == part && (link_kind(cx, e).is_some() || is_joint(e));
    class == PartClass::TestPoint
        || class.is_mechanical()
        || class.is_dc_tie()
        || cx.conduction.edges_at(net).any(is_link)
}

/// Whether a pin only reads the net: an input, but not the − input of another op-amp, whose feedback holds it at a
/// voltage
fn only_reads(cx: &Circuit, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let units = || amp_units(cx.board(), part).into_iter();
    match cx.classes.get(part) {
        PartClass::Opamp => units().any(|unit| unit.inp == Some(pin)),
        PartClass::Comparator => units().any(|unit| [unit.inp, unit.inn].contains(&Some(pin))),
        _ => cx.pins.drive(pin) == Some(PinDrive::Input),
    }
}

/// Whether nothing but the op-amp itself is on its output: how an unused channel is parked
fn is_unused(cx: &Circuit, out: &[NetId], own: [PinId; 2]) -> bool {
    let mut pins = out.iter().flat_map(|net| net_pins(cx.board(), *net));
    pins.all(|pin| own.contains(&pin) || !cx.view.fitted(cx.board().pin(pin).part))
}

/// Something that drives a stage
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Input {
    drive: Drive,
    /// A rail that sets a level, not a signal
    is_rail: bool,
}

/// The sources behind each input of the op-amp, its own output left out
struct Sides {
    plus: Vec<usize>,
    minus: Vec<usize>,
}

/// What the person or the part data states of the op-amp itself
struct Amplifier {
    offset: Reading,
    /// The current of the + and of the − input
    currents: [Reading; 2],
    /// Missing also when it says nothing without another value that is missing
    gbw: Reading,
}

/// Which of the values a formula takes
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Band {
    /// At 0 Hz only the resistors count
    Dc,
    Ac,
}

/// One op-amp stage of the board with what is known of it
struct Stage<'a> {
    cx: Circuit<'a>,
    part: PartId,
    label: String,
    network: Network,
    mode: Mode,
    inputs: Vec<Input>,
    /// The nets of each inner node, and of each source with the output first
    inner: Vec<Vec<NetId>>,
    sources: Vec<Vec<NetId>>,
    /// The resistors, then the capacitors, with their values in the same order
    parts: Vec<PartId>,
    values: Vec<Reading>,
    resistors: usize,
    clamps: BTreeSet<PartId>,
    /// What drives the current into a transimpedance amplifier
    drivers: BTreeSet<PartId>,
    amplifier: Amplifier,
}

impl<'a> Stage<'a> {
    /// Finds the stage of one op-amp channel, or says why it is none
    fn of(cx: Circuit<'a>, unit: &AmpUnit, inputs: &Inputs) -> Result<Stage<'a>, String> {
        let on_net = |pin: Option<PinId>| {
            let pin = pin?;
            let net = cx.board().pin(pin).net?;
            (cx.board().net(net).kind != NetKind::Unconnected).then_some((pin, net))
        };
        let pins = [unit.inp, unit.inn, unit.out].map(on_net);
        let [Some(plus), Some(minus), Some(out)] = pins else {
            return Err("one of its inputs or its output is not connected.".to_owned());
        };
        let mut builder = Builder {
            cx,
            inputs: [plus.0, minus.0],
            nodes: BTreeMap::new(),
            inner: Vec::new(),
            sources: Vec::new(),
            links: Vec::new(),
            clamps: BTreeSet::new(),
            loads: BTreeSet::new(),
        };
        let mut out_nets = joined(&cx, out.1);
        out_nets.retain(|net| *net == out.1 || !cx.power.is_power_net(*net));
        builder.add(out_nets.clone(), true);

        // What else is on the − input
        let mut others = Vec::new();
        if out_nets.contains(&minus.1) {
            if is_unused(&cx, &out_nets, [minus.0, out.0]) {
                return Err("it is a follower with nothing on its output.".to_owned());
            }
        } else {
            let nets = joined(&cx, minus.1);
            if nets.iter().any(|net| cx.power.is_power_net(*net)) {
                return Err(NO_FEEDBACK.to_owned());
            }
            others = builder.outsiders(&nets);
            builder.add(nets, false);
        }
        let on_minus = builder.clamps.clone();
        let minus_node = builder.node(minus.1);
        let plus_node = builder.node(plus.1);
        builder.grow()?;

        let (mut network, parts, resistors) = builder.network(plus_node, minus_node);
        let around = network.reach(minus_node, |_| true);
        if !around.contains(&OUT) {
            return Err(NO_FEEDBACK.to_owned());
        }
        // A load behind the output does not set the gain: the feedback holds the voltage there
        let is_load = |link: &Link| {
            let is_other = |end: &Node| matches!(end, Node::Source(_)) && *end != OUT;
            link.ends.iter().any(|end| builder.loads.contains(end))
                && link.ends.iter().any(is_other)
        };
        let sides = Sides {
            plus: sources_of(&network.reach(plus_node, |link| !is_load(link))),
            minus: sources_of(&network.reach(minus_node, |link| !is_load(link))),
        };
        let others: BTreeSet<PartId> = others.iter().map(|p| cx.board().pin(*p).part).collect();
        // A diode from a supply is the source of a transimpedance amplifier when no signal drives either input; with
        // one on the + input it is a clamp
        let has_signal = sides.plus.iter().any(|at| !builder.is_power(*at));
        let has_diode = !on_minus.is_empty() && !has_signal;
        let has_current = sides.minus.is_empty() && (!others.is_empty() || has_diode);
        builder.check_loop(unit.part, &out_nets, &others, &sides)?;
        let (mode, drives) = match has_current {
            true => (Mode::Transimpedance, vec![CURRENT]),
            false => builder.mode(&network, &sides),
        };
        let mut values: Vec<Reading> = parts.iter().map(|p| cx.main_value(*p)).collect();
        if let Some(values) = nominal(&values)
            && !network.is_stable(&values)
        {
            return Err(
                "its positive feedback outweighs the negative one: it is a comparator with hysteresis or an oscillator."
                    .to_owned(),
            );
        }
        let has_dc_feedback = network.reach_dc(minus_node).contains(&OUT);
        let name = cx.part_name(unit.part);
        let given = |key: &str, what: &str| {
            let known = inputs.known(key, what);
            known.ok_or_else(|| {
                Missing::new(format!(
                    "No source states the {} of {name}: give it with the input `{key}`.",
                    what.to_lowercase()
                ))
            })
        };
        let capacitance = given("capacitance", "Source capacitance");
        if has_current && capacitance.is_ok() {
            network.load_minus(values.len());
            values.push(capacitance.clone());
        }
        let current = |pin| match inputs.known("bias", "Input current") {
            Some(known) => Ok(known),
            None => leakage(&cx, pin),
        };
        Ok(Stage {
            cx,
            part: unit.part,
            label: unit.label(cx.board()),
            network,
            mode: match has_dc_feedback {
                true => mode,
                false => Mode::Integrator,
            },
            inputs: drives,
            inner: builder.inner,
            sources: builder.sources,
            parts,
            values,
            resistors,
            clamps: match has_current {
                true => builder.clamps.difference(&on_minus).copied().collect(),
                false => builder.clamps,
            },
            drivers: match has_current {
                true => others.union(&on_minus).copied().collect(),
                false => BTreeSet::new(),
            },
            amplifier: Amplifier {
                offset: given("offset", "Offset voltage"),
                currents: [current(plus.0), current(minus.0)],
                gbw: match has_current {
                    // The source's capacitance and the feedback resistor slow the loop down
                    true => capacitance.and_then(|_| given("gbw", "Gain-bandwidth product")),
                    false => given("gbw", "Gain-bandwidth product"),
                },
            },
        })
    }
}

const NO_FEEDBACK: &str = "no resistor or capacitor leads from its output back to its inverting input: it works as a comparator, or its loop runs through another part.";

const CURRENT: Input = Input {
    drive: Drive::Current,
    is_rail: false,
};

/// The places of the sources among nodes, the op-amp's output left out
fn sources_of(nodes: &BTreeSet<Node>) -> Vec<usize> {
    let places = nodes.iter().filter_map(|node| match node {
        Node::Source(at) if *node != OUT => Some(*at),
        _ => None,
    });
    places.collect()
}

/// The nominal values, when all of them are known
fn nominal(values: &[Reading]) -> Option<Vec<f64>> {
    let values = values.iter().map(|v| Some(v.as_ref().ok()?.spread.nominal));
    values.collect()
}

/// The leakage current of an input pin by the part data
fn leakage(cx: &Circuit, pin: PinId) -> Reading {
    let name = cx.pin_name(pin);
    let model = cx.pins.get(pin);
    let fact = model.and_then(|m| m.leakage.as_ref()).ok_or_else(|| {
        Missing::new(format!(
            "No source states the current of {name}: give it with the input `bias`, or as `leakage` in a part file for its MPN."
        ))
    })?;
    let spread = Spread::exact(fact.value);
    let source = fact.source.clone();
    Ok(Known::input(
        format!("{name} leakage"),
        spread,
        Unit::Ampere,
        source,
    ))
}

impl Builder<'_> {
    /// The network in numbers with its parts: the resistors, whose count is the last of the three, then the
    /// capacitors
    fn network(&self, plus: Node, minus: Node) -> (Network, Vec<PartId>, usize) {
        let of_kind = |kind: Kind| {
            let parts = self.links.iter().filter(move |l| l.0 == kind);
            parts.map(|l| l.1).collect::<BTreeSet<PartId>>()
        };
        let resistors = of_kind(Kind::Resistor);
        let count = resistors.len();
        let parts: Vec<PartId> = resistors
            .into_iter()
            .chain(of_kind(Kind::Capacitor))
            .collect();
        let link = |(kind, part, ends): &(Kind, PartId, [Node; 2])| Link {
            kind: *kind,
            value: parts
                .iter()
                .position(|p| p == part)
                .expect("every link's part is listed"),
            ends: *ends,
        };
        let network = Network {
            links: self.links.iter().map(link).collect(),
            inner: self.inner.len(),
            sources: self.sources.len(),
            plus,
            minus,
        };
        (network, parts, count)
    }

    fn is_power(&self, source: usize) -> bool {
        let mut nets = self.sources[source].iter();
        nets.any(|net| self.cx.power.is_power_net(*net))
    }

    fn is_ground(&self, source: usize) -> bool {
        let mut nets = self.sources[source].iter();
        nets.any(|net| self.cx.power.is_ground(*net))
    }

    /// The nets that the output drives itself or through a single channel, such as a gate behind its resistor; not
    /// those of the network
    fn driven(&self, out: &[NetId]) -> BTreeSet<NetId> {
        let cx = self.cx;
        let mut driven: BTreeSet<NetId> = out.iter().copied().collect();
        for net in out {
            let far = cx.conduction.edges_at(*net).map(|e| e.far(*net));
            driven
                .extend(far.filter(|n| !cx.power.is_power_net(*n) && !self.nodes.contains_key(n)));
        }
        driven
    }

    /// Whether the feedback is only that of the network: no transistor, diode or other part closes the loop too
    fn check_loop(
        &self,
        own: PartId,
        out: &[NetId],
        others: &BTreeSet<PartId>,
        sides: &Sides,
    ) -> Result<(), String> {
        let cx = self.cx;
        let names = |parts: &[PartId]| {
            let names: Vec<&str> = parts.iter().map(|p| cx.part_name(*p)).collect();
            names.join(", ")
        };
        let driven = self.driven(out);
        let is_driven = |part: PartId| {
            let pins = cx.board().part(part).pins.iter();
            let mut nets = pins.filter_map(|pin| cx.board().pin(*pin).net);
            part != own && nets.any(|net| driven.contains(&net))
        };
        let is_transistor = |part: &PartId| cx.classes.get(*part).is_transistor();
        let signals = sides.minus.iter().filter(|at| !self.is_power(**at));
        let behind = signals
            .flat_map(|at| &self.sources[*at])
            .flat_map(|net| net_pins(cx.board(), *net))
            .map(|pin| cx.board().pin(pin).part)
            .filter(is_transistor);
        let on_input = others.iter().copied();
        let mut looped: Vec<PartId> = on_input.chain(behind).filter(|p| is_driven(*p)).collect();
        looped.sort();
        looped.dedup();
        if !looped.is_empty() {
            return Err(format!(
                "its feedback also runs through {}.",
                names(&looped)
            ));
        }
        if !sides.minus.is_empty() && !others.is_empty() {
            let others: Vec<PartId> = others.iter().copied().collect();
            return Err(format!(
                "{} on its inverting input changes what the resistors set.",
                names(&others)
            ));
        }
        Ok(())
    }

    /// The mode by the sources on each side, and what drives the stage. Without any signal the rails drive it: a
    /// buffer of a reference, a fixed level.
    fn mode(&self, network: &Network, sides: &Sides) -> (Mode, Vec<Input>) {
        let signals = |side: &[usize]| {
            let signals = side.iter().copied().filter(|at| !self.is_power(*at));
            signals.collect::<Vec<usize>>()
        };
        let rails = |side: &[usize]| {
            let rails = side.iter().copied().filter(|at| !self.is_ground(*at));
            rails.collect::<Vec<usize>>()
        };
        let (mut plus, mut minus) = (signals(&sides.plus), signals(&sides.minus));
        if plus.is_empty() && minus.is_empty() {
            plus = rails(&sides.plus);
            if plus.is_empty() {
                minus = rails(&sides.minus);
            }
        }
        let is_direct = |source: &usize| {
            let ends = [network.minus, Node::Source(*source)];
            let mut links = network.links.iter();
            !network.reach_dc(network.minus).contains(&ends[1])
                && links
                    .any(|l| l.kind == Kind::Capacitor && ends.iter().all(|e| l.ends.contains(e)))
        };
        let mode = match (plus.as_slice(), minus.as_slice()) {
            (_, []) if sides.minus.is_empty() => Mode::Follower,
            (_, []) => Mode::NonInverting,
            ([], [one]) if is_direct(one) => Mode::Differentiator,
            ([], [_]) => Mode::Inverting,
            ([], _) => Mode::Summing,
            (plus, minus) if plus == minus => Mode::BothInputs,
            _ => Mode::Difference,
        };
        let mut drives = Vec::new();
        for at in plus.into_iter().chain(minus) {
            let input = Input {
                drive: Drive::Source(at),
                is_rail: self.is_power(at),
            };
            if !drives.contains(&input) {
                drives.push(input);
            }
        }
        (mode, drives)
    }
}

/// The lowest and highest value of a range
type Range = (f64, f64);

/// The range of an input when no voltage of it works
const NO_INPUT: Range = (f64::INFINITY, f64::NEG_INFINITY);
const NO_INPUT_WORKS: &str = "No input works: with the tolerances, a voltage that the input does not change is outside the range of the op-amp's inputs or output.";

impl Network {
    /// The gain from every source at 0 Hz, the output's own place first with −1
    fn dc_gains(&self, ohms: &[f64]) -> Vec<f64> {
        let weights = self.difference(ohms, 0.0);
        let out = weights.out().re;
        weights.sources.iter().map(|w| -w.re / out).collect()
    }

    /// The output voltage with `levels` on the sources, by their places
    fn output(&self, ohms: &[f64], levels: &[(usize, f64)]) -> f64 {
        let gains = self.dc_gains(ohms);
        levels.iter().map(|(at, volts)| gains[*at] * volts).sum()
    }

    /// From where to where `drive` may go with the output in the range `output` and the inputs in `common`, the
    /// other sources at `levels`
    fn window(
        &self,
        ohms: &[f64],
        drive: Drive,
        levels: &[(usize, f64)],
        [output, common]: [Range; 2],
    ) -> Range {
        let gain = self.dc_gain(ohms, drive);
        let rest = self.output(ohms, levels);
        let plus = self.weights(ohms, 0.0, [1.0, 0.0]);
        let feedback = plus.out().re;
        let own = match drive {
            Drive::Source(at) => plus.sources[at].re,
            Drive::Current => plus.ohms(self.minus),
            Drive::Plus => 1.0,
        };
        let held: f64 = levels.iter().map(|(at, v)| plus.sources[*at].re * v).sum();
        let by_output = drive_range(output, gain, rest);
        let by_common = drive_range(common, own + feedback * gain, held + feedback * rest);
        (by_output.0.max(by_common.0), by_output.1.min(by_common.1))
    }
}

/// The values of x that keep `gain` × x + `rest` in a range. When x has no influence, they are all of them or none,
/// whose range is [`NO_INPUT`].
fn drive_range((low, high): Range, gain: f64, rest: f64) -> Range {
    if gain.abs() < NEGLIGIBLE {
        let is_inside = rest >= low - NEGLIGIBLE && rest <= high + NEGLIGIBLE;
        return match is_inside {
            true => (f64::NEG_INFINITY, f64::INFINITY),
            false => NO_INPUT,
        };
    }
    let (a, b) = ((low - rest) / gain, (high - rest) / gain);
    (a.min(b), a.max(b))
}

/// The distances of the inputs and the output from the supplies, by their keys in the part data
const IN_FOOTROOM: &str = "in_footroom";
const IN_HEADROOM: &str = "in_headroom";
const OUT_FOOTROOM: &str = "out_footroom";
const OUT_HEADROOM: &str = "out_headroom";

const BANDWIDTH_HELP: &str = "The frequency above which the gain is more than 3 dB lower than its largest value, by the op-amp and the capacitors together.";

impl Stage<'_> {
    /// The net that stands for a node: the rail or ground among joined ones
    fn net_of(&self, nets: &[NetId]) -> NetId {
        let power = nets.iter().find(|net| self.cx.power.is_power_net(**net));
        *power.unwrap_or(&nets[0])
    }

    fn source_net(&self, source: usize) -> NetId {
        self.net_of(&self.sources[source])
    }

    /// What drives the stage, in words
    fn input_name(&self, input: Input) -> &str {
        match input.drive {
            Drive::Source(at) => self.cx.net_name(self.source_net(at)),
            Drive::Current => "the input current",
            Drive::Plus => "the + input",
        }
    }

    /// A value computed from the network's parts and `others`
    fn compute(
        &self,
        unit: Unit,
        band: Band,
        others: &[&Reading],
        formula: impl Fn(&[f64], &[f64]) -> f64,
    ) -> Reading {
        let parts = match band {
            Band::Dc => &self.values[..self.resistors],
            Band::Ac => &self.values[..],
        };
        let all: Vec<&Reading> = parts.iter().chain(others.iter().copied()).collect();
        compute(unit, &all, |values| {
            let (parts, others) = values.split_at(parts.len());
            formula(parts, others)
        })
    }

    /// The same at 0 Hz, where the output needs a resistor in its feedback and the + input one to a voltage
    fn at_dc(
        &self,
        unit: Unit,
        others: &[&Reading],
        formula: impl Fn(&[f64], &[f64]) -> f64,
    ) -> Reading {
        if self.mode == Mode::Integrator {
            return Err(Missing::new(
                "The feedback has no resistor, so nothing holds the output at 0 Hz: only a loop around the stage does.",
            ));
        }
        let is_source = |node: &Node| matches!(node, Node::Source(_));
        if !self
            .network
            .reach_dc(self.network.plus)
            .iter()
            .any(is_source)
        {
            return Err(Missing::new(
                "The + input has no path for a direct current: its voltage drifts with its input current.",
            ));
        }
        self.compute(unit, Band::Dc, others, formula)
    }

    /// The one positive and the one negative supply
    fn supplies(&self) -> Result<(NetId, NetId), Missing> {
        let (positive, negative) = amp_supplies(self.cx.board(), self.part);
        match (negative.as_slice(), positive.as_slice()) {
            ([negative], [positive]) => Ok((*negative, *positive)),
            _ => Err(Missing::new(format!(
                "{} has no single pair of supply pins with names such as V+ and V-.",
                self.cx.part_name(self.part)
            ))),
        }
    }

    /// How far an input or the output stays from a supply by the part data, at its worst
    fn room(&self, key: &str) -> Reading {
        let name = self.cx.part_name(self.part);
        let entry = self.cx.data.get(self.part);
        let stated = entry.and_then(|entry| {
            let figure = entry.data.figures.get(key)?;
            Some((figure.max.or(figure.typ)?, entry))
        });
        let (volts, entry) = stated.ok_or_else(|| {
            Missing::new(format!(
                "No source states `{key}` of {name}: a part file for its MPN would."
            ))
        })?;
        let source = Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        };
        let name = format!("{name} {}", key.replace('_', " "));
        Ok(Known::input(name, Spread::exact(volts), Unit::Volt, source))
    }

    /// The end of a range at the negative supply
    fn above_negative(&self, room: &str) -> Reading {
        let volts = self.cx.volts(self.supplies()?.0);
        compute(Unit::Volt, &[&volts, &self.room(room)], |v| v[0] + v[1])
    }

    /// The end of a range at the positive supply
    fn below_positive(&self, room: &str) -> Reading {
        let volts = self.cx.volts(self.supplies()?.1);
        compute(Unit::Volt, &[&volts, &self.room(room)], |v| v[0] - v[1])
    }

    /// The sources that count at 0 Hz, the output and `but` left out
    fn dc_sources(&self, but: Option<Drive>) -> Vec<usize> {
        let network = &self.network;
        let mut nodes = network.reach_dc(network.minus);
        nodes.extend(network.reach_dc(network.plus));
        let mut sources = sources_of(&nodes);
        sources.retain(|at| Some(Drive::Source(*at)) != but);
        sources
    }

    fn entry(&self) -> Entry {
        let cx = self.cx;
        let out = cx.net_name(self.sources[0][0]);
        let nets = self.sources.iter().chain(&self.inner).flatten();
        let mut entry = Entry::new(format!("{}, {out}", self.label))
            .about([self.part])
            .about(nets.copied())
            .about(self.parts.iter().copied())
            .about(self.clamps.iter().copied())
            .about(self.drivers.iter().copied());
        entry.figures.push(Figure::of(
            "Mode",
            "What the stage does with its input, by the parts around the op-amp.",
            Value::text(self.mode.name()),
            Vec::new(),
        ));
        entry.figures.extend(self.gains());
        entry.figures.extend(self.frequencies());
        entry.figures.extend(self.errors());
        entry.figures.extend(self.ranges());
        entry.figures.extend(self.levels());
        entry.tables.push(self.sources_table());
        entry.notes = self.notes(&entry);
        entry
            .curves
            .extend(self.inputs.iter().filter_map(|i| self.transfer(*i)));
        entry.curves.extend(self.response(&entry.figures));
        entry
    }

    fn gain(&self, input: Input) -> Reading {
        let unit = match input.drive {
            Drive::Current => Unit::Ohm,
            _ => Unit::One,
        };
        self.at_dc(unit, &[], |ohms, _| self.network.dc_gain(ohms, input.drive))
    }

    fn gains(&self) -> Vec<Figure> {
        let mut figures = Vec::new();
        for input in &self.inputs {
            let name = match self.inputs.len() {
                1 => "Gain".to_owned(),
                _ => format!("Gain from {}", self.input_name(*input)),
            };
            let help = match input.drive {
                Drive::Current => {
                    "The change of the output voltage per ampere into the inverting input, at 0 Hz."
                }
                _ => {
                    "The change of the output voltage per volt at the input net, at 0 Hz; negative when the stage inverts."
                }
            };
            figures.push(Figure::new(name, help, &self.gain(*input)));
        }
        if self.mode == Mode::Difference
            && let [one, other] = self.inputs.as_slice()
        {
            let both = self.at_dc(Unit::One, &[], |ohms, _| {
                self.network.dc_gain(ohms, one.drive) + self.network.dc_gain(ohms, other.drive)
            });
            figures.push(Figure::new(
                "Common-mode gain",
                "The gain for a voltage that both inputs have in common, which is 0 when the resistor pairs match.",
                &both,
            ));
        }
        let noise = self.at_dc(Unit::One, &[], |ohms, _| self.network.noise_gain(ohms));
        figures.push(Figure::new(
            "Noise gain",
            "The factor from an error at the op-amp's inputs, such as its offset voltage, to the output.",
            &noise,
        ));
        figures
    }

    /// The drive that the frequency figures are for. A rail in front of the + input is filtered on purpose, so there
    /// the figures are those from the + input on.
    fn main_drive(&self) -> Drive {
        let behind_plus = sources_of(&self.network.reach(self.network.plus, |_| true));
        match self.inputs.first() {
            Some(Input {
                drive: Drive::Source(at),
                is_rail: true,
            }) if behind_plus.contains(at) => Drive::Plus,
            Some(input) => input.drive,
            None => Drive::Plus,
        }
    }

    fn has_capacitors(&self) -> bool {
        self.parts.len() > self.resistors
    }

    fn frequencies(&self) -> Vec<Figure> {
        let drive = self.main_drive();
        let size = |values: &[f64], hertz: f64, gbw: Option<f64>| {
            self.network.gain(values, hertz, drive, gbw).size()
        };
        let mut figures = Vec::new();
        let Some(values) = nominal(&self.values) else {
            // Gives the reason of the value that is missing
            let unknown = self.compute(Unit::Hertz, Band::Ac, &[], |_, _| f64::NAN);
            figures.push(Figure::new("Bandwidth", BANDWIDTH_HELP, &unknown));
            return figures;
        };
        if matches!(self.mode, Mode::Integrator | Mode::Differentiator) && drive != Drive::Current {
            let above = |hertz: &f64| size(&values, *hertz, None) > 1.0;
            let starts_above = above(&SEARCH.0);
            let near = search().find(|hertz| above(hertz) != starts_above);
            let unity = near
                .ok_or_else(|| Missing::new("The gain passes 1 at no frequency up to 1 GHz."))
                .and_then(|near| {
                    self.compute(Unit::Hertz, Band::Ac, &[], |v, _| {
                        let around = (near / REACH, near * REACH);
                        crossing(around, 1.0, |hertz| size(v, hertz, None))
                    })
                });
            figures.push(Figure::new(
                "Unity-gain frequency",
                "The frequency at which the output is as large as the input.",
                &unity,
            ));
        }
        if self.mode == Mode::Integrator {
            return figures;
        }
        if self.has_capacitors() {
            figures.extend(self.corners(&values, drive));
        }
        let gbw = &self.amplifier.gbw;
        let bandwidth = gbw.clone().and_then(|known| {
            let nominal = Some(known.spread.nominal);
            let shape = Shape::of(|hertz| size(&values, hertz, nominal));
            let Some(shape) = shape.filter(|shape| shape.upper.is_some()) else {
                return Err(Missing::new(
                    "The gain falls by 3 dB at no frequency up to 1 GHz.",
                ));
            };
            self.compute(Unit::Hertz, Band::Ac, &[gbw], |v, gbw| {
                let moved = shape.moved(|hertz| size(v, hertz, Some(gbw[0])));
                moved.and_then(|shape| shape.upper).unwrap_or(f64::NAN)
            })
        });
        figures.push(Figure::new("Bandwidth", BANDWIDTH_HELP, &bandwidth));
        figures
    }

    /// What the capacitors do to the gain, with an op-amp that is fast enough
    fn corners(&self, values: &[f64], drive: Drive) -> Vec<Figure> {
        let size =
            |values: &[f64], hertz: f64| self.network.gain(values, hertz, drive, None).size();
        let mut figures = Vec::new();
        let last = search().last().unwrap_or(SEARCH.1);
        // A gain that still rises at the end of the search has no largest value
        let Some(shape) = Shape::of(|hertz| size(values, hertz)).filter(|s| s.peak_at < last)
        else {
            return figures;
        };
        // The peak moves with the values, so it is searched again for each set of them
        let by_shape = |unit: Unit, pick: fn(&Shape) -> Option<f64>| {
            self.compute(unit, Band::Ac, &[], |v, _| {
                let moved = shape.moved(|hertz| size(v, hertz));
                moved.as_ref().and_then(pick).unwrap_or(f64::NAN)
            })
        };
        let at_dc = self.network.dc_gain(&values[..self.resistors], drive).abs();
        // Also when the gain at 0 Hz is no number
        let is_flat = (shape.peak - at_dc).abs() <= 0.01 * shape.peak;
        if !is_flat {
            let unit = match drive {
                Drive::Current => Unit::Ohm,
                _ => Unit::One,
            };
            let largest = by_shape(unit, |shape| Some(shape.peak));
            figures.push(Figure::new(
                "Largest gain",
                "The largest gain at any frequency without its sign: that of the signals which the capacitors let through.",
                &largest,
            ));
        }
        if shape.lower.is_some() {
            figures.push(Figure::new(
                "Lower corner",
                "The frequency below which the capacitors make the gain more than 3 dB lower than its largest value.",
                &by_shape(Unit::Hertz, |shape| shape.lower),
            ));
        }
        if shape.upper.is_some() {
            figures.push(Figure::new(
                "Upper corner",
                "The frequency above which the capacitors make the gain more than 3 dB lower than its largest value, with an op-amp that is fast enough.",
                &by_shape(Unit::Hertz, |shape| shape.upper),
            ));
        }
        figures
    }

    /// What the op-amp's own errors do to the output
    fn errors(&self) -> [Figure; 2] {
        let Amplifier {
            offset, currents, ..
        } = &self.amplifier;
        let by_offset = self.at_dc(Unit::Volt, &[offset], |ohms, v| {
            v[0] * self.network.noise_gain(ohms)
        });
        let [plus, minus] = currents;
        let by_current = self.at_dc(Unit::Volt, &[plus, minus], |ohms, i| {
            self.network.shift(ohms, [i[0], i[1]])
        });
        [
            Figure::new(
                "Output offset",
                "How far the op-amp's offset voltage can move the output, up or down.",
                &by_offset,
            ),
            Figure::new(
                "Shift by input current",
                "How far the leakage or bias current of the op-amp's inputs can move the output through the resistors, up or down.",
                &by_current,
            ),
        ]
    }

    fn ranges(&self) -> Vec<Figure> {
        let ends = [
            (
                "Lowest output",
                "The lowest voltage that the output reaches.",
                self.above_negative(OUT_FOOTROOM),
            ),
            (
                "Highest output",
                "The highest voltage that the output reaches.",
                self.below_positive(OUT_HEADROOM),
            ),
            (
                "Lowest voltage at the inputs",
                "The lowest voltage at the op-amp's input pins at which it still works.",
                self.above_negative(IN_FOOTROOM),
            ),
            (
                "Highest voltage at the inputs",
                "The highest voltage at the op-amp's input pins at which it still works.",
                self.below_positive(IN_HEADROOM),
            ),
        ];
        let mut figures: Vec<Figure> = ends
            .into_iter()
            .map(|(name, help, reading)| Figure::new(name, help, &reading))
            .collect();
        for (name, help, keys, most) in [
            (
                "Rail-to-rail output",
                "Whether the output comes within 0.1 V of both supplies.",
                [OUT_FOOTROOM, OUT_HEADROOM],
                RAIL_TO_RAIL_ROOM,
            ),
            (
                "Rail-to-rail input",
                "Whether the inputs work at the voltage of both supplies.",
                [IN_FOOTROOM, IN_HEADROOM],
                0.0,
            ),
        ] {
            let [foot, head] = keys.map(|key| self.room(key));
            let widest = compute(Unit::Volt, &[&foot, &head], |v| v[0].max(v[1]));
            figures.push(match widest {
                Ok(widest) => {
                    let word = match widest.spread.high <= most {
                        true => "yes",
                        false => "no",
                    };
                    Figure::of(name, help, Value::text(word), widest.inputs)
                }
                Err(missing) => Figure::new(name, help, &Err(missing)),
            });
        }
        figures
    }

    /// Adds the nets of some sources to `nets`, each once, and gives each source with the place of its net
    fn volts_of(&self, sources: &[usize], nets: &mut Vec<NetId>) -> Vec<(usize, usize)> {
        let mut places = Vec::new();
        for source in sources {
            let net = self.source_net(*source);
            let place = nets.iter().position(|n| *n == net).unwrap_or_else(|| {
                nets.push(net);
                nets.len() - 1
            });
            places.push((*source, place));
        }
        places
    }

    /// The output without a signal, and how far a single signal may go
    fn levels(&self) -> Vec<Figure> {
        let mut figures = Vec::new();
        let is_current = self.inputs == [CURRENT];
        if self
            .inputs
            .iter()
            .all(|i| i.is_rail || !self.has_dc_gain(*i))
        {
            let help = match is_current {
                true => "The output voltage without a current into the inverting input.",
                false => "The output voltage without a signal, by the rails and the resistors.",
            };
            figures.push(Figure::new("Output voltage", help, &self.fixed_output()));
        }
        if let [input] = self.inputs.as_slice()
            && !input.is_rail
            && (is_current || self.has_dc_gain(*input))
        {
            for (name, help, is_high) in [
                (
                    "Lowest input",
                    "The lowest input at which the output and the op-amp's inputs stay in their ranges.",
                    false,
                ),
                (
                    "Highest input",
                    "The highest input at which the output and the op-amp's inputs stay in their ranges.",
                    true,
                ),
            ] {
                figures.push(Figure::new(name, help, &self.input_end(*input, is_high)));
            }
        }
        figures
    }

    /// Whether an input counts at 0 Hz
    fn has_dc_gain(&self, input: Input) -> bool {
        let sources = self.dc_sources(None);
        matches!(input.drive, Drive::Source(at) if sources.contains(&at))
    }

    fn fixed_output(&self) -> Reading {
        let mut nets = Vec::new();
        let places = self.volts_of(&self.dc_sources(None), &mut nets);
        let volts: Vec<Reading> = nets.iter().map(|net| self.cx.volts(*net)).collect();
        let volts: Vec<&Reading> = volts.iter().collect();
        self.at_dc(Unit::Volt, &volts, |ohms, volts| {
            let levels: Vec<(usize, f64)> = places.iter().map(|(s, at)| (*s, volts[*at])).collect();
            self.network.output(ohms, &levels)
        })
    }

    fn input_end(&self, input: Input, is_high: bool) -> Reading {
        let (negative, positive) = self.supplies()?;
        let mut nets = vec![negative, positive];
        let places = self.volts_of(&self.dc_sources(Some(input.drive)), &mut nets);
        let mut known: Vec<Reading> = nets.iter().map(|net| self.cx.volts(*net)).collect();
        let rooms = [OUT_FOOTROOM, OUT_HEADROOM, IN_FOOTROOM, IN_HEADROOM];
        known.extend(rooms.map(|key| self.room(key)));
        let known: Vec<&Reading> = known.iter().collect();
        let unit = match input.drive {
            Drive::Current => Unit::Ampere,
            _ => Unit::Volt,
        };
        let is_stuck = StdCell::new(false);
        let end = self.at_dc(unit, &known, |ohms, known| {
            let (volts, rooms) = known.split_at(nets.len());
            let levels: Vec<(usize, f64)> = places.iter().map(|(s, at)| (*s, volts[*at])).collect();
            let output = (volts[0] + rooms[0], volts[1] - rooms[1]);
            let common = (volts[0] + rooms[2], volts[1] - rooms[3]);
            let ends = self
                .network
                .window(ohms, input.drive, &levels, [output, common]);
            if ends.0 == NO_INPUT.0 || ends.1 == NO_INPUT.1 {
                is_stuck.set(true);
            }
            match is_high {
                true => ends.1,
                false => ends.0,
            }
        });
        match is_stuck.get() {
            true => Err(Missing::new(NO_INPUT_WORKS)),
            false => end,
        }
    }

    fn sources_table(&self) -> Table {
        let mut table = Table::new(
            "Sources",
            &[
                (
                    "Net",
                    "A net that sets the voltage at an input of the op-amp",
                ),
                ("Input", "The input of the op-amp that it leads to"),
                (
                    "Gain",
                    "The change of the output per volt on this net, at 0 Hz",
                ),
                ("Voltage", "The voltage of the net, when a source gives it"),
            ],
        );
        let network = &self.network;
        let [plus, minus] =
            [network.plus, network.minus].map(|n| sources_of(&network.reach(n, |_| true)));
        for source in 1..self.sources.len() {
            let sides = match (plus.contains(&source), minus.contains(&source)) {
                (true, true) => "+ and -",
                (true, false) => "+",
                (false, _) => "-",
            };
            let gain = self.gain(Input {
                drive: Drive::Source(source),
                is_rail: false,
            });
            let net = self.source_net(source);
            table.row(vec![
                Cell::item(net),
                Cell::text(sides),
                gain.into(),
                self.cx.volts(net).into(),
            ]);
        }
        table
    }

    fn notes(&self, entry: &Entry) -> Vec<String> {
        let cx = self.cx;
        let mut notes = Vec::new();
        let number = |name: &str| match entry.figure(name).map(|f| &f.value) {
            Some(Value::Number { nominal, .. }) => Some(*nominal),
            _ => None,
        };
        if let Some(volts) = number("Output voltage")
            && (number("Lowest output").is_some_and(|low| volts < low)
                || number("Highest output").is_some_and(|high| volts > high))
        {
            notes.push(
                "The output cannot reach the voltage that the rails and the resistors set."
                    .to_owned(),
            );
        }
        if let (Some(low), Some(high)) = (number("Lowest input"), number("Highest input"))
            && low > high
        {
            notes.push(
                "No input keeps the output and the op-amp's inputs in their ranges at once."
                    .to_owned(),
            );
        }
        let is_stuck = |figure: &Figure| {
            let value = &figure.value;
            matches!(value, Value::Unknown { reason } if reason == NO_INPUT_WORKS)
        };
        if entry.figures.iter().any(is_stuck) {
            notes.push(NO_INPUT_WORKS.to_owned());
        }
        if self.mode != Mode::Integrator {
            for input in self.inputs.iter().filter(|i| i.drive != Drive::Current) {
                if !self.has_dc_gain(*input) {
                    notes.push(format!(
                        "{} comes through a capacitor, so its gain is 0 at 0 Hz.",
                        self.input_name(*input)
                    ));
                }
            }
        }
        for clamp in &self.clamps {
            notes.push(format!(
                "The figures assume that the clamp {} does not conduct.",
                cx.part_name(*clamp)
            ));
        }
        if self.inputs.iter().any(|i| !i.is_rail) && !self.parts.is_empty() {
            notes.push(
                "The figures assume that what drives the inputs has no resistance of its own."
                    .to_owned(),
            );
        }
        if self.inputs.len() > 1 && !self.inputs.iter().any(|i| i.is_rail) {
            notes.push("A transfer curve holds the other inputs at 0 V.".to_owned());
        }
        notes
    }

    /// The output over one input at 0 Hz, cut at the voltages that the output reaches
    fn transfer(&self, input: Input) -> Option<Curve> {
        let ohms = nominal(&self.values[..self.resistors])?;
        let gain = self.gain(input).ok()?.spread.nominal;
        if gain.abs() < NEGLIGIBLE {
            return None;
        }
        let mut levels = Vec::new();
        for source in self.dc_sources(Some(input.drive)) {
            let is_input = |i: &Input| i.drive == Drive::Source(source) && !i.is_rail;
            let volts = match self.inputs.iter().any(is_input) {
                true => 0.0,
                false => self.cx.volts(self.source_net(source)).ok()?.spread.nominal,
            };
            levels.push((source, volts));
        }
        let rest = self.network.output(&ohms, &levels);
        let low = self.above_negative(OUT_FOOTROOM).ok()?.spread.nominal;
        let high = self.below_positive(OUT_HEADROOM).ok()?.spread.nominal;
        let (from, to) = drive_range((low, high), gain, rest);
        let past = (to - from) / 4.0;
        let unit = match input.drive {
            Drive::Current => Unit::Ampere,
            _ => Unit::Volt,
        };
        let name = self.input_name(input);
        let x = Axis::linear(name, unit);
        let y = Axis::linear("Output voltage", Unit::Volt);
        let over = (from - past, to + past, CURVE_POINTS);
        let curve = Curve::new(format!("Output over {name}"), x, y);
        Some(curve.line("Nominal", over, |x| (gain * x + rest).max(low).min(high)))
    }

    /// The gain over the frequency around the corners, when anything is known to bend it
    fn response(&self, figures: &[Figure]) -> Option<Curve> {
        let values = nominal(&self.values)?;
        let gbw = self.amplifier.gbw.as_ref().ok().map(|k| k.spread.nominal);
        let names = [
            "Lower corner",
            "Upper corner",
            "Bandwidth",
            "Unity-gain frequency",
        ];
        let corners = figures.iter().filter_map(|figure| match figure.value {
            Value::Number { nominal, .. } if names.contains(&figure.name.as_str()) => {
                Some((figure.name.as_str(), nominal))
            }
            _ => None,
        });
        let corners: Vec<(&str, f64)> = corners.collect();
        let from = corners.iter().map(|c| c.1).reduce(f64::min)? / 100.0;
        let to = corners.iter().map(|c| c.1).reduce(f64::max)? * 100.0;
        let main = self.main_drive();
        let show = |hertz: f64, drive: Drive| {
            let size = self.network.gain(&values, hertz, drive, gbw).size();
            match drive {
                Drive::Current => size,
                _ => 20.0 * size.log10(),
            }
        };
        let y = match main {
            Drive::Current => Axis::logarithmic("Gain", Unit::Ohm),
            _ => Axis::linear("Gain", Unit::Decibel),
        };
        let x = Axis::logarithmic("Frequency", Unit::Hertz);
        let mut curve = Curve::new("Gain over frequency", x, y);
        let others = self.inputs.iter().skip(1).map(|input| input.drive);
        for drive in std::iter::once(main).chain(others) {
            let input = Input {
                drive,
                is_rail: false,
            };
            let name = format!("From {}", self.input_name(input));
            curve = curve.line(name, (from, to, CURVE_POINTS), |hertz| show(hertz, drive));
        }
        for (name, hertz) in corners {
            curve = curve.mark(name, hertz, show(hertz, main));
        }
        Some(curve)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-6 * b.abs().max(1e-9), "{a} is not {b}");
    }

    fn resistor(value: usize, ends: [Node; 2]) -> Link {
        Link {
            kind: Kind::Resistor,
            value,
            ends,
        }
    }

    fn capacitor(value: usize, ends: [Node; 2]) -> Link {
        Link {
            kind: Kind::Capacitor,
            ..resistor(value, ends)
        }
    }

    const MINUS: Node = Node::Inner(0);
    const SIGNAL: Node = Node::Source(1);
    const GROUND: Node = Node::Source(2);

    /// Rf from the output and Rg to the ground, the signal on +
    fn non_inverting() -> Network {
        Network {
            links: vec![resistor(0, [MINUS, OUT]), resistor(1, [MINUS, GROUND])],
            inner: 1,
            sources: 3,
            plus: SIGNAL,
            minus: MINUS,
        }
    }

    #[test]
    fn a_non_inverting_stage() {
        // 1 + 90 kΩ / 10 kΩ
        let ohms = [90e3, 10e3];
        let stage = non_inverting();
        close(stage.dc_gain(&ohms, Drive::Source(1)), 10.0);
        close(stage.noise_gain(&ohms), 10.0);
        // The current of − flows through Rf: 1 nA × 90 kΩ. The signal takes that of +.
        close(stage.shift(&ohms, [1e-9, 1e-9]), 90e-6);
        // 1 MHz / 10, where the gain is 10 / √2
        let gain = stage.gain(&ohms, 100e3, Drive::Source(1), Some(1e6));
        close(gain.size(), 10.0 / SQRT_2);
    }

    #[test]
    fn an_inverting_stage_with_a_t_in_its_feedback() {
        // Rin 10 kΩ; from − 10 kΩ to a node with 1 kΩ to the ground and 10 kΩ from the output:
        // −(R1 + R2 + R1 R2 / R3) / Rin = −(20 kΩ + 100 kΩ) / 10 kΩ
        let node = Node::Inner(1);
        let stage = Network {
            links: vec![
                resistor(0, [MINUS, SIGNAL]),
                resistor(1, [MINUS, node]),
                resistor(2, [node, OUT]),
                resistor(3, [node, GROUND]),
            ],
            inner: 2,
            sources: 3,
            plus: GROUND,
            minus: MINUS,
        };
        close(
            stage.dc_gain(&[10e3, 10e3, 10e3, 1e3], Drive::Source(1)),
            -12.0,
        );
    }

    #[test]
    fn an_integrator_has_no_end_at_0_hz() {
        let stage = Network {
            links: vec![resistor(0, [MINUS, SIGNAL]), capacitor(1, [MINUS, OUT])],
            inner: 1,
            sources: 3,
            plus: GROUND,
            minus: MINUS,
        };
        let values = [10e3, 10e-9];
        assert!(!stage.dc_gain(&values, Drive::Source(1)).is_finite());
        // 1 / (2π R C)
        let unity = 1.0 / (TAU * 1e-4);
        close(
            stage.gain(&values, unity, Drive::Source(1), None).size(),
            1.0,
        );
        let found = crossing((1e3, 2e3), 1.0, |hertz| {
            stage.gain(&values, hertz, Drive::Source(1), None).size()
        });
        close(found, unity);
    }

    #[test]
    fn a_sallen_key_filter_falls_by_the_square() {
        // R = 10 kΩ twice, C = 10 nF twice around a follower: the gain is 1 / (1 + jf/f0)² with f0 = 1 / (2π R C)
        let (node, plus) = (Node::Inner(0), Node::Inner(1));
        let stage = Network {
            links: vec![
                resistor(0, [SIGNAL, node]),
                resistor(1, [node, plus]),
                capacitor(2, [node, OUT]),
                capacitor(3, [plus, GROUND]),
            ],
            inner: 2,
            sources: 3,
            plus,
            minus: OUT,
        };
        let values = [10e3, 10e3, 10e-9, 10e-9];
        close(stage.dc_gain(&values, Drive::Source(1)), 1.0);
        let corner = 1.0 / (TAU * 1e-4);
        close(
            stage.gain(&values, corner, Drive::Source(1), None).size(),
            0.5,
        );
        assert!(stage.is_stable(&values));
    }

    #[test]
    fn more_positive_feedback_is_no_amplifier() {
        // The output reaches + by half and − through a resistor with a capacitor to the ground: an oscillator
        let plus = Node::Inner(1);
        let stage = Network {
            links: vec![
                resistor(0, [MINUS, OUT]),
                resistor(1, [plus, OUT]),
                resistor(2, [plus, GROUND]),
                capacitor(3, [MINUS, GROUND]),
            ],
            inner: 2,
            sources: 3,
            plus,
            minus: MINUS,
        };
        assert!(!stage.is_stable(&[10e3, 10e3, 10e3, 10e-9]));
    }

    #[test]
    fn a_node_without_a_voltage_is_no_number() {
        let plus = Node::Inner(1);
        let stage = Network {
            links: vec![
                resistor(0, [MINUS, OUT]),
                resistor(1, [MINUS, GROUND]),
                capacitor(2, [plus, SIGNAL]),
            ],
            inner: 2,
            sources: 3,
            plus,
            minus: MINUS,
        };
        let weights = stage.weights(&[1e3, 1e3, 1e-6], 0.0, [1.0, 0.0]);
        assert!(weights.inner[1].re.is_nan());
        close(
            stage
                .gain(&[1e3, 1e3, 1e-6], 1e6, Drive::Source(1), None)
                .size(),
            2.0,
        );
    }

    #[test]
    fn the_input_range_is_the_narrower_of_two() {
        // Gain 10: the output from 0 to 5 V allows 0 to 0.5 V, the inputs from 0.1 V on
        let ohms = [90e3, 10e3];
        let ranges = [(0.0, 5.0), (0.1, 4.0)];
        let levels = [(2, 0.0)];
        let (low, high) = non_inverting().window(&ohms, Drive::Source(1), &levels, ranges);
        close(low, 0.1);
        close(high, 0.5);
    }
}
