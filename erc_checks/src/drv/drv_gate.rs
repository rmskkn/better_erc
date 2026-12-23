//! What the gate of a MOSFET sees, for `DRV-1`, `DRV-2`, `DRV-10` and `DRV-20`: the gate-source voltages that its
//! drivers, pull resistors, dividers and gate zener give it, state by state.
//!
//! The nets a gate reaches through resistors form a small resistor network. Rails and grounds fix the voltage of
//! its ends; logic pins, other transistors and buttons hold one of its nets at a voltage or let it go. Each
//! combination of these is a state, and each state gives one gate voltage. A net with anything else on it that
//! could set its voltage (a connector, a diode, a base, an analog output) makes the states in which nothing holds
//! it unknown.

use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::pin::pin_8_standoff::{ClampKind, rating};
use crate::text::pin_list;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_analysis::power_tree::Span;
use erc_analysis::value::format_si;
use erc_model::class::{Channel, DiodeKind, PartClass};
use erc_model::part_data::Figure;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

/// Most nets of a gate's network; a larger one is not judged
pub(crate) const NETS_MAX: usize = 12;
/// Most drivers of a gate's network; one with more is not judged
const DRIVERS_MAX: usize = 5;
/// What a joint without resistance counts as in the network, ohms
pub(crate) const JOINT_OHMS: f64 = 1e-3;
/// Voltages closer than this are one level
pub(crate) const SAME_VOLTS: f64 = 0.01;

/// The gate-source voltages of a MOSFET, positive in the direction that turns it on
#[derive(Clone, Copy, Debug)]
pub(crate) struct Vgs {
    /// The best its drivers do to turn it on, with the rails at their lowest
    pub on: f64,
    /// The best they do to turn it off, with the rails at their highest
    pub off: f64,
    /// The largest of either sign, with the rails at their highest
    pub peak: f64,
}

/// A fitted MOSFET, with the voltages its gate takes
pub(crate) struct GateDrive {
    pub part: PartId,
    pub channel: Channel,
    pub gate: NetId,
    pub drain: NetId,
    pub source: NetId,
    /// The pins that set the gate's level, none for a gate that only resistors hold
    pub drivers: Vec<PinId>,
    /// The gate voltage in every state that is known, with the rails at their lowest and at their highest
    levels: Vec<(f64, f64)>,
    /// Whether every state is known
    pub complete: bool,
    /// The zener between gate and source
    clamp: Option<Clamp>,
    /// The rails the levels rest on
    rails: BTreeSet<NetId>,
}

struct Clamp {
    part: PartId,
    volts: f64,
    source: Provenance,
}

/// The main path of a MOSFET with its gate
pub(crate) struct Fet {
    pub part: PartId,
    pub channel: Channel,
    pub gate: NetId,
    pub drain: NetId,
    pub source: NetId,
}

/// What a driver does with its net
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    /// Ties it to a rail or ground
    At(NetId),
    /// Drives it to a voltage that is not known
    Unsaid,
    Released,
}

/// The highest voltage a released driver lets its net have
#[derive(Clone, Copy, Debug)]
enum Stands {
    Any,
    UpTo(f64),
    /// No source says so; its supply voltage it does stand
    Supply(Option<f64>),
}

struct Driver {
    net: NetId,
    pin: PinId,
    levels: Vec<Level>,
    stands: Stands,
}

/// What a pin on a net of the network does to it
enum Load {
    /// Nothing that moves the voltage
    None,
    /// Something that could set it
    Unclear,
    Driver(Driver),
}

struct Branch {
    pins: (PinId, PinId),
    a: NetId,
    b: NetId,
    ohms: f64,
}

/// The resistor network around a gate
#[derive(Default)]
struct Network {
    nets: Vec<NetId>,
    branches: Vec<Branch>,
    drivers: Vec<Driver>,
    /// Nets with something on them that could set their voltage
    unclear: BTreeSet<NetId>,
    /// The zeners between gate and source
    zeners: BTreeSet<PartId>,
    /// Whether another diode or TVS sits between gate and source: what it limits the voltage to is not known
    other_clamp: bool,
}

