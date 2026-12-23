//! Filters (RPT-9) and voltage dividers with a capacitor (RPT-7): the corner frequencies with tolerances, the gain
//! in the pass band, the resonance of an inductor with a capacitor, and gain and phase over frequency.
//!
//! [`Network`] has the formulas, on plain numbers. [`Search`] finds the circuits: from a net that something reads
//! through resistors, capacitors and inductors to the one net that drives them.
//!
//! No filter, though it has the parts of one:
//!
//! - a resistor to a rail with a capacitor to ground: a reset delay, a strap, a pull-up on a bus. No signal passes it.
//!   With a second resistor to ground it is a divider and counts, except at a reset pin.
//! - a net with two drivers, or with a transistor, a switch or a crystal on it
//! - the feedback of an amplifier, a converter's inductor and its current sensing, a compensation, a snubber, a timing
//!   or soft-start capacitor: the pins and the roles of the parts tell
//! - the matching network of an antenna, which works between two ends of 50 Ω

use crate::circuit::Circuit;
use crate::entry::{Axis, Cell, Curve, Entry, Figure, Line, Table, Value};
use crate::input::{InputKind, InputSpec, Inputs};
use crate::reading::{Known, Missing, Reading, compute};
use crate::registry::{Answer, Calculation};
use crate::unit::Unit;
use erc_analysis::analog::{AmpPin, amp_pin, sense_pin};
use erc_analysis::conduction::{Edge, Element as Channel};
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS, SourceKind};
use erc_analysis::graph::net_pins;
use erc_analysis::passive_role::PassiveRole;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::passive::PassiveParam;
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{SQRT_2, TAU};
use std::ops::{Add, Div, Mul, Sub};

/// Filters and dividers with a capacitor
pub static CALC: Calculation = Calculation {
    name: "filter",
    title: "Filters",
    summary: "The corner frequencies of RC and LC filters and of dividers with a capacitor, with gain and phase over frequency.",
    features: &["RPT-9", "RPT-7"],
    inputs: INPUTS,
    run,
};

const INPUTS: &[InputSpec] = &[
    InputSpec {
        key: "source",
        title: "Source resistance",
        help: "The output resistance of what drives the filters. Without it, the source counts as 0 Ω.",
        kind: InputKind::Number {
            unit: Unit::Ohm,
            default: None,
            min: 0.0,
            max: 1e12,
        },
    },
    InputSpec {
        key: "load",
        title: "Load resistance",
        help: "The resistance that the filters drive. Without it, nothing loads them.",
        kind: InputKind::Number {
            unit: Unit::Ohm,
            default: None,
            min: 1e-6,
            max: 1e15,
        },
    },
    InputSpec {
        key: "at",
        title: "Frequency",
        help: "A frequency to work out the gain at, such as that of a PWM output. Without it, only the curve shows the gain.",
        kind: InputKind::Number {
            unit: Unit::Hertz,
            default: None,
            min: 1e-6,
            max: 1e12,
        },
    },
];

/// The frequencies taken as "far below" and "far above" every corner of a board, Hz
const LOWEST: f64 = 1e-4;
const HIGHEST: f64 = 1e13;
/// The points between them at which the gain is looked at before a corner or a peak is closed in on: 12 a decade
const SCAN: usize = 200;
/// The steps that close in on it
const STEPS: usize = 60;
/// A smaller difference between the gains far below and far above is none
const FLAT: f64 = 0.01;
/// The curves reach this factor below the lowest and above the highest corner
const CURVE_PAST: f64 = 1e3;
const CURVE_POINTS: usize = 151;
/// Up to this many parts, the curve also shows the ends of the tolerances: the work doubles with each
const CURVE_ENDS_MAX: usize = 6;
/// Up to this many values with a tolerance, the gain at a frequency is also searched between their ends
const GAIN_RANGE_MAX: usize = 6;
/// The most nets between the source and the pins that a filter is followed through
const INNER_MAX: usize = 8;
/// The frequency that a bead's impedance is stated at, Hz
const IMPEDANCE_AT: f64 = 100e6;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Complex {
    re: f64,
    im: f64,
}

impl Complex {
    const ZERO: Complex = Complex::real(0.0);

    const fn real(re: f64) -> Complex {
        Complex { re, im: 0.0 }
    }

    fn size(self) -> f64 {
        self.re.hypot(self.im)
    }
}

impl Add for Complex {
    type Output = Complex;
    fn add(self, other: Complex) -> Complex {
        Complex {
            re: self.re + other.re,
            im: self.im + other.im,
        }
    }
}

impl Sub for Complex {
    type Output = Complex;
    fn sub(self, other: Complex) -> Complex {
        Complex {
            re: self.re - other.re,
            im: self.im - other.im,
        }
    }
}

impl Mul for Complex {
    type Output = Complex;
    fn mul(self, other: Complex) -> Complex {
        Complex {
            re: self.re * other.re - self.im * other.im,
            im: self.re * other.im + self.im * other.re,
        }
    }
}

impl Div for Complex {
    type Output = Complex;
    fn div(self, other: Complex) -> Complex {
        let square = other.re * other.re + other.im * other.im;
        Complex {
            re: (self.re * other.re + self.im * other.im) / square,
            im: (self.im * other.re - self.re * other.im) / square,
        }
    }
}

/// What a branch of a [`Network`] is made of
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Element {
    /// Its value is in ohms
    Resistor,
    /// In farads
    Capacitor,
    /// In henries
    Inductor,
}

/// An end of a branch
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    /// What drives the network
    Source,
    /// The negative side of a differential source
    Return,
    /// A ground, or a rail, which holds its voltage as well as one
    Ground,
    /// A node of the network by its number
    Inner(usize),
}

/// One part, or several of a kind in parallel
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Branch {
    pub element: Element,
    pub a: Node,
    pub b: Node,
}

/// How the gain of a network goes with the frequency
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Response {
    LowPass,
    HighPass,
    BandPass,
    /// Passes all but a band: a notch
    BandStop,
    /// Passes low and high frequencies, one of them weaker: a divider with a capacitor beside its top resistor
    Shelf,
}

impl Response {
    fn name(self) -> &'static str {
        match self {
            Response::LowPass => "low-pass",
            Response::HighPass => "high-pass",
            Response::BandPass => "band-pass",
            Response::BandStop => "band-stop",
            Response::Shelf => "step between two gains",
        }
    }
}

/// A network of resistors, capacitors and inductors between a source and an output. The formulas take the values of
/// the branches in their order.
///
/// It is solved by nodal analysis: the currents into each node add up to zero, with the impedances R, 1/(jωC) and jωL
/// (Horowitz and Hill, The Art of Electronics, 3rd edition, section 1.7). For one resistor and one capacitor this
/// gives the known `f = 1 / (2π R C)`, for a divider the same with both resistors in parallel.
#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    /// How many inner nodes it has
    pub inner: usize,
    pub branches: Vec<Branch>,
    /// The output is the voltage from `reference` to `output`
    pub output: Node,
    pub reference: Node,
    /// The voltage of [`Node::Source`] and of [`Node::Return`]; the difference that drives the network is 1 V
    pub drive: (f64, f64),
}

impl Network {
    fn fixed(&self, node: Node) -> f64 {
        match node {
            Node::Source => self.drive.0,
            Node::Return => self.drive.1,
            Node::Ground | Node::Inner(_) => 0.0,
        }
    }

    /// The output over the source at a frequency
    fn transfer(&self, values: &[f64], hertz: f64) -> Complex {
        let omega = TAU * hertz;
        let size = self.inner;
        // Each row: the admittances to every node, then the current that the fixed nodes send in
        let mut rows = vec![vec![Complex::ZERO; size + 1]; size];
        for (branch, value) in self.branches.iter().zip(values) {
            let admittance = match branch.element {
                Element::Resistor => Complex::real(1.0 / value),
                Element::Capacitor => Complex {
                    re: 0.0,
                    im: omega * value,
                },
                Element::Inductor => Complex {
                    re: 0.0,
                    im: -1.0 / (omega * value),
                },
            };
            for (this, other) in [(branch.a, branch.b), (branch.b, branch.a)] {
                let Node::Inner(at) = this else { continue };
                rows[at][at] = rows[at][at] + admittance;
                match other {
                    Node::Inner(to) => rows[at][to] = rows[at][to] - admittance,
                    fixed => {
                        let volts = Complex::real(self.fixed(fixed));
                        rows[at][size] = rows[at][size] + admittance * volts;
                    }
                }
            }
        }
        let volts = solve(rows);
        let at = |node: Node| match node {
            Node::Inner(at) => volts[at],
            fixed => Complex::real(self.fixed(fixed)),
        };
        at(self.output) - at(self.reference)
    }

    /// The output over the source at a frequency, as a factor
    pub fn gain(&self, values: &[f64], hertz: f64) -> f64 {
        self.transfer(values, hertz).size()
    }

    /// How far the output is ahead of the source at each of some rising frequencies, degrees, without jumps by a
    /// full turn
    pub fn phases(&self, values: &[f64], hertz: &[f64]) -> Vec<f64> {
        // Where the gain goes with the nth power of the frequency, the output is about n quarter turns ahead
        let slope = hertz.first().map_or(0.0, |f| {
            (self.gain(values, f * 1.1) / self.gain(values, f / 1.1)).ln() / 1.21f64.ln()
        });
        let mut last = if slope.is_finite() { 90.0 * slope } else { 0.0 };
        let phase = hertz.iter().map(|f| {
            let out = self.transfer(values, *f);
            let mut phase = out.im.atan2(out.re).to_degrees();
            // Half a turn at once, at the resonance of parts without losses, is a lag
            while phase - last > 179.999 {
                phase -= 360.0;
            }
            while phase - last < -180.001 {
                phase += 360.0;
            }
            last = phase;
            phase
        });
        phase.collect()
    }

