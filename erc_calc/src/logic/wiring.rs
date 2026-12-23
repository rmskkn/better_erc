//! How the nets connect the gates: which nets are one, and what gives each its level.

use super::Level;
use super::parts::{Gate, net_of};
use crate::circuit::Circuit;
use erc_analysis::access::is_series;
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_analysis::pull::{Pull, SERIES_FRACTION_MAX, pulls};
use erc_model::class::DiodeKind;
use erc_model::part_data::PullSide;
use erc_model::{EcadPinType, NetId, NetKind, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// Of two resistors into a net, the one this many times smaller sets its level
const DOMINANT_RATIO: f64 = 10.0;
/// How far from a rail, as a part of the supply, a level still counts: a driven net in front of the largest series
/// resistor that `erc_analysis::pull` lets a pull hold through
const LEVEL_OFFSET_MAX: f64 = SERIES_FRACTION_MAX / (1.0 + SERIES_FRACTION_MAX);
/// The rounding of the arithmetic, as a part of the supply
const ROUNDING: f64 = 1e-9;

/// A two-pin part from one net to another that a signal passes
struct Series {
    part: PartId,
    far: NetId,
    ohms: Option<f64>,
}

fn series(cx: &Circuit, net: NetId) -> Vec<Series> {
    let board = cx.board();
    let mut out = Vec::new();
    for pin in net_pins(board, net) {
        let part = board.pin(pin).part;
        if !is_series(cx.view, cx.classes, part) || is_open_jumper(cx, part) {
            continue;
        }
        let ohms = match cx.classes.get(part).is_dc_tie() {
            true => Some(0.0),
            false => cx.values.get(part).value,
        };
        let ends = board.part(part).pins.iter().filter(|p| **p != pin);
        let far = ends
            .filter_map(|p| board.pin(*p).net)
            .find(|far| *far != net);
        out.extend(far.map(|far| Series { part, far, ohms }));
    }
    out
}

/// Whether nothing says that a jumper is closed: the conduction graph has a switch for it, not a short
fn is_open_jumper(cx: &Circuit, part: PartId) -> bool {
    let is_closed = || {
        let pins = cx.board().part(part).pins.iter();
        let nets = pins.filter_map(|pin| cx.board().pin(*pin).net);
        let mut edges = nets.flat_map(|net| cx.conduction.edges_at(net));
        edges.any(|edge| edge.part == part && edge.element == Element::Short)
    };
    cx.classes.get(part) == PartClass::Jumper && !is_closed()
}

/// The resistors from a net to the supplies, as conductances in siemens
#[derive(Clone, Copy, Debug, Default)]
struct Strength {
    up: f64,
    down: f64,
    /// To a rail without a supply, which may be at any level
    unsure: f64,
    /// A resistor on the net has no value that reads
    is_unread: bool,
}

impl Strength {
    fn is_none(self) -> bool {
        !self.is_unread && self.up + self.down + self.unsure == 0.0
    }

    /// The level that the resistors give a net against a signal behind `ohms`; `None` when the signal passes
    fn against(self, ohms: f64) -> Option<Level> {
        if self.is_none() {
            return None;
        }
        if self.is_unread || !ohms.is_finite() {
            return Some(Level::Unknown);
        }
        let series = 1.0 / ohms;
        let all = self.up + self.down + self.unsure + series;
        let is_low = |siemens: f64| siemens / all <= LEVEL_OFFSET_MAX + ROUNDING;
        let is_high = |siemens: f64| siemens / all >= 1.0 - LEVEL_OFFSET_MAX - ROUNDING;
        if is_low(self.up + self.unsure) && is_high(self.up + series) {
            None
        } else if is_high(self.up) {
            Some(Level::High)
        } else if is_low(self.up + self.unsure + series) {
            Some(Level::Low)
        } else {
            Some(Level::Unknown)
        }
    }
}

/// What holds a net while every output on it is open
struct Rest {
    level: Level,
    /// The resistors that do
    parts: BTreeSet<PartId>,
    strength: Strength,
    /// Why the level is not known, where it is not that the pulls go both ways
    doubt: Option<String>,
}

/// Nets that 0 Ω links, beads and jumpers make one
pub(super) struct Tied {
    pub(super) nets: BTreeSet<NetId>,
    pub(super) parts: BTreeSet<PartId>,
    /// The rails and grounds they are tied to
    power: BTreeSet<NetId>,
}

impl Tied {
    fn of(cx: &Circuit, net: NetId) -> Tied {
        let mut tied = Tied {
            nets: BTreeSet::from([net]),
            parts: BTreeSet::new(),
            power: BTreeSet::new(),
        };
        if cx.power.is_power_net(net) {
            tied.power.insert(net);
            return tied;
        }
        let mut open = vec![net];
        while let Some(at) = open.pop() {
            for link in series(cx, at) {
                if link.ohms != Some(0.0) {
                    continue;
                }
                tied.parts.insert(link.part);
                if cx.power.is_power_net(link.far) {
                    tied.power.insert(link.far);
                } else if tied.nets.insert(link.far) {
                    open.push(link.far);
                }
            }
        }
        tied
    }

    /// The net that stands for all of them in [`Wiring`]
    fn root(&self) -> NetId {
        *self.nets.first().expect("a net is tied to itself")
    }
}

/// What gives a net its level
pub(super) enum Source {
    /// The gates by their place in [`Wiring::gates`]
    Gates(Vec<usize>),
    /// Always the same, with the reason as a sentence
    Fixed(Level, String),
    /// Another net through a resistor
    Through(PartId, NetId),
    /// Something else on the board or outside: an input of the truth table
    Free,
}

pub(super) struct Node {
    pub(super) tied: Tied,
    /// The name a person gave, where there is one
    pub(super) name: NetId,
    pub(super) source: Source,
    /// The level with every output on it open
    pub(super) rest: Level,
    /// The resistors that make `rest`, or the fixed level
    pub(super) pulls: BTreeSet<PartId>,
    strength: Strength,
    /// Why `rest` is not known, where it is not that the pulls go both ways
    doubt: Option<String>,
    /// Whether something other than the gates is on it
    pub(super) is_used: bool,
    pub(super) notes: Vec<String>,
}

/// The gates and the nets on their pins, by [`Tied::root`]
pub(super) struct Wiring<'a> {
    pub(super) cx: &'a Circuit<'a>,
    pub(super) gates: Vec<Gate>,
    /// The gates' pins that are not open
    pub(super) pins: BTreeMap<PinId, NetId>,
    pub(super) nodes: BTreeMap<NetId, Node>,
}