/// The gate voltage in one state
enum State {
    Known(f64, f64),
    /// Nothing sets it
    Floating,
    Unknown,
    /// Two drivers against each other, or a voltage a driver's pin does not let its net have
    Impossible,
}

/// The fitted MOSFETs with the voltages of their gates. Left out are a P-channel one whose gate only resistors hold
/// (the reverse-polarity switch at a power input, `PIN-17`'s), a gate whose network is too large or refers to
/// grounds that are not joined, and one with a
/// gate zener of unknown voltage or another diode between gate and source.
pub(crate) fn gate_drives(cx: &Ctx) -> Vec<GateDrive> {
    let mut seen = BTreeSet::new();
    cx.conduction()
        .edges
        .iter()
        .filter_map(|e| fet(cx, e))
        .filter(|f| seen.insert((f.part, f.gate, f.source)))
        .filter_map(|f| gate_drive(cx, &f))
        .collect()
}

/// The MOSFET of a channel; its body diode tells N from P
pub(crate) fn fet(cx: &Ctx, e: &Edge) -> Option<Fet> {
    let Element::Transistor {
        control: Some(gate),
    } = e.element
    else {
        return None;
    };
    if !cx.classes().get(e.part).is_mosfet() {
        return None;
    }
    let (drain, source) = (e.a, e.b);
    let channel = cx
        .conduction()
        .edges_at(drain)
        .filter(|o| o.part == e.part && o.element == Element::BodyDiode)
        .find_map(|o| {
            if (o.a, o.b) == (source, drain) {
                Some(Channel::N)
            } else if (o.a, o.b) == (drain, source) {
                Some(Channel::P)
            } else {
                None
            }
        })?;
    Some(Fet {
        part: e.part,
        channel,
        gate,
        drain,
        source,
    })
}

fn gate_drive(cx: &Ctx, fet: &Fet) -> Option<GateDrive> {
    let network = Network::around(cx, fet)?;
    if network.drivers.is_empty() && fet.channel == Channel::P {
        return None;
    }
    let mut rails = network.power_nets(cx);
    rails.extend([fet.gate, fet.source].iter().filter(|n| on_power(cx, **n)));
    let grounds: BTreeSet<NetId> = rails
        .iter()
        .filter(|n| cx.power().is_ground(**n))
        .map(|n| ground_key(cx, *n))
        .collect();
    if grounds.len() > 1 || network.zeners.len() > 1 || network.other_clamp {
        return None;
    }
    let clamp = match network.zeners.first() {
        None => None,
        Some(zener) => {
            let rating = rating(cx, *zener).filter(|r| r.kind == ClampKind::Zener)?;
            Some(Clamp {
                part: *zener,
                volts: rating.volts,
                source: rating.source,
            })
        }
    };
    let mut levels = Vec::new();
    let mut complete = true;
    for state in choices(&network.drivers) {
        match network.state(cx, fet.gate, &state) {
            State::Known(low, high) => levels.push((low, high)),
            State::Unknown => complete = false,
            State::Floating | State::Impossible => {}
        }
    }
    rails.retain(|n| !cx.power().is_ground(*n));
    Some(GateDrive {
        part: fet.part,
        channel: fet.channel,
        gate: fet.gate,
        drain: fet.drain,
        source: fet.source,
        drivers: network.drivers.iter().map(|d| d.pin).collect(),
        levels,
        complete,
        clamp,
        rails,
    })
}

/// Every combination of the drivers' levels
fn choices(drivers: &[Driver]) -> Vec<Vec<Level>> {
    let mut all = vec![Vec::new()];
    for driver in drivers {
        all = all
            .iter()
            .flat_map(|chosen| {
                driver.levels.iter().map(move |level| {
                    let mut next: Vec<Level> = chosen.clone();
                    next.push(*level);
                    next
                })
            })
            .collect();
    }
    all
}