    /// What kind of filter it is; `None` when the frequency changes nothing
    pub fn response(&self, values: &[f64]) -> Option<Response> {
        let gain = |hertz: f64| self.gain(values, hertz);
        let (low, high) = (gain(LOWEST), gain(HIGHEST));
        // At an end that is blocked, the gain still falls by the decade
        let is_blocked_low = low < gain(LOWEST * 10.0) / 2.0;
        let is_blocked_high = high < gain(HIGHEST / 10.0) / 2.0;
        match (is_blocked_low, is_blocked_high) {
            (false, true) => Some(Response::LowPass),
            (true, false) => Some(Response::HighPass),
            (true, true) => Some(Response::BandPass),
            (false, false) if gain(at_step(self.notch(values))) < low.min(high) / SQRT_2 => {
                Some(Response::BandStop)
            }
            (false, false) if (low - high).abs() > FLAT * low.max(high) => Some(Response::Shelf),
            (false, false) => None,
        }
    }

    /// The gain that the corners are held against
    pub fn pass_band(&self, values: &[f64], response: Response) -> f64 {
        match response {
            Response::LowPass => self.gain(values, LOWEST),
            Response::HighPass => self.gain(values, HIGHEST),
            Response::BandPass => self.top(values),
            // The weaker side, so that the gain passes the level of the corners on both
            Response::BandStop => self.gain(values, LOWEST).min(self.gain(values, HIGHEST)),
            Response::Shelf => self.gain(values, LOWEST).max(self.gain(values, HIGHEST)),
        }
    }

    /// The highest gain at any frequency
    pub fn top(&self, values: &[f64]) -> f64 {
        self.gain(values, at_step(self.peak(values)))
    }

    /// The step of the scan with the highest gain, or the place between two
    fn peak(&self, values: &[f64]) -> f64 {
        highest(|step| self.gain(values, at_step(step)))
    }

    /// The same with the lowest gain
    fn notch(&self, values: &[f64]) -> f64 {
        highest(|step| -self.gain(values, at_step(step)))
    }

    /// The frequency of the lowest gain, Hz
    pub fn notch_at(&self, values: &[f64]) -> f64 {
        at_step(self.notch(values))
    }

    /// The highest frequency at which the gain is 3 dB below the pass band, Hz; no number when there is none
    pub fn upper_corner(&self, values: &[f64], response: Response) -> f64 {
        let level = self.pass_band(values, response) / SQRT_2;
        let passes = |step: f64| self.gain(values, at_step(step)) >= level;
        if response == Response::BandStop {
            let notch = self.notch(values);
            let first = (0..=SCAN)
                .map(|i| i as f64)
                .find(|i| *i > notch && passes(*i));
            return match first {
                Some(first) if !passes(notch) => close_in(first, (first - 1.0).max(notch), passes),
                _ => f64::NAN,
            };
        }
        let last = (0..=SCAN).rev().map(|i| i as f64).find(|i| passes(*i));
        // A narrow band lies between two steps of the scan
        let inside = match response {
            Response::BandPass => Some(last.unwrap_or(0.0).max(self.peak(values))),
            _ => last,
        };
        match inside {
            Some(inside) if inside < SCAN as f64 => close_in(inside, inside.floor() + 1.0, passes),
            _ => f64::NAN,
        }
    }

    /// The lowest frequency at which the gain is 3 dB below the pass band, Hz; no number when there is none
    pub fn lower_corner(&self, values: &[f64], response: Response) -> f64 {
        let level = self.pass_band(values, response) / SQRT_2;
        let passes = |step: f64| self.gain(values, at_step(step)) >= level;
        if response == Response::BandStop {
            let notch = self.notch(values);
            let mut steps = (0..=SCAN).rev().map(|i| i as f64);
            return match steps.find(|i| *i < notch && passes(*i)) {
                Some(last) if !passes(notch) => close_in(last, (last + 1.0).min(notch), passes),
                _ => f64::NAN,
            };
        }
        let first = (0..=SCAN).map(|i| i as f64).find(|i| passes(*i));
        let inside = match response {
            Response::BandPass => Some(first.unwrap_or(SCAN as f64).min(self.peak(values))),
            _ => first,
        };
        match inside {
            Some(inside) if inside > 0.0 => close_in(inside, inside.ceil() - 1.0, passes),
            _ => f64::NAN,
        }
    }

    /// The lowest and highest gain at a frequency with each value anywhere in its range. Near a resonance they are
    /// not at the ends of the ranges, so each value is also varied between its ends, with the others at theirs.
    pub fn gain_range(&self, ranges: &[(f64, f64)], hertz: f64) -> (f64, f64) {
        let loose: Vec<usize> = (0..ranges.len())
            .filter(|i| ranges[*i].0 < ranges[*i].1)
            .collect();
        let mut values: Vec<f64> = ranges.iter().map(|r| r.0).collect();
        let first = self.gain(&values, hertz);
        let (mut low, mut high) = (first, first);
        for ends in 0..1usize << loose.len() {
            for (bit, at) in loose.iter().enumerate() {
                let (from, to) = ranges[*at];
                values[*at] = if ends >> bit & 1 == 1 { to } else { from };
            }
            for (bit, at) in loose.iter().enumerate() {
                // From the other end of this one it would be the same way
                if ends >> bit & 1 == 1 {
                    continue;
                }
                let (from, to) = ranges[*at];
                let with = |step: f64| {
                    let mut values = values.clone();
                    values[*at] = from + (to - from) * step / SCAN as f64;
                    self.gain(&values, hertz)
                };
                high = high.max(with(highest(with)));
                low = low.min(with(highest(|step| -with(step))));
            }
        }
        (low, high)
    }
}

/// The step from 0 to [`SCAN`], or the place between two, at which `rule` is highest
fn highest(rule: impl Fn(f64) -> f64) -> f64 {
    let last = SCAN as f64;
    let (mut best, mut most) = (0.0, f64::NEG_INFINITY);
    for step in (0..=SCAN).map(|i| i as f64) {
        let value = rule(step);
        if value > most {
            (best, most) = (step, value);
        }
    }
    let (mut from, mut to) = ((best - 1.0).max(0.0), (best + 1.0).min(last));
    for _ in 0..STEPS {
        let third = (to - from) / 3.0;
        if rule(from + third) < rule(to - third) {
            from += third;
        } else {
            to -= third;
        }
    }
    let middle = from.midpoint(to);
    if rule(middle) > most { middle } else { best }
}

/// The frequency at a step of the scan, or between two, Hz
fn at_step(step: f64) -> f64 {
    LOWEST * (HIGHEST / LOWEST).powf(step / SCAN as f64)
}

/// The frequency between a step that passes and one that does not at which that changes, Hz
fn close_in(mut inside: f64, mut outside: f64, passes: impl Fn(f64) -> bool) -> f64 {
    for _ in 0..STEPS {
        let middle = inside.midpoint(outside);
        if passes(middle) {
            inside = middle;
        } else {
            outside = middle;
        }
    }
    at_step(inside)
}

/// The unknowns of linear equations, one row each with its right side last, by Gauss's elimination
fn solve(mut rows: Vec<Vec<Complex>>) -> Vec<Complex> {
    let size = rows.len();
    for at in 0..size {
        let best = (at..size).max_by(|a, b| rows[*a][at].size().total_cmp(&rows[*b][at].size()));
        rows.swap(at, best.unwrap_or(at));
        let pivot = rows[at].clone();
        for row in &mut rows[at + 1..] {
            let factor = row[at] / pivot[at];
            for (cell, above) in row.iter_mut().zip(&pivot).skip(at) {
                *cell = *cell - factor * *above;
            }
        }
    }
    let mut out = vec![Complex::ZERO; size];
    for at in (0..size).rev() {
        let known = (at + 1..size).fold(Complex::ZERO, |sum, i| sum + rows[at][i] * out[i]);
        out[at] = (rows[at][size] - known) / rows[at][at];
    }
    out
}

/// A factor between two voltages in decibels. Less than a millionth of a decibel is none: it is what rounding leaves
/// of a gain of 1, and its digits differ from machine to machine.
fn decibels(factor: f64) -> f64 {
    let gain = 20.0 * factor.log10();
    if gain.abs() < 1e-6 { 0.0 } else { gain }
}

/// The resonance of an inductor and a capacitor, Hz: `1 / (2π √(L C))` (The Art of Electronics, 3rd edition,
/// section 1.7)
fn resonance(henries: f64, farads: f64) -> f64 {
    1.0 / (TAU * (henries * farads).sqrt())
}