impl<'a> Wiring<'a> {
    pub(super) fn of(cx: &'a Circuit<'a>, gates: Vec<Gate>) -> Wiring<'a> {
        let mut wiring = Wiring {
            cx,
            gates,
            pins: BTreeMap::new(),
            nodes: BTreeMap::new(),
        };
        let mut drivers: BTreeMap<NetId, Vec<usize>> = BTreeMap::new();
        for (at, gate) in wiring.gates.iter().enumerate() {
            for pin in gate.inputs.iter().chain([&gate.output]) {
                if let Some(net) = net_of(cx, *pin) {
                    wiring.pins.insert(*pin, Tied::of(cx, net).root());
                }
            }
            if let Some(root) = wiring.pins.get(&gate.output) {
                drivers.entry(*root).or_default().push(at);
            }
        }
        let mut open: Vec<NetId> = wiring.pins.values().copied().collect();
        while let Some(root) = open.pop() {
            if wiring.nodes.contains_key(&root) {
                continue;
            }
            let node = wiring.node(root, &drivers);
            if let Source::Through(_, far) = node.source {
                open.push(far);
            }
            wiring.nodes.insert(root, node);
        }
        wiring.cut_rings();
        wiring
    }

    /// Two nets with nothing but a resistor between them would each take the other's level: one becomes an input
    fn cut_rings(&mut self) {
        let roots: Vec<NetId> = self.nodes.keys().copied().collect();
        for root in roots {
            let mut seen = BTreeSet::new();
            let mut at = root;
            while let Source::Through(_, far) = self.nodes[&at].source {
                if !seen.insert(at) {
                    break;
                }
                at = far;
            }
            if at == root
                && !seen.is_empty()
                && let Some(node) = self.nodes.get_mut(&root)
            {
                node.source = Source::Free;
            }
        }
    }

    fn node(&self, root: NetId, drivers: &BTreeMap<NetId, Vec<usize>>) -> Node {
        let cx = self.cx;
        let tied = Tied::of(cx, root);
        let is_named = |net: &&NetId| cx.board().net(**net).kind == NetKind::Named;
        let name = tied.nets.iter().find(is_named).copied().unwrap_or(root);
        let rest = self.rest(&tied);
        let others = self.others(&tied);
        let mut node = Node {
            name,
            source: Source::Free,
            rest: rest.level,
            pulls: rest.parts,
            strength: rest.strength,
            doubt: rest.doubt,
            is_used: !others.is_empty(),
            notes: self.open_jumpers(&tied),
            tied,
        };
        if let Some(fixed) = self.by_power(&node.tied, drivers.contains_key(&root)) {
            node.source = fixed;
            node.pulls.clear();
            return node;
        }
        let givers: Vec<PinId> = others
            .iter()
            .copied()
            .filter(|p| !self.only_reads(*p))
            .collect();
        if let Some(gates) = drivers.get(&root) {
            node.source = Source::Gates(gates.clone());
            let rivals = givers.iter().filter(|p| self.is_output(**p));
            node.notes.extend(rivals.map(|pin| {
                format!(
                    "{} drives {} too. The table counts only the gates.",
                    cx.pin_name(*pin),
                    cx.net_name(name)
                )
            }));
            return node;
        }
        self.without_gate(root, &mut node, &givers, drivers);
        node
    }

    /// A net tied to a rail or a ground
    fn by_power(&self, tied: &Tied, is_driven: bool) -> Option<Source> {
        let cx = self.cx;
        let name = cx.net_name(tied.root());
        let first = *tied.power.first()?;
        let rail = cx.net_name(first);
        let grounds = tied
            .power
            .iter()
            .filter(|n| cx.power.is_ground(**n))
            .count();
        let (level, why) = if grounds > 0 && grounds < tied.power.len() {
            let why = format!("{name} is tied to a rail and to a ground.");
            (Level::Unknown, why)
        } else if grounds > 0 {
            (
                Level::Low,
                format!("{name} is always 0: it is on the ground {rail}."),
            )
        } else if is_driven {
            // A gate may feed what counts as a rail
            return None;
        } else if let Some(state) = cx.state.filter(|state| state.is_off(first)) {
            let state = &state.name;
            (
                Level::Unknown,
                format!("{rail} has no supply in the power state `{state}`."),
            )
        } else {
            (
                Level::High,
                format!("{name} is always 1: it is on the rail {rail}."),
            )
        };
        Some(Source::Fixed(level, why))
    }

    /// The source of a net that no gate drives itself: a resistor from another net, a pull with nothing against it, or
    /// something outside the gates
    fn without_gate(
        &self,
        root: NetId,
        node: &mut Node,
        givers: &[PinId],
        drivers: &BTreeMap<NetId, Vec<usize>>,
    ) {
        let cx = self.cx;
        let name = cx.net_name(node.name);
        let is_driven = givers.iter().any(|pin| {
            let part = cx.board().pin(*pin).part;
            self.is_output(*pin) || cx.classes.get(part).is_connector()
        });
        if is_driven {
            return;
        }
        match self.feeder(&node.tied) {
            Feeder::One(part, far, ohms) => {
                let feeders = drivers.get(&far);
                // A resistor from a gate's output back to its own input, as for hysteresis, is not what drives a net
                // that something else drives
                let is_own = feeders.into_iter().flatten().any(|gate| {
                    let inputs = &self.gates[*gate].inputs;
                    inputs.iter().any(|pin| self.pins.get(pin) == Some(&root))
                });
                if givers.is_empty() || (feeders.is_some() && !is_own) {
                    node.source = match node.strength.against(ohms) {
                        None => Source::Through(part, far),
                        Some(level) => Source::Fixed(level, self.divided(node, part, level)),
                    };
                    if matches!(node.source, Source::Fixed(..)) {
                        node.pulls.insert(part);
                    }
                    return;
                }
            }
            Feeder::Mixed(parts) => {
                node.notes.push(format!(
                    "{} together set the level of {name}, so it counts as an input.",
                    parts.join(" and ")
                ));
                return;
            }
            Feeder::None => {}
        }
        if !givers.is_empty() {
            return;
        }
        let pulls: Vec<&str> = node.pulls.iter().map(|p| cx.part_name(*p)).collect();
        let pulls = pulls.join(", ");
        let why = |bit: u8| match pulls.is_empty() {
            true => format!("{name} is always {bit}: only a pull inside a part is on it."),
            false => format!("{name} is always {bit}: nothing but {pulls} sets it."),
        };
        match node.rest {
            Level::High => node.source = Source::Fixed(Level::High, why(1)),
            Level::Low => node.source = Source::Fixed(Level::Low, why(0)),
            Level::Unknown => node.source = Source::Fixed(Level::Unknown, self.both_ways(node)),
            Level::Open | Level::Clash => {
                node.notes.push(format!(
                    "Nothing on the board drives {name}, so it counts as an input."
                ));
            }
        }
    }

    /// Why the signal behind a resistor does not decide the level of a net
    fn divided(&self, node: &Node, series: PartId, level: Level) -> String {
        let cx = self.cx;
        let (name, series) = (cx.net_name(node.name), cx.part_name(series));
        let pulls: Vec<&str> = node.pulls.iter().map(|p| cx.part_name(*p)).collect();
        let pulls = pulls.join(", ");
        match (level.bit(), &node.doubt) {
            (Some(bit), _) => format!(
                "{name} is always {}: {pulls} outweighs the signal through {series}.",
                u8::from(bit)
            ),
            (None, Some(doubt)) => doubt.clone(),
            (None, None) => format!(
                "{series} and {pulls} divide the signal to {name}: it does not reach both levels for sure."
            ),
        }
    }

    /// Notes on the jumpers that would join these nets to others
    fn open_jumpers(&self, tied: &Tied) -> Vec<String> {
        let cx = self.cx;
        let pins = tied.nets.iter().flat_map(|net| net_pins(cx.board(), *net));
        let parts: BTreeSet<PartId> = pins.map(|pin| cx.board().pin(pin).part).collect();
        let is_open = |part: &PartId| cx.view.fitted(*part) && is_open_jumper(cx, *part);
        let open = parts.into_iter().filter(is_open);
        open.map(|part| {
            format!(
                "{} counts as open: its symbol does not say that it is closed.",
                cx.part_name(part)
            )
        })
        .collect()
    }

    pub(super) fn both_ways(&self, node: &Node) -> String {
        if let Some(doubt) = &node.doubt {
            return doubt.clone();
        }
        let parts: Vec<&str> = node.pulls.iter().map(|p| self.cx.part_name(*p)).collect();
        format!(
            "No single level holds {} while nothing drives it: {} pull it.",
            self.cx.net_name(node.name),
            parts.join(" and ")
        )
    }

    /// The net that feeds these through a resistor
    fn feeder(&self, tied: &Tied) -> Feeder<'a> {
        let cx = self.cx;
        let mut far: BTreeMap<NetId, (f64, PartId)> = BTreeMap::new();
        for link in tied.nets.iter().flat_map(|net| series(cx, *net)) {
            if link.ohms == Some(0.0) || cx.power.is_power_net(link.far) {
                continue;
            }
            let end = Tied::of(cx, link.far);
            // A resistor to a tied rail is a pull, and one between two of these nets carries nothing
            if !end.power.is_empty() || tied.nets.contains(&link.far) {
                continue;
            }
            let ohms = link.ohms.unwrap_or(f64::INFINITY);
            let least = far.entry(end.root()).or_insert((ohms, link.part));
            if ohms < least.0 {
                *least = (ohms, link.part);
            }
        }
        let mut far: Vec<(f64, PartId, NetId)> =
            far.into_iter().map(|(net, (r, p))| (r, p, net)).collect();
        far.sort_by(|a, b| a.0.total_cmp(&b.0));
        match far.as_slice() {
            [] => Feeder::None,
            [(ohms, part, net)] => Feeder::One(*part, *net, *ohms),
            [(least, part, net), (next, ..), ..]
                if least.is_finite() && least * DOMINANT_RATIO <= *next =>
            {
                Feeder::One(*part, *net, *least)
            }
            several => Feeder::Mixed(several.iter().map(|(_, p, _)| cx.part_name(*p)).collect()),
        }
    }

    /// What holds the nets with every output on them open
    fn rest(&self, tied: &Tied) -> Rest {
        let cx = self.cx;
        let (mut is_up, mut is_down, mut is_switched) = (false, false, false);
        let mut parts = BTreeSet::new();
        let mut strength = Strength::default();
        let mut doubt = None;
        for net in &tied.nets {
            let mut found = pulls(cx.view, cx.classes, cx.values, cx.power, cx.feeds, *net);
            for list in [&mut found.up, &mut found.down, &mut found.switched] {
                list.retain(|pull| !pull.via.is_some_and(|via| is_open_jumper(cx, via)));
            }
            let mut add = |pull: &Pull, to: fn(&mut Strength) -> &mut f64| {
                // One behind a series part is on another net
                if pull.via.is_none() {
                    match cx.values.get(pull.part).value {
                        Some(ohms) => *to(&mut strength) += 1.0 / ohms,
                        None => strength.is_unread = true,
                    }
                }
            };
            for pull in &found.up {
                if let Some(state) = cx.state.filter(|state| state.is_off(pull.to)) {
                    add(pull, |s| &mut s.unsure);
                    doubt = Some(format!(
                        "{} pulls {} to {}, which has no supply in the power state `{}`.",
                        cx.part_name(pull.part),
                        cx.net_name(*net),
                        cx.net_name(pull.to),
                        state.name
                    ));
                } else {
                    add(pull, |s| &mut s.up);
                    is_up = true;
                }
            }
            for pull in &found.down {
                add(pull, |s| &mut s.down);
                is_down = true;
            }
            is_switched |= !found.switched.is_empty();
            parts.extend(found.parts());
        }
        if parts.is_empty() {
            let pins = tied.nets.iter().flat_map(|net| net_pins(cx.board(), *net));
            for pull in pins.filter_map(|pin| cx.pins.get(pin)?.pull.as_ref()) {
                is_up |= pull.value.side == PullSide::Up;
                is_down |= pull.value.side == PullSide::Down;
            }
        }
        let level = match (is_up, is_down, is_switched) {
            _ if doubt.is_some() => Level::Unknown,
            (true, false, _) => Level::High,
            (false, true, false) => Level::Low,
            (false, false, false) => Level::Open,
            _ => Level::Unknown,
        };
        Rest {
            level,
            parts,
            strength,
            doubt,
        }
    }

    /// The pins on the nets that are neither of the gates nor of a part that only passes, loads or clamps a signal
    fn others(&self, tied: &Tied) -> Vec<PinId> {
        let cx = self.cx;
        let gates: BTreeSet<PinId> = self.gate_pins().collect();
        let is_other = |pin: &PinId| {
            let part = cx.board().pin(*pin).part;
            let class = cx.classes.get(part);
            let is_quiet = class.is_resistor()
                || class.is_capacitor()
                || class.is_dc_tie()
                || class.is_mechanical()
                || matches!(
                    class,
                    PartClass::TestPoint
                        | PartClass::Diode {
                            kind: Some(DiodeKind::Tvs { .. })
                        }
                );
            cx.view.fitted(part) && !is_quiet && !gates.contains(pin)
        };
        let pins = tied.nets.iter().flat_map(|net| net_pins(cx.board(), *net));
        pins.filter(is_other).collect()
    }

    fn gate_pins(&self) -> impl Iterator<Item = PinId> + '_ {
        let pins = |gate: &Gate| [gate.inputs.clone(), vec![gate.output]].concat();
        self.gates.iter().flat_map(pins)
    }

    fn only_reads(&self, pin: PinId) -> bool {
        self.cx.pins.drive(pin) == Some(Drive::Input)
            || matches!(
                self.cx.board().pin(pin).etype.get(),
                Some(EcadPinType::Input | EcadPinType::PowerIn | EcadPinType::NoConnect)
            )
    }

    fn is_output(&self, pin: PinId) -> bool {
        use EcadPinType as T;
        matches!(
            self.cx.pins.drive(pin),
            Some(Drive::PushPull | Drive::OpenDrain | Drive::OpenSource | Drive::Tristate)
        ) || matches!(
            self.cx.board().pin(pin).etype.get(),
            Some(T::Output | T::TriState | T::OpenCollector | T::OpenEmitter)
        )
    }

    /// The net that sets the level of an input pin, behind the resistors in front of it; `None` for an open pin
    pub(super) fn read(&self, pin: PinId) -> Option<NetId> {
        let mut at = *self.pins.get(&pin)?;
        while let Source::Through(_, far) = self.nodes[&at].source {
            at = far;
        }
        Some(at)
    }

    /// The gates that drive a net itself
    pub(super) fn drivers(&self, root: NetId) -> &[usize] {
        match &self.nodes[&root].source {
            Source::Gates(gates) => gates,
            _ => &[],
        }
    }

    /// The gates that drive the inputs of one
    pub(super) fn before(&self, gate: usize) -> BTreeSet<usize> {
        let nets = self.gates[gate].inputs.iter().filter_map(|p| self.read(*p));
        nets.flat_map(|net| self.drivers(net).to_vec()).collect()
    }

    /// The gates and all that come before them
    pub(super) fn cone(&self, gates: impl IntoIterator<Item = usize>) -> BTreeSet<usize> {
        let mut open: Vec<usize> = gates.into_iter().collect();
        let mut seen = BTreeSet::new();
        while let Some(gate) = open.pop() {
            if seen.insert(gate) {
                open.extend(self.before(gate));
            }
        }
        seen
    }

    /// The gates in groups that share no signal but their inputs
    pub(super) fn groups(&self) -> Vec<Vec<usize>> {
        let mut group: Vec<usize> = (0..self.gates.len()).collect();
        let mut merge = |a: usize, b: usize| {
            let (from, to) = (group[a].max(group[b]), group[a].min(group[b]));
            for of in &mut group {
                if *of == from {
                    *of = to;
                }
            }
        };
        for gate in 0..self.gates.len() {
            for before in self.before(gate) {
                merge(gate, before);
            }
        }
        for node in self.nodes.values() {
            if let Source::Gates(gates) = &node.source {
                for pair in gates.windows(2) {
                    merge(pair[0], pair[1]);
                }
            }
        }
        let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (gate, of) in group.iter().enumerate() {
            groups.entry(*of).or_default().push(gate);
        }
        groups.into_values().collect()
    }
}

enum Feeder<'a> {
    None,
    /// The resistor, the net behind it and its ohms, infinite where the value does not read
    One(PartId, NetId, f64),
    /// Several resistors, none of which decides, by their names
    Mixed(Vec<&'a str>),
}