fn on_power(cx: &Ctx, net: NetId) -> bool {
    cx.power().is_power_net(net)
}

/// The voltage range of a rail; 0 for a ground, `None` for a rail without a voltage and for any other net
pub(crate) fn volts(cx: &Ctx, net: NetId) -> Option<Span> {
    if cx.power().is_ground(net) {
        return Some(Span {
            min: 0.0,
            nominal: 0.0,
            max: 0.0,
        });
    }
    cx.power_tree().voltage(net).map(|f| f.value.0)
}

/// One name for all grounds joined at DC
fn ground_key(cx: &Ctx, net: NetId) -> NetId {
    cx.power()
        .ground_group(net)
        .and_then(|g| g.grounds.first().copied())
        .unwrap_or(net)
}

impl Network {
    /// The nets a gate reaches through resistors, up to rails and grounds; `None` when they are too many
    fn around(cx: &Ctx, fet: &Fet) -> Option<Network> {
        let mut network = Network::default();
        if on_power(cx, fet.gate) {
            return Some(network);
        }
        network.nets.push(fet.gate);
        let mut next = 0;
        while let Some(&net) = network.nets.get(next) {
            next += 1;
            for edge in cx.conduction().edges_at(net) {
                network.add_edge(cx, fet, net, edge);
            }
            for pin in net_pins(cx.board(), net) {
                match pin_load(cx, net, pin) {
                    Load::None => {}
                    Load::Unclear => {
                        network.unclear.insert(net);
                    }
                    Load::Driver(driver) => network.drivers.push(driver),
                }
            }
            if network.nets.len() > NETS_MAX || network.drivers.len() > DRIVERS_MAX {
                return None;
            }
        }
        Some(network)
    }

    /// Adds what a channel at `net` does to the network
    fn add_edge(&mut self, cx: &Ctx, fet: &Fet, net: NetId, edge: &Edge) {
        let far = edge.far(net);
        match edge.element {
            Element::Resistor(Some(ohms)) => self.join(cx, fet, edge, far, ohms),
            Element::Short | Element::Fuse | Element::Ferrite | Element::Inductor => {
                self.join(cx, fet, edge, far, 0.0);
            }
            // Another transistor that ties the net to a rail or ground, its drain or collector on the net
            Element::Transistor { .. } => {
                let own = edge.part == fet.part && (edge.a, edge.b) == (fet.drain, fet.source);
                if net == edge.a && on_power(cx, far) && !own {
                    self.tie(edge, net, far);
                } else {
                    self.unclear.insert(net);
                }
            }
            Element::Switch if on_power(cx, far) => self.tie(edge, net, far),
            Element::Zener if !is_tvs(cx, edge.part) && limits_gate(fet, edge) => {
                self.zeners.insert(edge.part);
            }
            Element::Clamp | Element::Zener | Element::Diode
                if same_pair(edge, fet.gate, fet.source) =>
            {
                self.other_clamp = true;
            }
            // A TVS stays off at the voltages of the net it protects
            Element::Clamp | Element::Zener | Element::Diode if is_tvs(cx, edge.part) => {}
            // A diode over a gate resistor makes one edge faster and moves no level
            Element::Diode if beside_resistor(cx, edge) => {}
            Element::Capacitor(_) | Element::BodyDiode => {}
            Element::Resistor(None)
            | Element::Switch
            | Element::Zener
            | Element::Clamp
            | Element::Diode
            | Element::PassGate
            | Element::Buffered
            | Element::Isolated
            | Element::Coupled => {
                self.unclear.insert(net);
            }
        }
    }

    fn join(&mut self, cx: &Ctx, fet: &Fet, edge: &Edge, far: NetId, ohms: f64) {
        // A resistor to a source on no rail only brings the gate closer to it
        if far == fet.source && !on_power(cx, far) {
            return;
        }
        if self.branches.iter().any(|b| b.pins == edge.pins) {
            return;
        }
        self.branches.push(Branch {
            pins: edge.pins,
            a: edge.a,
            b: edge.b,
            ohms: ohms.max(JOINT_OHMS),
        });
        if !on_power(cx, far) && !self.nets.contains(&far) {
            self.nets.push(far);
        }
    }