fn run(cx: &Circuit, inputs: &Inputs) -> Answer {
    let search = Search::of(cx);
    let supplies = search.supplies();
    let taken: BTreeSet<NetId> = supplies.iter().map(|f| f.output).collect();
    let signals = search.nets().filter(|net| !taken.contains(net));
    let signals: Vec<Filter> = signals.filter_map(|net| search.signal(net)).collect();
    let mut notes = Vec::new();
    let mut flat = Vec::new();
    let mut found: Vec<Found> = Vec::new();
    for filter in signals.iter().chain(&supplies) {
        match Found::of(&search, filter, inputs) {
            Some(filter) => found.push(filter),
            // A coupling capacitor alone is not worth a word
            None if filter.region.lumps.len() == 1 => {}
            None => flat.push(search.name(filter.output)),
        }
    }
    if !flat.is_empty() {
        notes.push(format!(
            "The capacitors and inductors at {} change nothing over the frequency: they are no filter.",
            flat.join(", ")
        ));
    }
    // Between two pins that may both drive, the parts can make a filter in both directions
    let ends: BTreeSet<(NetId, NetId)> = found.iter().map(Found::ends).collect();
    found.retain(|filter| {
        let (output, source) = filter.ends();
        let is_unclear = ends.contains(&(source, output));
        if is_unclear && output < source {
            notes.push(format!(
                "Nothing says which way the filter between {} and {} goes: the pins at both ends may drive it.",
                search.name(output),
                search.name(source)
            ));
        }
        !is_unclear
    });
    let entries = found.iter().map(Found::entry).collect();
    let mut answer = Answer::of(
        entries,
        "The board has no filter: no resistor or inductor with a capacitor between one source and a pin that reads it, and no divider with a capacitor.",
    );
    answer.notes.extend(notes);
    answer
}

/// What a net is to a filter that reaches it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// Only passives and inputs are on it: the filter goes on
    Inner,
    /// Something drives it
    Signal,
    Rail,
    Ground,
    /// It has a part that makes the circuit no filter
    Blocked,
}

/// Parts of one kind in parallel between two nets
struct Lump {
    element: Element,
    ends: [NetId; 2],
    parts: Vec<PartId>,
    /// All of them together
    value: Reading,
    /// The DC resistance of an inductor
    winding: Option<Reading>,
}

/// The passives around a net, up to the nets that hold or drive them
struct Region {
    lumps: Vec<Lump>,
    /// The nets between, the one that is read first
    inner: Vec<NetId>,
    places: BTreeMap<NetId, Place>,
}

impl Region {
    fn at(&self, place: Place) -> impl Iterator<Item = NetId> {
        let nets = self.places.iter();
        nets.filter(move |(_, p)| **p == place).map(|(net, _)| *net)
    }

    /// The one net that gives a net its DC voltage through resistors and inductors: its driver, else its one rail or
    /// ground
    fn feeds(&self, net: NetId) -> Option<NetId> {
        let mut seen = vec![net];
        let mut ends = BTreeSet::new();
        let mut next = 0;
        while let Some(here) = seen.get(next).copied() {
            next += 1;
            for lump in &self.lumps {
                let far = match lump.ends {
                    _ if lump.element == Element::Capacitor => continue,
                    [a, b] if a == here => b,
                    [a, b] if b == here => a,
                    _ => continue,
                };
                if !self.inner.contains(&far) {
                    ends.insert(far);
                } else if !seen.contains(&far) {
                    seen.push(far);
                }
            }
        }
        let is_driven = |net: &&NetId| self.places.get(*net) == Some(&Place::Signal);
        let mut driven = ends.iter().filter(is_driven);
        match (driven.next(), driven.next()) {
            (Some(one), None) => Some(*one),
            (None, _) if ends.len() == 1 => ends.first().copied(),
            _ => None,
        }
    }
}

/// A filter of the board
struct Filter {
    region: Region,
    output: NetId,
    source: NetId,
    /// The negative input and the net that drives it, of a filter in front of a differential input
    negative: Option<(NetId, NetId)>,
    readers: Vec<PinId>,
}

/// Uses of a pin whose net is no output of a filter: its parts set, feed or steady something
const UNFIT_USES: &[PinUse] = &[
    PinUse::Supply,
    PinUse::Ground,
    PinUse::PowerOutput,
    PinUse::SwitchNode,
    PinUse::Bootstrap,
    PinUse::Feedback,
    PinUse::Compensation,
    PinUse::SoftStart,
    PinUse::Setting,
    PinUse::InternalSupply,
    PinUse::CrystalIn,
    PinUse::CrystalOut,
    PinUse::Gate,
    PinUse::Drain,
    PinUse::Source,
    PinUse::Base,
    PinUse::Collector,
    PinUse::Emitter,
    PinUse::Anode,
    PinUse::Cathode,
];

/// Roles of a passive that is no part of a filter
const UNFIT_ROLES: &[PassiveRole] = &[
    PassiveRole::InternalSupply,
    PassiveRole::NoiseFilter,
    PassiveRole::SetBypass,
    PassiveRole::SoftStart,
    PassiveRole::Timing,
    PassiveRole::Bootstrap,
    PassiveRole::FlyingCap,
    PassiveRole::CrystalLoad,
    PassiveRole::OscillatorResistor,
    PassiveRole::Compensation,
    PassiveRole::LoopFilter,
    PassiveRole::FeedForward,
    PassiveRole::FeedbackCap,
    PassiveRole::Integrator,
    PassiveRole::Snubber,
    PassiveRole::GateCap,
    PassiveRole::Hold,
    PassiveRole::PeakDetector,
    PassiveRole::MainsX,
    PassiveRole::BarrierY,
    PassiveRole::PowerInductor,
    PassiveRole::BiasTee,
    PassiveRole::CommonModeChoke,
    PassiveRole::FeedbackDivider,
    PassiveRole::SetResistor,
    PassiveRole::Gain,
    PassiveRole::Hysteresis,
    PassiveRole::LedResistor,
    PassiveRole::GateResistor,
];

/// Finds the filters. Nets joined by a 0 Ω link, a net tie or a fuse count as one, which goes by the first of them.
struct Search<'a> {
    cx: &'a Circuit<'a>,
    /// The first net of every net that is joined to others
    first: BTreeMap<NetId, NetId>,
    /// All nets joined to a first one
    joined: BTreeMap<NetId, Vec<NetId>>,
    /// The nets at a current-sense resistor, whose voltage drives what follows
    shunts: BTreeSet<NetId>,
}

/// A channel that joins its nets with no impedance to speak of
fn is_wire(edge: &Edge) -> bool {
    match edge.element {
        Channel::Short | Channel::Fuse => true,
        Channel::Resistor(ohms) => ohms == Some(0.0),
        _ => false,
    }
}

fn element(edge: &Edge) -> Option<Element> {
    match edge.element {
        _ if is_wire(edge) => None,
        Channel::Resistor(_) => Some(Element::Resistor),
        Channel::Capacitor(_) => Some(Element::Capacitor),
        Channel::Inductor | Channel::Ferrite => Some(Element::Inductor),
        _ => None,
    }
}