    fn tie(&mut self, edge: &Edge, net: NetId, far: NetId) {
        self.drivers.push(Driver {
            net,
            pin: edge.pin_at(net),
            levels: vec![Level::At(far), Level::Released],
            stands: Stands::Any,
        });
    }

    /// The rails and grounds that set voltages in it
    fn power_nets(&self, cx: &Ctx) -> BTreeSet<NetId> {
        let ends = self.branches.iter().flat_map(|b| [b.a, b.b]);
        let levels = self.drivers.iter().flat_map(|d| &d.levels);
        ends.chain(levels.filter_map(|l| match l {
            Level::At(net) => Some(*net),
            Level::Unsaid | Level::Released => None,
        }))
        .filter(|n| on_power(cx, *n))
        .collect()
    }

    /// The gate voltage with each driver at its level
    fn state(&self, cx: &Ctx, gate: NetId, levels: &[Level]) -> State {
        if on_power(cx, gate) {
            return volts(cx, gate).map_or(State::Unknown, |v| State::Known(v.min, v.max));
        }
        let mut held: BTreeMap<NetId, Level> = BTreeMap::new();
        for (driver, level) in self.drivers.iter().zip(levels) {
            if *level == Level::Released {
                continue;
            }
            let before = held.insert(driver.net, *level);
            if before.is_some_and(|b| b != *level) {
                return State::Impossible;
            }
        }
        let Some((free, fixed)) = self.around_gate(cx, gate, &held) else {
            return State::Unknown;
        };
        if fixed.is_empty() {
            return State::Floating;
        }
        let low = self.solve(&free, &fixed, |v| v.min);
        let high = self.solve(&free, &fixed, |v| v.max);
        let (Some(low), Some(high)) = (low, high) else {
            return State::Unknown;
        };
        if let Some(state) = self.not_stood(levels, &high) {
            return state;
        }
        match (low.get(&gate), high.get(&gate)) {
            (Some(low), Some(high)) => State::Known(*low, *high),
            _ => State::Unknown,
        }
    }

    /// The nets that move with the gate, and the nets with a fixed voltage around them: those a driver holds and the
    /// rails. `None` when one of them has a voltage that is not known.
    fn around_gate(
        &self,
        cx: &Ctx,
        gate: NetId,
        held: &BTreeMap<NetId, Level>,
    ) -> Option<(Vec<NetId>, BTreeMap<NetId, Span>)> {
        let mut free = vec![gate];
        let mut fixed: BTreeMap<NetId, Span> = BTreeMap::new();
        let mut next = 0;
        while let Some(&net) = free.get(next) {
            next += 1;
            if let Some(level) = held.get(&net) {
                let Level::At(rail) = level else {
                    return None;
                };
                fixed.insert(net, volts(cx, *rail)?);
                continue;
            }
            if self.unclear.contains(&net) {
                return None;
            }
            for branch in self.branches.iter().filter(|b| b.a == net || b.b == net) {
                let far = if branch.a == net { branch.b } else { branch.a };
                if on_power(cx, far) {
                    fixed.insert(far, volts(cx, far)?);
                } else if !free.contains(&far) {
                    free.push(far);
                }
            }
        }
        free.retain(|n| !fixed.contains_key(n));
        Some((free, fixed))
    }

    /// What a state is instead when a released pin does not stand the voltage of its net, or may not
    fn not_stood(&self, levels: &[Level], volts: &BTreeMap<NetId, f64>) -> Option<State> {
        self.drivers
            .iter()
            .zip(levels)
            .filter(|(_, level)| **level == Level::Released)
            .find_map(|(driver, _)| {
                let v = *volts.get(&driver.net)?;
                match driver.stands {
                    Stands::UpTo(max) if v > max + SAME_VOLTS => Some(State::Impossible),
                    Stands::Supply(supply) if supply.is_none_or(|s| v > s + SAME_VOLTS) => {
                        Some(State::Unknown)
                    }
                    Stands::Any | Stands::UpTo(_) | Stands::Supply(_) => None,
                }
            })
    }