impl<'a> Search<'a> {
    fn of(cx: &'a Circuit<'a>) -> Search<'a> {
        let mut first: BTreeMap<NetId, NetId> = BTreeMap::new();
        for edge in cx.conduction.edges.iter().filter(|e| is_wire(e)) {
            let a = *first.entry(edge.a).or_insert(edge.a);
            let b = *first.entry(edge.b).or_insert(edge.b);
            for net in first.values_mut().filter(|net| **net == a.max(b)) {
                *net = a.min(b);
            }
        }
        let mut joined: BTreeMap<NetId, Vec<NetId>> = BTreeMap::new();
        for (net, first) in &first {
            joined.entry(*first).or_default().push(*net);
        }
        let mut search = Search {
            cx,
            first,
            joined,
            shunts: BTreeSet::new(),
        };
        let edges = cx.conduction.edges.iter();
        let shunts = edges.filter(|e| cx.roles.has(e.part, PassiveRole::Shunt));
        search.shunts = shunts
            .flat_map(|e| [search.first(e.a), search.first(e.b)])
            .collect();
        search
    }

    fn first(&self, net: NetId) -> NetId {
        self.first.get(&net).copied().unwrap_or(net)
    }

    /// Every net, joined ones once
    fn nets(&self) -> impl Iterator<Item = NetId> {
        let nets = (0..self.cx.board().nets.len()).map(NetId::from_index);
        nets.filter(|net| self.first(*net) == *net)
    }

    fn joined(&self, net: NetId) -> Vec<NetId> {
        self.joined.get(&net).cloned().unwrap_or_else(|| vec![net])
    }

    /// The name to show for joined nets: that of the one where the power enters, else of the first one with more than
    /// passives on it
    fn name(&self, net: NetId) -> &'a str {
        let joined = self.joined(net);
        let is_fed = |n: &&NetId| !self.cx.feeds.sources_on(**n).is_empty();
        let is_used = |n: &&NetId| {
            self.cx.power.is_power_net(**n)
                || net_pins(self.cx.board(), **n).any(|p| !self.is_bystander(p))
        };
        let named = joined.iter().find(is_fed);
        let named = named.or_else(|| joined.iter().find(is_used));
        self.cx.net_name(named.copied().unwrap_or(net))
    }

    fn part_of(&self, pin: PinId) -> PartId {
        self.cx.board().pin(pin).part
    }

    fn class_at(&self, pin: PinId) -> PartClass {
        self.cx.classes.get(self.part_of(pin))
    }

    /// A pin of a part that neither drives nor reads: the passives, and diodes that clamp the net
    fn is_bystander(&self, pin: PinId) -> bool {
        match self.class_at(pin) {
            PartClass::Resistor
            | PartClass::Thermistor { .. }
            | PartClass::Capacitor { .. }
            | PartClass::Inductor
            | PartClass::FerriteBead
            | PartClass::Fuse { .. }
            | PartClass::NetTie
            | PartClass::Jumper
            | PartClass::TestPoint
            | PartClass::Fiducial
            | PartClass::MountingHole => true,
            class => class.is_diode() && !class.is_led(),
        }
    }

    /// The pins on joined nets that drive or read them
    fn pins(&self, net: NetId) -> Vec<PinId> {
        let joined = self.joined(net);
        let pins = joined.iter().flat_map(|n| net_pins(self.cx.board(), *n));
        pins.filter(|p| self.cx.view.fitted(self.part_of(*p)) && !self.is_bystander(*p))
            .collect()
    }

    /// Whether the part of a pin is a chip; one of an unknown class most likely is
    fn is_chip(&self, pin: PinId) -> bool {
        let class = self.class_at(pin);
        class.is_ic() || class == PartClass::Unknown
    }

    fn is_connector(&self, pin: PinId) -> bool {
        let class = self.class_at(pin);
        class.is_connector() || class == PartClass::Mated
    }

    /// An antenna, or the pin of a radio that goes to one
    fn is_radio(&self, pin: PinId) -> bool {
        let pin = self.cx.board().pin(pin);
        let name = pin.name.to_uppercase();
        let mut words = name.split(|c: char| !c.is_ascii_alphanumeric());
        self.cx.part_name(pin.part).starts_with("AE")
            || words.any(|w| w.starts_with("ANT") || (w.starts_with("RF") && w != "RFU"))
    }

    /// An output that only drives
    fn is_output(&self, pin: PinId) -> bool {
        let drive = self.cx.pins.drive(pin);
        let etype = self.cx.board().pin(pin).etype.get().copied();
        etype == Some(EcadPinType::PowerOut)
            || matches!(
                drive,
                Some(Drive::PushPull | Drive::OpenDrain | Drive::OpenSource)
            )
    }

    fn place(&self, net: NetId) -> Place {
        let cx = self.cx;
        let joined = self.joined(net);
        if joined.iter().any(|n| cx.power.switching_nodes.contains(n)) {
            return Place::Blocked;
        }
        if joined.iter().any(|n| cx.power.is_ground(*n)) {
            return Place::Ground;
        }
        if joined.iter().any(|n| cx.power.is_power_net(*n)) {
            return Place::Rail;
        }
        let mut place = match self.shunts.contains(&net) {
            true => Place::Signal,
            false => Place::Inner,
        };
        for pin in self.pins(net) {
            let what = cx.pins.what(pin);
            let is_reader = cx.pins.drive(pin) == Some(Drive::Input)
                || matches!(what, Some(PinUse::Supply | PinUse::Reference));
            if self.is_radio(pin)
                || matches!(what, Some(PinUse::SwitchNode | PinUse::PowerOutput))
                || !(self.is_chip(pin) || self.is_connector(pin))
            {
                return Place::Blocked;
            }
            if self.is_connector(pin) || !is_reader {
                place = Place::Signal;
            }
        }
        place
    }

    /// The passives around a net; `None` when a part among them makes the circuit no filter
    fn region(&self, net: NetId) -> Option<Region> {
        let mut inner = vec![net];
        let mut places = BTreeMap::new();
        let mut seen: BTreeSet<(PinId, PinId)> = BTreeSet::new();
        let mut groups: BTreeMap<(NetId, NetId, Element), Vec<PartId>> = BTreeMap::new();
        let mut next = 0;
        while let Some(here) = inner.get(next).copied() {
            next += 1;
            let joined = self.joined(here);
            for edge in joined.iter().flat_map(|n| self.cx.conduction.edges_at(*n)) {
                let Some(element) = element(edge) else {
                    continue;
                };
                let (a, b) = (self.first(edge.a), self.first(edge.b));
                if a == b || !seen.insert(edge.pins) {
                    continue;
                }
                if UNFIT_ROLES.iter().any(|r| self.cx.roles.has(edge.part, *r)) {
                    return None;
                }
                let parts = groups.entry((a.min(b), a.max(b), element)).or_default();
                parts.push(edge.part);
                let far = if a == here { b } else { a };
                if inner.contains(&far) {
                    continue;
                }
                match self.place(far) {
                    Place::Blocked => return None,
                    Place::Inner if inner.len() == INNER_MAX => return None,
                    Place::Inner => inner.push(far),
                    place => {
                        places.insert(far, place);
                    }
                }
            }
        }
        let lumps = groups
            .into_iter()
            .map(|((a, b, element), parts)| lump(self.cx, element, [a, b], parts));
        Some(Region {
            lumps: lumps.collect(),
            inner,
            places,
        })
    }

    /// The pins that read a net when it can be the output of a filter: inputs of chips, or a connector alone
    fn readers(&self, net: NetId) -> Option<Vec<PinId>> {
        let nets = self.joined(net);
        if nets.iter().any(|n| self.cx.power.is_power_net(*n)) || self.shunts.contains(&net) {
            return None;
        }
        let pins = self.pins(net);
        let is_fit = |pin: &PinId| {
            let what = self.cx.pins.what(*pin);
            self.is_chip(*pin)
                && !self.is_output(*pin)
                && !self.is_radio(*pin)
                && what.is_none_or(|w| !UNFIT_USES.contains(&w))
        };
        let is_outlet = pins.iter().all(|p| self.is_connector(*p));
        (!pins.is_empty() && (is_outlet || pins.iter().all(is_fit))).then_some(pins)
    }

    /// The channel of an amplifier that a pin belongs to and what it is there
    fn amplifier(&self, pin: PinId) -> Option<(AmpPin, String, u32)> {
        let inst = self.cx.board().pin(pin);
        let (role, channel) = amp_pin(&inst.name, inst.etype.get().copied())?;
        Some((role, channel, inst.unit))
    }

    /// Whether a pin is the positive or the negative one of a pair of inputs
    fn is_positive(&self, pin: PinId) -> Option<bool> {
        let inst = self.cx.board().pin(pin);
        let etype = inst.etype.get().copied();
        let amplifier = amp_pin(&inst.name, etype).and_then(|(role, _)| match role {
            AmpPin::InP => Some(true),
            AmpPin::InN => Some(false),
            AmpPin::Out => None,
        });
        amplifier.or_else(|| sense_pin(&inst.name, etype).map(|(is_positive, _)| is_positive))
    }

    /// Whether one of the readers belongs to the stage that drives the source: feedback, or an oscillator
    fn is_loop(&self, source: NetId, readers: &[PinId]) -> bool {
        let drivers = self.pins(source);
        readers.iter().any(|reader| {
            let mut same = drivers
                .iter()
                .filter(|d| self.part_of(**d) == self.part_of(*reader));
            match self.class_at(*reader) {
                PartClass::Logic { .. } => same.next().is_some(),
                PartClass::Opamp | PartClass::Comparator => {
                    let stage =
                        |pin: PinId| self.amplifier(pin).map(|(_, name, unit)| (name, unit));
                    same.any(|d| stage(*d).is_none() || stage(*d) == stage(*reader))
                }
                _ => false,
            }
        })
    }

    /// The filter whose output is a net that is no supply
    fn signal(&self, output: NetId) -> Option<Filter> {
        let readers = self.readers(output)?;
        let region = self.region(output)?;
        if region.lumps.iter().all(|l| l.element == Element::Resistor) {
            return None;
        }
        if let Some((negative, more)) = self.pair(&region, &readers) {
            return self.differential(region, output, readers, negative, more);
        }
        let is_inverting = |pin: &PinId| {
            self.class_at(*pin) == PartClass::Opamp
                && matches!(self.amplifier(*pin), Some((AmpPin::InN, ..)))
        };
        if readers.iter().any(is_inverting) {
            return None;
        }
        let is_reset = |pin: &PinId| matches!(self.cx.pins.what(*pin), Some(PinUse::Reset { .. }));
        let signals: Vec<NetId> = region.at(Place::Signal).collect();
        let rails: Vec<NetId> = region.at(Place::Rail).collect();
        let source = match (signals.as_slice(), rails.as_slice()) {
            ([one], _) if !self.is_loop(*one, &readers) => *one,
            ([], [rail]) if divides(&region, *rail) && !readers.iter().any(is_reset) => *rail,
            _ => return None,
        };
        // Between two connector pins, or a connector and a pin that may read too, nothing says which way it goes
        let is_outlet = readers.iter().all(|p| self.is_connector(*p));
        if is_outlet && !self.pins(source).iter().any(|p| self.is_output(*p)) {
            return None;
        }
        Some(Filter {
            region,
            output,
            source,
            negative: None,
            readers,
        })
    }

    /// The other net of a differential input, with its pins: a capacitor joins the two and one part reads both
    fn pair(&self, region: &Region, readers: &[PinId]) -> Option<(NetId, Vec<PinId>)> {
        let output = region.inner[0];
        region.lumps.iter().find_map(|lump| {
            let far = match lump.ends {
                [a, b] if a == output => b,
                [a, _] => a,
            };
            if lump.element != Element::Capacitor
                || !lump.ends.contains(&output)
                || !region.inner.contains(&far)
            {
                return None;
            }
            let more = self.readers(far)?;
            let is_shared = |p: &PinId| {
                self.is_chip(*p) && readers.iter().any(|r| self.part_of(*r) == self.part_of(*p))
            };
            more.iter().any(is_shared).then_some((far, more))
        })
    }

    /// The filter in front of a differential input, once: seen from the positive pin
    fn differential(
        &self,
        region: Region,
        output: NetId,
        mut readers: Vec<PinId>,
        negative: NetId,
        more: Vec<PinId>,
    ) -> Option<Filter> {
        let sign = |pins: &[PinId]| pins.iter().find_map(|p| self.is_positive(*p));
        let is_first = match (sign(&readers), sign(&more)) {
            (Some(is_positive), _) => is_positive,
            (None, Some(is_other_positive)) => !is_other_positive,
            (None, None) => output < negative,
        };
        let (source, back) = (region.feeds(output)?, region.feeds(negative)?);
        let has_others = region.at(Place::Signal).any(|n| n != source && n != back);
        readers.extend(more);
        if !is_first || source == back || has_others || self.is_loop(source, &readers) {
            return None;
        }
        Some(Filter {
            region,
            output,
            source,
            negative: Some((negative, back)),
            readers,
        })
    }

    /// The filters in front of supply and reference pins and between rails
    fn supplies(&self) -> Vec<Filter> {
        self.nets().filter_map(|net| self.supply(net)).collect()
    }

    fn supply(&self, output: NetId) -> Option<Filter> {
        let cx = self.cx;
        let joined = self.joined(output);
        let is_supply = |pin: &PinId| {
            let what = cx.pins.what(*pin);
            self.is_chip(*pin) && matches!(what, Some(PinUse::Supply | PinUse::Reference))
        };
        let is_rail = joined.iter().any(|n| cx.power.is_rail(*n));
        let pins = self.pins(output);
        let is_unfit = |n: &NetId| {
            cx.power.is_ground(*n)
                || cx.power.switching_nodes.contains(n)
                || !cx.feeds.shunts_on(*n).is_empty()
        };
        if joined.iter().any(is_unfit) || !(is_rail || pins.iter().any(is_supply)) {
            return None;
        }
        let edges = joined.iter().flat_map(|n| cx.conduction.edges_at(*n));
        let edges: Vec<(&Edge, Element, NetId)> = edges
            .filter_map(|e| Some((e, element(e)?, self.far(e, output))))
            .collect();
        let source = self.supplied_by(output, &joined, &edges)?;
        let mut groups: BTreeMap<(NetId, Element), Vec<PartId>> = BTreeMap::new();
        let mut inner = vec![output];
        let mut places = BTreeMap::from([(source, Place::Rail)]);
        let mut lumps = Vec::new();
        for (edge, element, far) in edges {
            let is_ground = cx.power.is_ground(far);
            if is_ground && element == Element::Resistor && !is_rail {
                // A divider makes the voltage
                return None;
            }
            if far == source || is_ground {
                places.entry(far).or_insert(Place::Ground);
                groups.entry((far, element)).or_default().push(edge.part);
            } else if element == Element::Resistor
                && inner.len() < INNER_MAX
                && !inner.contains(&far)
                && let Some((ground, capacitors)) = self.damper(far, output)
            {
                inner.push(far);
                places.insert(ground, Place::Ground);
                lumps.push(lump(cx, element, [output, far], vec![edge.part]));
                lumps.push(lump(cx, Element::Capacitor, [far, ground], capacitors));
            }
        }
        lumps.extend(
            groups
                .into_iter()
                .map(|((far, element), parts)| lump(cx, element, [far, output], parts)),
        );
        let holds = |l: &Lump| l.element == Element::Capacitor && !l.ends.contains(&source);
        lumps.iter().any(holds).then(|| Filter {
            region: Region {
                lumps,
                inner,
                places,
            },
            output,
            source,
            negative: None,
            readers: pins.into_iter().filter(|p| self.is_chip(*p)).collect(),
        })
    }

    /// The joined net at the other end of an edge
    fn far(&self, edge: &Edge, net: NetId) -> NetId {
        let a = self.first(edge.a);
        if a == net { self.first(edge.b) } else { a }
    }

    /// The one net that a rail gets its power from through a resistor or an inductor, when it has no other source
    fn supplied_by(
        &self,
        output: NetId,
        joined: &[NetId],
        edges: &[(&Edge, Element, NetId)],
    ) -> Option<NetId> {
        let cx = self.cx;
        let mut series: BTreeMap<NetId, BTreeSet<PartId>> = BTreeMap::new();
        let unfit = [
            PassiveRole::PowerInductor,
            PassiveRole::CommonModeChoke,
            PassiveRole::BiasTee,
        ];
        for &(edge, element, far) in edges {
            let is_fit = match element {
                Element::Capacitor => false,
                Element::Resistor => cx.roles.has(edge.part, PassiveRole::RailFilter),
                Element::Inductor => !unfit.iter().any(|r| cx.roles.has(edge.part, *r)),
            };
            let is_switched = cx.power.switching_nodes.contains(&far);
            if is_fit && !is_switched && far != output && !cx.power.is_ground(far) {
                series.entry(far).or_default().insert(edge.part);
            }
        }
        let feeding = series.into_iter().filter(|(far, parts)| {
            let passes = |link: &Link| {
                let is_small = link.ohms.is_some_and(|r| r <= MAX_FEED_OHMS);
                !parts.contains(&link.part) && (link.kind != LinkKind::Resistor || is_small)
            };
            let inside = [
                SourceKind::Regulator,
                SourceKind::LoadSwitch,
                SourceKind::PowerOut,
                SourceKind::Battery,
            ];
            // A connector gives power or hands it out: it counts only where the board itself has no source
            let outside = [SourceKind::Connector];
            let near = self.joined(*far);
            let feeds = |kinds: &[SourceKind]| {
                let fed = cx.feeds.fed_by(kinds, &passes);
                let here = near.iter().any(|n| fed.contains_key(n));
                (here, joined.iter().any(|n| fed.contains_key(n)))
            };
            match feeds(&inside) {
                (true, false) => true,
                (false, false) => feeds(&outside) == (true, false),
                (_, true) => false,
            }
        });
        let feeding: Vec<NetId> = feeding.map(|(far, _)| far).collect();
        match feeding.as_slice() {
            [one] => Some(*one),
            _ => None,
        }
    }

    /// The capacitors to ground behind a resistor on a rail when nothing else is there: they damp the rail
    fn damper(&self, net: NetId, rail: NetId) -> Option<(NetId, Vec<PartId>)> {
        if self.place(net) != Place::Inner || !self.pins(net).is_empty() {
            return None;
        }
        let mut ground = None;
        let mut capacitors = Vec::new();
        let joined = self.joined(net);
        for edge in joined.iter().flat_map(|n| self.cx.conduction.edges_at(*n)) {
            let far = self.far(edge, net);
            match element(edge) {
                Some(Element::Capacitor) if self.cx.power.is_ground(far) => {
                    ground = Some(far);
                    capacitors.push(edge.part);
                }
                Some(Element::Resistor) if far == rail => {}
                _ if far == net => {}
                _ => return None,
            }
        }
        Some((ground?, capacitors))
    }
}