    /// The voltage of every net, the fixed ones at `corner` of their range
    fn solve(
        &self,
        free: &[NetId],
        fixed: &BTreeMap<NetId, Span>,
        corner: impl Fn(&Span) -> f64,
    ) -> Option<BTreeMap<NetId, f64>> {
        let mut out: BTreeMap<NetId, f64> = fixed.iter().map(|(n, v)| (*n, corner(v))).collect();
        let index: BTreeMap<NetId, usize> = free.iter().enumerate().map(|(i, n)| (*n, i)).collect();
        // Kirchhoff's current law at each free net: conductances, then the current from the fixed nets
        let width = free.len() + 1;
        let mut rows = vec![vec![0.0; width]; free.len()];
        for branch in &self.branches {
            for (near, far) in [(branch.a, branch.b), (branch.b, branch.a)] {
                let Some(row) = index.get(&near) else {
                    continue;
                };
                let conductance = 1.0 / branch.ohms;
                rows[*row][*row] += conductance;
                if let Some(column) = index.get(&far) {
                    rows[*row][*column] -= conductance;
                } else {
                    rows[*row][width - 1] += conductance * out.get(&far)?;
                }
            }
        }
        out.extend(free.iter().copied().zip(eliminate(rows)?));
        Some(out)
    }
}

/// Solves linear equations whose diagonal is the largest of each row, the right side in the last column
pub(crate) fn eliminate(mut rows: Vec<Vec<f64>>) -> Option<Vec<f64>> {
    for i in 0..rows.len() {
        let pivot = rows[i].clone();
        if pivot[i] <= f64::EPSILON {
            return None;
        }
        for (r, row) in rows.iter_mut().enumerate() {
            if r != i {
                let factor = row[i] / pivot[i];
                for (cell, p) in row.iter_mut().zip(&pivot) {
                    *cell -= factor * p;
                }
            }
        }
    }
    let solution = rows
        .iter()
        .enumerate()
        .filter_map(|(i, row)| Some(row.last()? / row[i]))
        .collect();
    Some(solution)
}

/// Whether a zener limits the gate-source voltage that turns the transistor on
fn limits_gate(fet: &Fet, edge: &Edge) -> bool {
    match fet.channel {
        Channel::N => (edge.a, edge.b) == (fet.source, fet.gate),
        Channel::P => (edge.a, edge.b) == (fet.gate, fet.source),
    }
}

fn is_tvs(cx: &Ctx, part: PartId) -> bool {
    matches!(
        cx.classes().get(part),
        PartClass::Diode {
            kind: Some(DiodeKind::Tvs { .. })
        }
    )
}

/// Whether a channel joins these two nets, either way round
fn same_pair(edge: &Edge, a: NetId, b: NetId) -> bool {
    (edge.a, edge.b) == (a, b) || (edge.a, edge.b) == (b, a)
}

fn beside_resistor(cx: &Ctx, edge: &Edge) -> bool {
    cx.conduction()
        .edges_at(edge.a)
        .any(|o| matches!(o.element, Element::Resistor(Some(_))) && same_pair(o, edge.a, edge.b))
}

/// What a pin does to its net, apart from the channels [`Network::add_edge`] reads
fn pin_load(cx: &Ctx, net: NetId, pin: PinId) -> Load {
    let part = cx.board().pin(pin).part;
    let class = cx.classes().get(part);
    if !cx.fitted(part) || class.is_capacitor() || class == PartClass::TestPoint {
        return Load::None;
    }
    if cx.conduction().edges_at(net).any(|e| e.part == part) {
        return Load::None;
    }
    if class.is_mosfet() && cx.pins().what(pin) == Some(PinUse::Gate) {
        return Load::None;
    }
    if !class.is_ic() {
        return Load::Unclear;
    }
    logic_pin(cx, net, pin, part)
}