/// Whether resistors lead from the net that is read to a rail and to a ground
fn divides(region: &Region, rail: NetId) -> bool {
    let ends = |net: NetId| {
        let mut resistors = region
            .lumps
            .iter()
            .filter(|l| l.element == Element::Resistor);
        resistors.any(|l| l.ends.contains(&net))
    };
    ends(rail) && region.at(Place::Ground).any(ends)
}

/// Parts of one kind in parallel, with their value together
fn lump(cx: &Circuit, element: Element, ends: [NetId; 2], parts: Vec<PartId>) -> Lump {
    let values: Vec<Reading> = parts.iter().map(|p| value(cx, *p, element)).collect();
    let winding = (element == Element::Inductor).then(|| {
        let ohms = |part: &PartId| cx.param(*part, PassiveParam::Dcr, Unit::Ohm, f64::max);
        let windings: Vec<Reading> = parts.iter().map(ohms).collect();
        together(Element::Resistor, &windings)
    });
    Lump {
        element,
        ends,
        value: together(element, &values),
        winding,
        parts,
    }
}

/// The value of parts in parallel
fn together(element: Element, values: &[Reading]) -> Reading {
    if let [one] = values {
        return one.clone();
    }
    let unit = unit(element);
    let values: Vec<&Reading> = values.iter().collect();
    match element {
        Element::Capacitor => compute(unit, &values, |v| v.iter().sum()),
        Element::Resistor | Element::Inductor => compute(unit, &values, |v| {
            1.0 / v.iter().map(|x| 1.0 / x).sum::<f64>()
        }),
    }
}

fn unit(element: Element) -> Unit {
    match element {
        Element::Resistor => Unit::Ohm,
        Element::Capacitor => Unit::Farad,
        Element::Inductor => Unit::Henry,
    }
}

/// The value of one part. A bead states its impedance at 100 MHz, and where no source states its inductance, the
/// whole impedance is assumed to be that of one: `L = Z / (2π 100 MHz)`, as in the check PAS-35.
fn value(cx: &Circuit, part: PartId, element: Element) -> Reading {
    let name = cx.part_name(part);
    let main = cx.main_value(part)?;
    if main.unit == unit(element) {
        return Ok(main);
    }
    if element == Element::Inductor && main.unit == Unit::Ohm {
        let stated = cx.param(part, PassiveParam::Inductance, Unit::Henry, f64::min);
        if stated.is_ok() {
            return stated;
        }
        let mut henries = compute(Unit::Henry, &[&Ok(main)], |z| z[0] / (TAU * IMPEDANCE_AT))?;
        let rule = format!("the impedance of {name} at 100 MHz is that of an inductance alone");
        let assumed = Known::assumed(
            format!("{name} inductance"),
            henries.spread,
            Unit::Henry,
            rule,
        );
        henries.inputs.extend(assumed.inputs);
        return Ok(henries);
    }
    Err(Missing::new(format!(
        "The value of {name} is in {}, not in {}: its Value field would have to state it so.",
        main.unit.symbol(),
        unit(element).symbol()
    )))
}