/// What a pin of an IC does to its net: an input nothing, a digital output its levels
fn logic_pin(cx: &Ctx, net: NetId, pin: PinId, part: PartId) -> Load {
    let Some(model) = cx.pins().get(pin) else {
        return Load::Unclear;
    };
    let drive = match model.drive.as_ref().map(|d| d.value) {
        None => return Load::Unclear,
        Some(Drive::Input) => return Load::None,
        Some(drive) => drive,
    };
    let digital = matches!(
        model.what.as_ref().map(|w| w.value),
        Some(PinUse::Gpio | PinUse::Data | PinUse::PowerGood | PinUse::Interrupt)
    );
    // A gate driver with a bootstrap supply drives a gate above the supply its pins name
    let boosted = cx
        .pins()
        .of_part(cx.view(), part, |u| u == PinUse::Bootstrap)
        .next()
        .is_some();
    if !digital || boosted {
        return Load::Unclear;
    }
    let supply = model.supply.as_ref().map(|s| s.value);
    let supply_volts = supply.and_then(|s| volts(cx, s)).map(|v| v.max);
    let high = supply
        .filter(|s| on_power(cx, *s))
        .map_or(Level::Unsaid, Level::At);
    let low = own_ground(cx, part).map_or(Level::Unsaid, Level::At);
    let levels = match drive {
        Drive::PushPull => vec![high, low],
        Drive::OpenDrain => vec![low, Level::Released],
        Drive::OpenSource => vec![high, Level::Released],
        Drive::Input | Drive::Tristate | Drive::Bidirectional => vec![high, low, Level::Released],
    };
    let stands = match (model.highest_volts(supply_volts), drive) {
        (Some(max), _) => Stands::UpTo(max.value),
        (None, Drive::OpenDrain) => Stands::Any,
        (None, _) => Stands::Supply(supply_volts),
    };
    Load::Driver(Driver {
        net,
        pin,
        levels,
        stands,
    })
}

/// The ground of a part; `None` for one whose ground pins sit on grounds that are not joined
fn own_ground(cx: &Ctx, part: PartId) -> Option<NetId> {
    let mut grounds = cx
        .pins()
        .of_part(cx.view(), part, |u| u == PinUse::Ground)
        .filter_map(|p| cx.board().pin(p).net)
        .filter(|n| cx.power().is_ground(*n));
    let first = grounds.next()?;
    grounds
        .all(|n| ground_key(cx, n) == ground_key(cx, first))
        .then_some(first)
}

impl GateDrive {
    /// The gate-source voltages over the known states; `None` when the source sits on no rail or ground with a
    /// voltage, or no state is known
    pub fn vgs(&self, cx: &Ctx) -> Option<Vgs> {
        let source = volts(cx, self.source)?;
        let limit = self.clamp.as_ref().map_or(f64::INFINITY, |c| c.volts);
        let sign = match self.channel {
            Channel::N => 1.0,
            Channel::P => -1.0,
        };
        self.levels
            .iter()
            .map(|(low, high)| {
                let at_low = (sign * (low - source.min)).min(limit);
                let at_high = (sign * (high - source.max)).min(limit);
                Vgs {
                    on: at_low,
                    off: at_high,
                    peak: at_high.abs(),
                }
            })
            .reduce(|a, b| Vgs {
                on: a.on.max(b.on),
                off: a.off.min(b.off),
                peak: a.peak.max(b.peak),
            })
    }

    /// An N-channel transistor between a rail and a load whose gate never gets far enough above the rail to turn it
    /// fully on: the highest gate voltage and the rail with its lowest voltage. Without a threshold in the part
    /// data a gate above the rail counts as enough.
    pub fn starved_high_side(&self, cx: &Ctx) -> Option<(f64, NetId, f64)> {
        let power = cx.power();
        if self.channel != Channel::N
            || !self.complete
            || self.drivers.is_empty()
            || !power.is_rail(self.drain)
            || power.is_ground(self.source)
            || !self.feeds_a_load(cx)
        {
            return None;
        }
        let drain = volts(cx, self.drain)?;
        // Between two rails the lower one is what the gate has to be above
        let (rail, lowest) = match volts(cx, self.source) {
            Some(source) if source.min < drain.min => (self.source, source.min),
            _ => (self.drain, drain.min),
        };
        let gate = self.levels.iter().map(|(low, _)| *low).reduce(f64::max)?;
        let threshold = rated(cx, self.part, "vgs_th")
            .and_then(|r| r.figure.max)
            .unwrap_or(0.0);
        (lowest > 0.0 && gate <= lowest + threshold).then_some((gate, rail, lowest))
    }

    /// Whether the source has more on it than resistors and capacitors (a discharge path or a current source)
    fn feeds_a_load(&self, cx: &Ctx) -> bool {
        net_pins(cx.board(), self.source)
            .map(|p| cx.board().pin(p).part)
            .filter(|p| *p != self.part && cx.fitted(*p))
            .any(|p| {
                let class = cx.classes().get(p);
                !class.is_resistor() && !class.is_capacitor() && class != PartClass::TestPoint
            })
    }

    /// `U1.3 (PA0)`: what drives the gate, for messages; `resistors` when no driver does
    pub fn driven_by(&self, cx: &Ctx) -> String {
        if self.drivers.is_empty() {
            "resistors".to_owned()
        } else {
            pin_list(cx, &self.drivers)
        }
    }

    /// Starts a finding on the transistor with its subjects, drivers and the facts the voltages rest on
    pub fn subjects<'c, 'a>(&self, cx: &Ctx, f: FindingBuilder<'c, 'a>) -> FindingBuilder<'c, 'a> {
        let b = cx.board();
        let name = &b.part(self.part).designator;
        let class = cx.classes().fact(self.part);
        let mut f = f
            .part(self.part)
            .net(self.gate)
            .related_nets([self.source, self.drain])
            .related_pins(self.drivers.iter().copied())
            .fact(
                format!("{name} type"),
                class.value.describe(),
                class.source.clone(),
            );
        for rail in &self.rails {
            if let Some(v) = cx.power_tree().voltage(*rail) {
                f = f.fact(
                    format!("{} voltage", b.net(*rail).name),
                    range(&v.value.0),
                    v.source.clone(),
                );
            }
        }
        if let Some(clamp) = &self.clamp {
            f = f.related_parts([clamp.part]).fact(
                format!("{} zener voltage", b.part(clamp.part).designator),
                format_si(clamp.volts, Unit::Volt),
                clamp.source.clone(),
            );
        }
        f
    }
}

/// `3.3 V`, `5 V to 20 V`
fn range(v: &Span) -> String {
    if v.max - v.min < SAME_VOLTS {
        format_si(v.nominal, Unit::Volt)
    } else {
        format!(
            "{} to {}",
            format_si(v.min, Unit::Volt),
            format_si(v.max, Unit::Volt)
        )
    }
}

/// A figure of the part database with its source
pub(crate) struct Rated<'c> {
    pub figure: &'c Figure,
    source: Provenance,
}

pub(crate) fn rated<'c>(cx: &'c Ctx, part: PartId, key: &str) -> Option<Rated<'c>> {
    let entry = cx.part_data().get(part)?;
    Some(Rated {
        figure: entry.data.figures.get(key)?,
        source: Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        },
    })
}

impl Rated<'_> {
    /// Adds the value a verdict rests on, with its place in the datasheet, as a fact and an input
    pub fn fact<'c, 'a>(
        &self,
        f: FindingBuilder<'c, 'a>,
        name: &str,
        volts: f64,
    ) -> FindingBuilder<'c, 'a> {
        let value = format_si(volts, Unit::Volt);
        f.fact(
            name,
            format!("{value} ({})", self.figure.doc),
            self.source.clone(),
        )
        .input(name, value)
    }
}