/// A filter of the board as a network, with what is known of its values
struct Found<'a> {
    search: &'a Search<'a>,
    filter: &'a Filter,
    network: Network,
    /// One for each branch of the network
    values: Vec<Reading>,
    response: Response,
    /// Why the kind of filter is not known: a value that it depends on is missing
    unclear: Option<Missing>,
    /// The inductors whose DC resistance no source states
    lossless: Vec<PartId>,
    source: Option<Known>,
    load: Option<Known>,
    at: Option<Known>,
}

/// A value to tell the kind of filter with where the real one is not known
fn stand_in(element: Element) -> f64 {
    match element {
        Element::Resistor => 1e3,
        Element::Capacitor => 1e-9,
        Element::Inductor => 1e-6,
    }
}

impl<'a> Found<'a> {
    /// `None` when the frequency changes nothing at the output, or a rail reaches it undivided
    fn of(search: &'a Search<'a>, filter: &'a Filter, inputs: &Inputs) -> Option<Found<'a>> {
        let is_ground = |net: NetId| search.cx.power.is_ground(net);
        let back = filter.negative.map(|(_, back)| back);
        let is_split = back.is_some_and(|back| !is_ground(back) && !is_ground(filter.source));
        let mut found = Found {
            search,
            filter,
            network: Network {
                inner: filter.region.inner.len(),
                branches: Vec::new(),
                output: Node::Inner(0),
                reference: Node::Ground,
                drive: if is_split { (0.5, -0.5) } else { (1.0, -1.0) },
            },
            values: Vec::new(),
            response: Response::LowPass,
            unclear: None,
            lossless: Vec::new(),
            source: inputs.known("source", "Source resistance"),
            load: inputs.known("load", "Load resistance"),
            at: inputs.known("at", "Frequency"),
        };
        found.fill();
        // Two sets of values for those that are not known: with one of them a divider can be balanced by chance
        let guess = |factor: f64| {
            let all = found.network.branches.iter().zip(&found.values);
            let values = all.zip(0..).map(|((branch, value), at)| match value {
                Ok(known) => known.spread.nominal,
                Err(_) => stand_in(branch.element) * factor.powi(at),
            });
            found.network.response(&values.collect::<Vec<f64>>())
        };
        let kinds = [guess(1.0), guess(3.0)];
        if kinds[0] != kinds[1] {
            found.unclear = found.values.iter().find_map(|v| v.as_ref().err().cloned());
        }
        found.response = kinds[0].or(kinds[1])?;
        Some(found)
    }

    /// The net that is read and the one that drives it
    fn ends(&self) -> (NetId, NetId) {
        (self.filter.output, self.filter.source)
    }

    fn branch(&mut self, element: Element, [a, b]: [Node; 2], value: Reading) {
        self.network.branches.push(Branch { element, a, b });
        self.values.push(value);
    }

    fn inner(&mut self) -> Node {
        self.network.inner += 1;
        Node::Inner(self.network.inner - 1)
    }

    /// Makes the branches of the network
    fn fill(&mut self) {
        let filter = self.filter;
        let power = self.search.cx.power;
        let mut fixed: Vec<(NetId, Node)> = Vec::new();
        let drivers = [
            (Some(filter.source), Node::Source),
            (filter.negative.map(|(_, back)| back), Node::Return),
        ];
        let drivers: Vec<(NetId, Node)> = drivers
            .into_iter()
            .filter_map(|(net, node)| Some((net?, node)))
            .filter(|(net, _)| !power.is_ground(*net))
            .collect();
        let source = self.source.clone().filter(|s| s.spread.nominal > 0.0);
        for (net, node) in drivers {
            let at = match &source {
                Some(ohms) => {
                    let at = self.inner();
                    self.branch(Element::Resistor, [node, at], Ok(ohms.clone()));
                    at
                }
                None => node,
            };
            fixed.push((net, at));
        }
        let nodes = |net: NetId| {
            let inner = filter.region.inner.iter().position(|n| *n == net);
            let fixed = fixed.iter().find(|(n, _)| *n == net).map(|(_, node)| *node);
            inner.map(Node::Inner).or(fixed).unwrap_or(Node::Ground)
        };
        if let Some((negative, _)) = filter.negative {
            self.network.reference = nodes(negative);
        }
        for lump in &filter.region.lumps {
            let [a, b] = lump.ends.map(nodes);
            match &lump.winding {
                Some(Ok(ohms)) if ohms.spread.nominal > 0.0 => {
                    let middle = self.inner();
                    self.branch(lump.element, [a, middle], lump.value.clone());
                    self.branch(Element::Resistor, [middle, b], Ok(ohms.clone()));
                }
                winding => {
                    if matches!(winding, Some(Err(_))) {
                        self.lossless.extend(&lump.parts);
                    }
                    self.branch(lump.element, [a, b], lump.value.clone());
                }
            }
        }
        if let Some(load) = self.load.clone() {
            let ends = [self.network.output, self.network.reference];
            self.branch(Element::Resistor, ends, Ok(load));
        }
    }

    /// A value computed from those of the branches
    fn by_values(&self, unit: Unit, formula: impl Fn(&[f64]) -> f64) -> Reading {
        let values: Vec<&Reading> = self.values.iter().collect();
        compute(unit, &values, formula)
    }

    fn branches(&self, element: Element) -> Vec<&Reading> {
        let all = self.network.branches.iter().zip(&self.values);
        all.filter(|(b, _)| b.element == element)
            .map(|(_, v)| v)
            .collect()
    }

    fn part_names(&self, parts: &[PartId]) -> String {
        let names: Vec<&str> = parts.iter().map(|p| self.search.cx.part_name(*p)).collect();
        names.join(", ")
    }

    fn title(&self) -> String {
        let name = |net: NetId| self.search.name(net);
        let (output, source) = (name(self.filter.output), name(self.filter.source));
        match self.filter.negative {
            Some((negative, back)) => format!(
                "{output} and {} from {source} and {}",
                name(negative),
                name(back)
            ),
            None => format!("{output} from {source}"),
        }
    }

    fn entry(&self) -> Entry {
        let filter = self.filter;
        let ends = [Some(filter.output), Some(filter.source)];
        let pair = filter
            .negative
            .map_or([None; 2], |(a, b)| [Some(a), Some(b)]);
        let nets = ends.into_iter().chain(pair).flatten();
        let nets = nets.chain(filter.region.inner.iter().copied());
        let parts = filter.region.lumps.iter().flat_map(|l| &l.parts).copied();
        let mut entry = Entry::new(self.title())
            .about(nets.flat_map(|net| self.search.joined(net)))
            .about(parts)
            .about(filter.readers.iter().map(|p| self.search.part_of(*p)));
        let (lower, upper) = self.corners();
        entry.figures = self.figures(lower.as_ref(), upper.as_ref());
        entry.tables.push(self.parts());
        entry.curves = self.curves(lower.as_ref(), upper.as_ref());
        entry.notes = self.notes();
        entry
    }

    /// The corner below and the one above the pass band, as far as the kind of filter has them
    fn corners(&self) -> (Option<Reading>, Option<Reading>) {
        let (network, response) = (&self.network, self.response);
        let lower = || Some(self.by_values(Unit::Hertz, |v| network.lower_corner(v, response)));
        let upper = || Some(self.by_values(Unit::Hertz, |v| network.upper_corner(v, response)));
        match response {
            Response::LowPass => (None, upper()),
            Response::HighPass => (lower(), None),
            Response::BandPass | Response::BandStop => (lower(), upper()),
            Response::Shelf => {
                let gain = |hertz: f64| self.by_values(Unit::One, |v| network.gain(v, hertz));
                let (low, high) = match (gain(LOWEST), gain(HIGHEST)) {
                    (Ok(low), Ok(high)) => (low.spread.nominal, high.spread.nominal),
                    (Err(missing), _) | (_, Err(missing)) => return (None, Some(Err(missing))),
                };
                if low.min(high) * SQRT_2 >= low.max(high) {
                    let none = "The gain changes by less than 3 dB over all frequencies, so it has no corner.";
                    return (None, Some(Err(Missing::new(none))));
                }
                if low > high {
                    (None, upper())
                } else {
                    (lower(), None)
                }
            }
        }
    }

    fn figures(&self, lower: Option<&Reading>, upper: Option<&Reading>) -> Vec<Figure> {
        let (network, response) = (&self.network, self.response);
        let names = match (lower, upper) {
            (Some(_), Some(_)) => ("Lower corner", "Upper corner"),
            _ => ("Corner", "Corner"),
        };
        let mut figures = Vec::new();
        let below = "Below this frequency the filter weakens the signal: here 70.7 % of its voltage is left, 3 dB less than in the pass band.";
        let above = "Above this frequency the filter weakens the signal: here 70.7 % of its voltage is left, 3 dB less than in the pass band.";
        let helps = match response {
            Response::BandStop => (
                "The band that the filter weakens begins here: 70.7 % of the voltage is left, 3 dB less than in the pass band.",
                "The band that the filter weakens ends here: 70.7 % of the voltage is left, 3 dB less than in the pass band.",
            ),
            _ => (below, above),
        };
        for (corner, name, help) in [(lower, names.0, helps.0), (upper, names.1, helps.1)] {
            figures.extend(corner.map(|corner| Figure::new(name, help, corner)));
        }
        let help = "Which frequencies the filter passes: the low ones, the high ones, a band between or all but a band.";
        figures.push(match &self.unclear {
            Some(missing) => Figure::new("Type", help, &Err(missing.clone())),
            None => Figure::of("Type", help, Value::text(response.name()), Vec::new()),
        });
        if response == Response::BandStop {
            figures.push(Figure::new(
                "Notch",
                "The frequency that the filter weakens the most.",
                &self.by_values(Unit::Hertz, |v| network.notch_at(v)),
            ));
        }
        figures.push(Figure::new(
            "Pass-band gain",
            "How much of the signal's voltage is left where the filter passes it, in decibels: 0 dB is all of it.",
            &self.by_values(Unit::Decibel, |v| decibels(network.pass_band(v, response))),
        ));
        let (inductors, capacitors) = (
            self.branches(Element::Inductor),
            self.branches(Element::Capacitor),
        );
        if response == Response::LowPass
            && inductors.is_empty()
            && capacitors.len() == 1
            && let Some(upper) = upper
        {
            figures.extend(settling(upper));
        }
        if let ([henries], [farads]) = (inductors.as_slice(), capacitors.as_slice()) {
            let both = [*henries, *farads];
            figures.push(Figure::new(
                "Resonance",
                "The frequency at which the inductor and the capacitor swing against each other.",
                &compute(Unit::Hertz, &both, |v| resonance(v[0], v[1])),
            ));
            figures.push(Figure::new(
                "Characteristic impedance",
                "The impedance of the inductor and of the capacitor at the resonance: a load of about this resistance damps the filter.",
                // √(L / C)
                &compute(Unit::Ohm, &both, |v| (v[0] / v[1]).sqrt()),
            ));
        }
        // The pass band of a band-pass is its peak
        if !inductors.is_empty() && response != Response::BandPass {
            figures.push(Figure::new(
                "Peak",
                "How much stronger than in the pass band the signal gets at the resonance, in decibels: 0 dB is no peak.",
                &self.peak(),
            ));
        }
        if let Some(at) = &self.at {
            let gain = self.gain_at(at.spread.nominal).map(|mut gain| {
                gain.inputs.extend(at.inputs.iter().cloned());
                gain
            });
            figures.push(Figure::new(
                "Gain at the given frequency",
                "How much of the signal's voltage is left at the frequency you gave, in decibels: -20 dB is a tenth.",
                &gain,
            ));
        }
        figures
    }

    /// The gain at a frequency, dB
    fn gain_at(&self, hertz: f64) -> Reading {
        let network = &self.network;
        let mut gain = self.by_values(Unit::Decibel, |v| decibels(network.gain(v, hertz)))?;
        let spreads = self.values.iter().flatten().map(|v| v.spread);
        let ranges: Vec<(f64, f64)> = spreads.map(|s| (s.low, s.high)).collect();
        if ranges.iter().filter(|r| r.0 < r.1).count() <= GAIN_RANGE_MAX {
            let (low, high) = network.gain_range(&ranges, hertz);
            gain.spread.low = gain.spread.low.min(decibels(low));
            gain.spread.high = gain.spread.high.max(decibels(high));
        } else if !self.branches(Element::Inductor).is_empty() {
            return Err(Missing::new(format!(
                "More than {GAIN_RANGE_MAX} values have a tolerance: too many to search for the lowest and highest gain near a resonance."
            )));
        }
        Ok(gain)
    }

    /// The highest gain over that of the pass band, dB
    fn peak(&self) -> Reading {
        if self.branches(Element::Resistor).is_empty() {
            return Err(Missing::new(format!(
                "No resistance that damps the filter is known: the DC resistance of {} from an MPN with data in the parts snapshot or a part file would do, or a load resistance as an input.",
                self.part_names(&self.lossless)
            )));
        }
        let (network, response) = (&self.network, self.response);
        self.by_values(Unit::Decibel, |v| {
            decibels(network.top(v) / network.pass_band(v, response))
        })
    }

    fn parts(&self) -> Table {
        let mut table = Table::new(
            "Parts",
            &[
                ("Part", "A part of the filter"),
                ("Between", "The two nets it joins"),
                ("Value", "Its resistance, capacitance or inductance"),
            ],
        );
        for lump in &self.filter.region.lumps {
            let [a, b] = lump.ends.map(|net| self.search.name(net));
            for part in &lump.parts {
                table.row(vec![
                    Cell::item(*part),
                    Cell::text(format!("{a} and {b}")),
                    value(self.search.cx, *part, lump.element).into(),
                ]);
            }
        }
        table
    }

    /// Gain and phase around the corners; none when a value is not known
    fn curves(&self, lower: Option<&Reading>, upper: Option<&Reading>) -> Vec<Curve> {
        let network = &self.network;
        let values: Result<Vec<f64>, &Missing> = self
            .values
            .iter()
            .map(|v| v.as_ref().map(|known| known.spread.nominal))
            .collect();
        let corners: Vec<f64> = [lower, upper]
            .into_iter()
            .flatten()
            .filter_map(|corner| Some(corner.as_ref().ok()?.spread.nominal))
            .collect();
        let (Ok(values), Some(first), Some(last)) = (values, corners.first(), corners.last())
        else {
            return Vec::new();
        };
        let over = (first / CURVE_PAST, last * CURVE_PAST, CURVE_POINTS);
        let x = || Axis::logarithmic("Frequency", Unit::Hertz);
        let gain = |hertz: f64| decibels(network.gain(&values, hertz));
        let mut gains = Curve::new("Gain", x(), Axis::linear("Gain", Unit::Decibel))
            .line("Nominal", over, gain);
        // At a resonance the ends of the tolerances are not the ends of the gain
        let loose = self
            .values
            .iter()
            .flatten()
            .filter(|v| !v.spread.is_exact())
            .count();
        if self.branches(Element::Inductor).is_empty() && (1..=CURVE_ENDS_MAX).contains(&loose) {
            let ends = |hertz: f64| {
                let gain = self.by_values(Unit::Decibel, |v| decibels(network.gain(v, hertz)));
                gain.map_or((f64::NAN, f64::NAN), |g| (g.spread.low, g.spread.high))
            };
            gains =
                gains
                    .line("Lowest", over, |hertz| ends(hertz).0)
                    .line("Highest", over, |hertz| ends(hertz).1);
        }
        for corner in &corners {
            gains = gains.mark("Corner", *corner, gain(*corner));
        }
        let hertz: Vec<f64> = gains.lines[0].points.iter().map(|p| p[0]).collect();
        let phases = network.phases(&values, &hertz);
        let mut phase = Curve::new("Phase", x(), Axis::linear("Phase", Unit::Degree));
        phase.lines.push(Line {
            name: "Nominal".to_owned(),
            points: hertz.iter().zip(phases).map(|(f, p)| [*f, p]).collect(),
        });
        vec![gains, phase]
    }

    fn notes(&self) -> Vec<String> {
        let cx = self.search.cx;
        let mut notes = Vec::new();
        if self.source.is_none() {
            notes.push(format!(
                "What drives {} counts as 0 Ω. Its real resistance moves the corner: it can be given as an input.",
                self.search.name(self.filter.source)
            ));
        }
        if self.load.is_none() {
            notes.push(
                "The load of the filter counts as none. It can be given as an input.".to_owned(),
            );
        }
        if !self.lossless.is_empty() && !self.branches(Element::Resistor).is_empty() {
            notes.push(format!(
                "No source states the DC resistance of {}, which counts as 0 Ω: the real peak is lower.",
                self.part_names(&self.lossless)
            ));
        }
        if !self.branches(Element::Inductor).is_empty() {
            notes.push(
                "The capacitors count without a series resistance, which would make the peak lower."
                    .to_owned(),
            );
        }
        let names = |rule: &dyn Fn(PartId) -> bool| {
            let parts = self.filter.region.lumps.iter().flat_map(|l| &l.parts);
            let parts: Vec<PartId> = parts.copied().filter(|p| rule(*p)).collect();
            (!parts.is_empty()).then(|| self.part_names(&parts))
        };
        if let Some(names) = names(&|part| cx.classes.get(part).is_thermistor()) {
            notes.push(format!("{names} counts with its resistance at 25 °C."));
        }
        let is_estimate = |part: PartId| {
            let is_inductive = matches!(
                cx.classes.get(part),
                PartClass::Inductor | PartClass::FerriteBead
            );
            is_inductive
                && cx.main_value(part).is_ok_and(|v| v.unit == Unit::Ohm)
                && cx
                    .param(part, PassiveParam::Inductance, Unit::Henry, f64::min)
                    .is_err()
        };
        if let Some(names) = names(&is_estimate) {
            notes.push(format!(
                "The inductance of {names} is an estimate from the impedance at 100 MHz. A DC current through a bead makes it smaller and the corner higher."
            ));
        }
        notes
    }
}

/// How fast a filter with one capacitor follows a step: `τ = 1 / (2π f)`. The output is at `1 - exp(-t / τ)`, so from
/// 10 % to 90 % it takes `τ ln 9`, about 0.35 / f.
fn settling(corner: &Reading) -> [Figure; 2] {
    let time = compute(Unit::Second, &[corner], |f| 1.0 / (TAU * f[0]));
    let rise = compute(Unit::Second, &[corner], |f| 9f64.ln() / (TAU * f[0]));
    [
        Figure::new(
            "Time constant",
            "The time in which the output gets 63 % of the way to a new level. After five times this it is there within 1 %.",
            &time,
        ),
        Figure::new(
            "Rise time",
            "The time that the output takes from 10 % to 90 % of a step at the input.",
            &rise,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_rounding_leaves_of_a_gain_of_one_is_no_decibel() {
        for gain in [1.0, 1.0 - 2e-13, 1.0 + 2e-13] {
            assert_eq!(decibels(gain).to_bits(), 0.0_f64.to_bits(), "{gain}");
        }
        assert!((decibels(0.5) + 6.0206).abs() < 1e-4);
    }

    fn close(got: f64, want: f64) {
        assert!((got / want - 1.0).abs() < 1e-6, "{got} is not {want}");
    }

    fn branch(element: Element, a: Node, b: Node) -> Branch {
        Branch { element, a, b }
    }

    fn network(inner: usize, branches: Vec<Branch>) -> Network {
        Network {
            inner,
            branches,
            output: Node::Inner(inner - 1),
            reference: Node::Ground,
            drive: (1.0, 0.0),
        }
    }

    const OUT: Node = Node::Inner(0);

    #[test]
    fn low_pass_of_one_resistor_and_one_capacitor() {
        let rc = network(
            1,
            vec![
                branch(Element::Resistor, Node::Source, OUT),
                branch(Element::Capacitor, OUT, Node::Ground),
            ],
        );
        let values = [1e3, 100e-9];
        assert_eq!(rc.response(&values), Some(Response::LowPass));
        // 1 / (2π · 1 kΩ · 100 nF) = 1591.549 Hz
        let corner = rc.upper_corner(&values, Response::LowPass);
        close(corner, 1591.549431);
        // A decade above the corner: 1 / √(1 + 100), and at the corner 45° behind
        close(rc.gain(&values, 10.0 * corner), 1.0 / 101f64.sqrt());
        close(rc.phases(&values, &[corner])[0], -45.0);
    }

    #[test]
    fn high_pass_leads_below_its_corner() {
        let cr = network(
            1,
            vec![
                branch(Element::Capacitor, Node::Source, OUT),
                branch(Element::Resistor, OUT, Node::Ground),
            ],
        );
        let values = [1e-6, 50e3];
        assert_eq!(cr.response(&values), Some(Response::HighPass));
        // 1 / (2π · 1 µF · 50 kΩ) = 3.183 Hz
        let corner = cr.lower_corner(&values, Response::HighPass);
        close(corner, 3.183098862);
        close(cr.phases(&values, &[corner])[0], 45.0);
    }

    #[test]
    fn two_equal_stages_load_each_other() {
        let middle = Node::Inner(0);
        let out = Node::Inner(1);
        let ladder = network(
            2,
            vec![
                branch(Element::Resistor, Node::Source, middle),
                branch(Element::Capacitor, middle, Node::Ground),
                branch(Element::Resistor, middle, out),
                branch(Element::Capacitor, out, Node::Ground),
            ],
        );
        let values = [1e3, 100e-9, 1e3, 100e-9];
        // H = 1 / (1 - x² + 3jx) with x = ωRC. |H|² = 1/2: x⁴ + 7x² - 1 = 0, x² = (√53 - 7) / 2 = 0.1400549
        let corner = ladder.upper_corner(&values, Response::LowPass);
        close(corner, 1591.549431 * ((53f64.sqrt() - 7.0) / 2.0).sqrt());
        // The phase goes on past a quarter turn: at x = 1 it is exactly there
        close(ladder.phases(&values, &[1591.549431])[0], -90.0);
        assert!(ladder.phases(&values, &[100.0, 1e4, 1e6])[2] < -170.0);
    }

    fn loaded_lc() -> Network {
        network(
            1,
            vec![
                branch(Element::Inductor, Node::Source, OUT),
                branch(Element::Capacitor, OUT, Node::Ground),
                branch(Element::Resistor, OUT, Node::Ground),
            ],
        )
    }

    #[test]
    fn a_damped_resonance_peaks() {
        let lc = loaded_lc();
        // √(L / C) = 1 Ω and a load of 2 Ω: Q = 2. The peak is Q / √(1 - 1 / 4Q²) = 2 / √(15 / 16) = 2.0655911
        let values = [10e-6, 10e-6, 2.0];
        close(lc.top(&values), 2.0655911);
        close(resonance(10e-6, 10e-6), 15915.49431);
        // |H|² = 1/2: y² - 1.75 y - 1 = 0 with y = (f / f0)², y = (1.75 + √7.0625) / 2 = 2.2037682
        let corner = lc.upper_corner(&values, Response::LowPass);
        close(
            corner,
            15915.49431 * ((1.75 + 7.0625f64.sqrt()) / 2.0).sqrt(),
        );
    }

    #[test]
    fn resistors_alone_are_no_filter() {
        let divider = network(
            1,
            vec![
                branch(Element::Resistor, Node::Source, OUT),
                branch(Element::Resistor, OUT, Node::Ground),
            ],
        );
        assert_eq!(divider.response(&[1e3, 1e3]), None);
    }

    /// 1 kΩ into 10 µH beside a capacitor
    fn tank() -> Network {
        network(
            1,
            vec![
                branch(Element::Resistor, Node::Source, OUT),
                branch(Element::Inductor, OUT, Node::Ground),
                branch(Element::Capacitor, OUT, Node::Ground),
            ],
        )
    }

    #[test]
    fn a_narrow_band_has_both_corners() {
        // f = f0 (√(1 + 1/4Q²) ∓ 1/2Q) with Q = R √(C / L), for bands at any place between the steps of the scan
        for farads in [1e-9, 1.1e-9, 1.2e-9, 1.3e-9, 1.5e-9, 100e-9] {
            let values = [1e3, 10e-6, farads];
            assert_eq!(tank().response(&values), Some(Response::BandPass));
            let half = 1.0 / (2e3 * (farads / 10e-6).sqrt());
            let (middle, root) = (resonance(10e-6, farads), (1.0 + half * half).sqrt());
            let lower = tank().lower_corner(&values, Response::BandPass);
            let upper = tank().upper_corner(&values, Response::BandPass);
            close(lower, middle * (root - half));
            close(upper, middle * (root + half));
        }
    }

    #[test]
    fn two_high_passes_lead_by_half_a_turn() {
        let (middle, out) = (Node::Inner(0), Node::Inner(1));
        let ladder = network(
            2,
            vec![
                branch(Element::Capacitor, Node::Source, middle),
                branch(Element::Resistor, middle, Node::Ground),
                branch(Element::Capacitor, middle, out),
                branch(Element::Resistor, out, Node::Ground),
            ],
        );
        let phases = ladder.phases(&[100e-9, 1e3, 100e-9, 1e3], &[1.0, 1591.549431, 1e7]);
        assert!((179.0..180.0).contains(&phases[0]), "{phases:?}");
        close(phases[1], 90.0);
        assert!((0.0..1.0).contains(&phases[2]), "{phases:?}");
    }

    #[test]
    fn a_trap_to_ground_is_a_notch() {
        let (end, out) = (Node::Inner(0), Node::Inner(1));
        let trap = network(
            2,
            vec![
                branch(Element::Resistor, Node::Source, out),
                branch(Element::Inductor, out, end),
                branch(Element::Capacitor, end, Node::Ground),
            ],
        );
        let values = [1e3, 10e-6, 1e-9];
        assert_eq!(trap.response(&values), Some(Response::BandStop));
        let middle = resonance(10e-6, 1e-9);
        assert!((trap.notch_at(&values) / middle - 1.0).abs() < 1e-3);
        // |X| = R at the corners: f = f0 (√(1 + 1/4Q²) ∓ 1/2Q) with Q = √(L / C) / R = 0.1
        let root = 26f64.sqrt();
        let lower = trap.lower_corner(&values, Response::BandStop);
        close(lower, middle * (root - 5.0));
        let upper = trap.upper_corner(&values, Response::BandStop);
        close(upper, middle * (root + 5.0));
        // The phase falls to a quarter turn behind, and comes from a quarter turn ahead
        let phases = trap.phases(&values, &[1.0, middle * 0.9, middle * 1.1, 1e12]);
        assert!(phases[1] < 0.0 && phases[2] > 0.0, "{phases:?}");
    }

    #[test]
    fn the_highest_gain_can_lie_inside_the_tolerances() {
        let lc = loaded_lc();
        // At f0 of 10 µH and 10 µF the gain is Q = 10 Ω / 1 Ω, far more than with 8 or 12 µF
        let ranges = [(10e-6, 10e-6), (8e-6, 12e-6), (10.0, 10.0)];
        let (low, high) = lc.gain_range(&ranges, resonance(10e-6, 10e-6));
        close(high, 10.0);
        // 1 - ω²LC = -0.2, and 1 / Q = 0.1
        close(low, 1.0 / 0.05f64.sqrt());
    }
}
