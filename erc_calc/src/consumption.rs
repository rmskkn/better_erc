//! Consumption (RPT-2): the current that each supply gives in the power state looked at, by what takes it.
//!
//! [`Network`] works out what resistors draw between the rails, [`led_current`] what an LED draws, and
//! [`input_current`] carries the current of a converter's output to its input. What an IC draws is in no part data, so
//! it is unknown until the project file or an input states it.

use crate::circuit::Circuit;
use crate::entry::{Cell, Entry, Figure, Table};
use crate::input::{InputKind, InputSpec, Inputs};
use crate::reading::{Known, Missing, Reading, Spread, compute};
use crate::registry::{Answer, Calculation};
use crate::sag::{
    Feeder, Stretch, Supplies, from_figure, is_backup, stated, stated_current, unfed_note,
};
use crate::unit::Unit;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, named_pins};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_model::class::DiodeKind;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// The resistance that a link of 0 Ω counts with
const LINK_OHMS: f64 = 1e-3;
/// Two nets within this many volts of each other pass no current through a diode
const SAME_VOLTS: f64 = 1e-3;
/// The efficiency of a switching converter when none is given, percent
const EFFICIENCY_ASSUMED: f64 = 85.0;

/// The current of each supply
pub static CALC: Calculation = Calculation {
    name: "consumption",
    title: "Consumption",
    summary: "The current of each supply in the chosen power state.",
    features: &["RPT-2"],
    inputs: INPUTS,
    run,
};

const INPUTS: &[InputSpec] = &[
    InputSpec {
        key: "efficiency",
        title: "Efficiency",
        help: "The share of its input power that a switching converter gives on. Without it, 85 % is assumed.",
        kind: InputKind::Number {
            unit: Unit::Percent,
            default: None,
            min: 1.0,
            max: 100.0,
        },
    },
    InputSpec {
        key: "ic",
        title: "Current of each IC",
        help: "The supply current to count for each IC and converter. Without it, their current is unknown.",
        kind: InputKind::Number {
            unit: Unit::Ampere,
            default: None,
            min: 0.0,
            max: 100.0,
        },
    },
];

/// Resistors between nodes. Node 0 is the ground, the nodes up to `fixed` have a voltage of their own, and the
/// others take the voltage at which no current is left over (Kirchhoff's current law).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    /// How many nodes have a voltage of their own, the ground among them
    pub fixed: usize,
    /// How many nodes have none
    pub free: usize,
    /// The two nodes of each resistor
    pub links: Vec<(usize, usize)>,
}

impl Network {
    /// The current that node `at` gives into the resistors, A. `volts` has the fixed nodes after the ground, `ohms`
    /// one value for each link.
    pub fn drawn(&self, at: usize, volts: &[f64], ohms: &[f64]) -> f64 {
        let nodes = self.node_volts(volts, ohms);
        let currents = self.links.iter().zip(ohms).map(|((a, b), ohms)| {
            let current = (nodes[*a] - nodes[*b]) / ohms.max(LINK_OHMS);
            match (*a == at, *b == at) {
                (true, false) => current,
                (false, true) => -current,
                _ => 0.0,
            }
        });
        currents.sum()
    }

    /// The voltage of every node, by Gaussian elimination of the node equations. A node without a resistor is at 0 V.
    pub fn node_volts(&self, volts: &[f64], ohms: &[f64]) -> Vec<f64> {
        let mut nodes = vec![0.0; self.fixed + self.free];
        nodes[1..self.fixed].copy_from_slice(volts);
        // One row a free node: its conductances to the free nodes, then the current that the fixed ones give
        let mut rows = vec![vec![0.0; self.free + 1]; self.free];
        for ((a, b), ohms) in self.links.iter().zip(ohms) {
            let siemens = 1.0 / ohms.max(LINK_OHMS);
            for (here, there) in [(*a, *b), (*b, *a)] {
                if a == b || here < self.fixed {
                    continue;
                }
                let row = &mut rows[here - self.fixed];
                row[here - self.fixed] += siemens;
                if there < self.fixed {
                    row[self.free] += siemens * nodes[there];
                } else {
                    row[there - self.fixed] -= siemens;
                }
            }
        }
        // The largest value of a column is on its diagonal, so no rows are swapped
        for at in 0..self.free {
            if rows[at][at] == 0.0 {
                rows[at][at] = 1.0;
            }
            let pivot = rows[at].clone();
            for row in &mut rows[at + 1..] {
                let share = row[at] / pivot[at];
                for (value, above) in row.iter_mut().zip(&pivot) {
                    *value -= share * above;
                }
            }
        }
        for at in (0..self.free).rev() {
            let known = (at + 1..self.free).map(|i| rows[at][i] * nodes[self.fixed + i]);
            let known: f64 = known.sum();
            nodes[self.fixed + at] = (rows[at][self.free] - known) / rows[at][at];
        }
        nodes
    }
}

/// The current of LEDs in series with resistors, A: what the forward voltages leave, over the resistance; 0 when
/// they leave nothing
pub fn led_current(high: f64, low: f64, forward: f64, ohms: f64) -> f64 {
    ((high - low - forward) / ohms).max(0.0)
}

/// The input current of a converter, A, from its output: the same power divided by the efficiency (0 to 1)
pub fn input_current(volts_out: f64, amps_out: f64, volts_in: f64, efficiency: f64) -> f64 {
    volts_out.abs() * amps_out / (volts_in.abs() * efficiency)
}

/// A net with a voltage of its own: a supply by its group, `None` for a ground
type Terminal = Option<usize>;

/// Nets that only resistors hold, with those resistors
struct Island {
    nets: Vec<NetId>,
    links: Vec<Edge>,
    ends: BTreeSet<Terminal>,
}

/// Where one end of an LED's series path is
#[derive(Clone, Copy, Debug, PartialEq)]
enum End {
    At(Terminal),
    /// A pin that drives it
    Pin(PinId),
    Unclear,
}

/// The way from one side of an LED through resistors and more diodes
struct Way {
    end: End,
    resistors: Vec<PartId>,
    diodes: Vec<Edge>,
    switch: Option<PartId>,
}

/// One consumer of a rail
#[derive(Clone)]
struct Row {
    part: PartId,
    rail: NetId,
    what: String,
    current: Reading,
}

/// What a supply gives
struct Draw {
    stretches: Vec<Stretch>,
    rows: Vec<Row>,
    /// Loads that a pin or switch turns on
    switched: Vec<Row>,
    /// The sum of what is known
    counted: Reading,
    stated: Option<Known>,
    /// The parts whose current is not known
    unknown: BTreeSet<PartId>,
    /// The connectors that hand the supply on to what is not on the board
    outlets: BTreeSet<PartId>,
}

impl Draw {
    fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.switched.is_empty() && self.counted.is_err()
    }

    /// Whether the current of one part at least is known
    fn is_known(&self) -> bool {
        let mut rows = self.rows.iter().chain(&self.switched);
        self.counted.is_ok() || rows.any(|r| r.current.is_ok())
    }
}

/// What a converter takes from its input
#[derive(Default)]
struct Taken {
    row: Option<Row>,
    /// The parts behind it whose current is not known
    unknown: BTreeSet<PartId>,
    /// The connectors behind it
    outlets: BTreeSet<PartId>,
}

impl Taken {
    fn row(row: Row) -> Self {
        Self {
            row: Some(row),
            ..Self::default()
        }
    }
}

fn run(cx: &Circuit, inputs: &Inputs) -> Answer {
    let supplies = Supplies::of(cx);
    let consumers = Consumers::of(cx, &supplies, inputs);
    let (fed, unfed) = supplies.rails();
    let mut entries = Vec::new();
    let mut unknown = Vec::new();
    for root in fed {
        match consumers.draw(root, &mut BTreeSet::new()) {
            Some(draw) if draw.is_known() => entries.push(consumers.entry(root, &draw)),
            Some(_) => unknown.push(root),
            None => {}
        }
    }
    let mut answer = Answer::of(
        entries,
        "The board has no supply that is on with an IC and a known current on it.",
    );
    if !unknown.is_empty() {
        answer.notes.push(format!(
            "No source states the current of any part on these supplies: {}.",
            supplies.names(&unknown)
        ));
    }
    answer.notes.extend(unfed_note(&supplies, &unfed));
    answer.notes.extend(consumers.notes);
    answer
}

/// Everything that takes current, by the supply group it is on
struct Consumers<'a> {
    cx: &'a Circuit<'a>,
    supplies: &'a Supplies<'a>,
    /// The voltage of each supply group that is on
    volts: BTreeMap<usize, Reading>,
    efficiency: Reading,
    ic: Option<Known>,
    rows: BTreeMap<usize, Vec<Row>>,
    switched: BTreeMap<usize, Vec<Row>>,
    notes: Vec<String>,
}

impl<'a> Consumers<'a> {
    fn of(cx: &'a Circuit<'a>, supplies: &'a Supplies<'a>, inputs: &Inputs) -> Self {
        let mut volts = BTreeMap::new();
        for root in supplies.roots() {
            let at_root = cx.volts(supplies.name(root));
            for stretch in supplies.stretches(root) {
                let passed = compute(Unit::Volt, &[&at_root, &stretch.drop], |v| v[0] - v[1]);
                if let Some(group) = supplies.group(stretch.net) {
                    volts.insert(group, cx.volts(stretch.net).or(passed));
                }
            }
        }
        let efficiency = inputs.known("efficiency", "Efficiency").unwrap_or_else(|| {
            Known::assumed(
                "Efficiency",
                Spread::exact(EFFICIENCY_ASSUMED),
                Unit::Percent,
                "85 % for a switching converter",
            )
        });
        let mut out = Self {
            cx,
            supplies,
            volts,
            efficiency: Ok(efficiency),
            ic: inputs.known("ic", "Current of each IC"),
            rows: BTreeMap::new(),
            switched: BTreeMap::new(),
            notes: Vec::new(),
        };
        out.resistors();
        out.leds();
        out.ics();
        out
    }

    /// The ground or supply that a net is; `None` for a net without a voltage of its own
    fn terminal(&self, net: NetId) -> Option<Terminal> {
        if self.cx.power.is_ground(net) {
            return Some(None);
        }
        let group = self.supplies.group(net)?;
        self.supplies.is_supply(group).then_some(Some(group))
    }

    fn volts(&self, terminal: Terminal) -> Reading {
        match terminal {
            None => Ok(Known {
                spread: Spread::exact(0.0),
                unit: Unit::Volt,
                inputs: Vec::new(),
            }),
            Some(group) => match self.volts.get(&group) {
                Some(volts) => volts.clone(),
                // Off, which `Circuit::volts` says
                None => self.cx.volts(self.supplies.name(group)),
            },
        }
    }

    fn add(
        &mut self,
        group: usize,
        is_switched: bool,
        part: PartId,
        what: String,
        current: Reading,
    ) {
        let row = Row {
            part,
            rail: self.supplies.name(group),
            what,
            current,
        };
        let rows = if is_switched {
            &mut self.switched
        } else {
            &mut self.rows
        };
        rows.entry(group).or_default().push(row);
    }

    /// The resistors between supplies and grounds, and those that a switch or an output pulls down
    fn resistors(&mut self) {
        for island in self.islands() {
            let pulls = self.pulls(&island);
            let clamp = self.clamp(&island);
            for group in island.ends.iter().copied().flatten() {
                if self.supplies.is_off(group) {
                    continue;
                }
                let part = island.links[0].part;
                let names = self.names(island.links.iter().map(|l| l.part));
                if let Some(clamp) = clamp {
                    let clamp = self.cx.part_name(clamp);
                    let current = Err(Missing::new(format!(
                        "{clamp} conducts beside {names}, and what it takes is not worked out here."
                    )));
                    self.add(group, false, part, format!("{names} with {clamp}"), current);
                    continue;
                }
                if island.ends.len() > 1 {
                    let current = self.island_current(&island, group, &BTreeSet::new());
                    // A lower rail takes current from the network instead
                    if current.as_ref().map_or(true, |k| k.spread.high > 0.0) {
                        self.add(group, false, part, names.clone(), current);
                    }
                }
                if !pulls.is_empty() {
                    let current = self.island_current(&island, group, &pulls);
                    if current.as_ref().map_or(true, |k| k.spread.high > 0.0) {
                        let nets: Vec<&str> = pulls.iter().map(|n| self.cx.net_name(*n)).collect();
                        let what = format!("{names} while {} is low", nets.join(", "));
                        self.add(group, true, part, what, current);
                    }
                }
            }
        }
    }

    fn names(&self, parts: impl Iterator<Item = PartId>) -> String {
        let parts: BTreeSet<&str> = parts.map(|p| self.cx.part_name(p)).collect();
        parts.into_iter().collect::<Vec<_>>().join(", ")
    }

    /// Groups of nets that resistors join, up to the supplies and grounds
    fn islands(&self) -> Vec<Island> {
        let cx = self.cx;
        let is_link = |e: &&Edge| {
            let is_resistor = matches!(e.element, Element::Resistor(_));
            let is_switching = [e.a, e.b]
                .iter()
                .any(|n| cx.power.switching_nodes.contains(n));
            (is_resistor || is_wire(e.element)) && !is_switching && e.a != e.b
        };
        let mut out = Vec::new();
        let mut seen: BTreeSet<NetId> = BTreeSet::new();
        for edge in cx.conduction.edges.iter().filter(is_link) {
            let ends = [self.terminal(edge.a), self.terminal(edge.b)];
            if let [Some(a), Some(b)] = ends {
                if a != b && matches!(edge.element, Element::Resistor(_)) {
                    out.push(Island {
                        nets: Vec::new(),
                        links: vec![*edge],
                        ends: BTreeSet::from([a, b]),
                    });
                }
                continue;
            }
            let start = if ends[0].is_none() { edge.a } else { edge.b };
            if !seen.insert(start) {
                continue;
            }
            let mut island = Island {
                nets: vec![start],
                links: Vec::new(),
                ends: BTreeSet::new(),
            };
            let mut next = 0;
            while let Some(net) = island.nets.get(next).copied() {
                next += 1;
                for link in cx.conduction.edges_at(net).filter(is_link) {
                    if !island.links.contains(link) {
                        island.links.push(*link);
                    }
                    let far = link.far(net);
                    match self.terminal(far) {
                        Some(end) => {
                            island.ends.insert(end);
                        }
                        None if seen.insert(far) => island.nets.push(far),
                        None => {}
                    }
                }
            }
            out.push(island);
        }
        out
    }

    /// The nets of an island that a transistor or switch takes to ground. An output counts only where no resistor to
    /// another supply or ground is: a tap that an ADC pin reads is no output.
    fn pulls(&self, island: &Island) -> BTreeSet<NetId> {
        let cx = self.cx;
        let is_pulled = |net: &NetId| {
            let mut edges = cx.conduction.edges_at(*net);
            let is_switched = edges.any(|e| {
                let far = e.far(*net);
                is_switch(e.element) && cx.power.is_ground(far)
            });
            is_switched || (island.ends.len() == 1 && self.driver(*net).is_some())
        };
        island.nets.iter().copied().filter(is_pulled).collect()
    }

    /// A diode or Zener diode that conducts at a net of an island, or may: the resistors alone do not tell the current
    /// then. A TVS is made not to conduct in use, and an LED has a row of its own.
    fn clamp(&self, island: &Island) -> Option<PartId> {
        let cx = self.cx;
        let supplies: Vec<usize> = island.ends.iter().copied().flatten().collect();
        let nominal = |r: Reading| r.ok().map(|k| k.spread.nominal);
        let volts: Option<Vec<f64>> = supplies
            .iter()
            .map(|g| nominal(self.volts(Some(*g))))
            .collect();
        let ohms: Option<Vec<f64>> = island.links.iter().map(|l| nominal(self.ohms(l))).collect();
        let nodes = volts.zip(ohms).map(|(volts, ohms)| {
            self.network(island, &supplies, &BTreeSet::new())
                .node_volts(&volts, &ohms)
        });
        let at = |net: NetId| match self.terminal(net) {
            Some(terminal) => nominal(self.volts(terminal)),
            None => {
                let place = island.nets.iter().position(|n| *n == net)?;
                nodes.as_ref().map(|n| n[supplies.len() + 1 + place])
            }
        };
        let is_known = |net: NetId| self.terminal(net).is_some() || island.nets.contains(&net);
        let conducts = |edge: &&Edge| {
            let class = cx.classes.get(edge.part);
            let is_tvs = matches!(
                class,
                PartClass::Diode {
                    kind: Some(DiodeKind::Tvs { .. })
                }
            );
            let is_zener = edge.element == Element::Zener;
            let is_diode = is_zener || edge.element == Element::Diode;
            if !is_diode || is_tvs || class.is_led() || !is_known(edge.a) || !is_known(edge.b) {
                return false;
            }
            let Some((anode, cathode)) = at(edge.a).zip(at(edge.b)) else {
                return is_zener;
            };
            let breakdown = stated(cx, edge.part, "zener_voltage", Unit::Volt);
            let breakdown = breakdown.map_or(0.0, |k| k.spread.low);
            anode - cathode > SAME_VOLTS
                || (is_zener && cathode - anode > breakdown.max(SAME_VOLTS))
        };
        let mut edges = island.nets.iter().flat_map(|n| cx.conduction.edges_at(*n));
        edges.find(conducts).map(|e| e.part)
    }

    /// The IC pin that can drive a net
    fn driver(&self, net: NetId) -> Option<PinId> {
        let cx = self.cx;
        let drives = |pin: &PinId| {
            let is_ic = cx.classes.get(cx.board().pin(*pin).part).is_ic();
            is_ic && !matches!(cx.pins.drive(*pin), None | Some(Drive::Input))
        };
        net_pins(cx.board(), net).find(drives)
    }

    /// The resistors of an island with its supplies as fixed nodes, some of its nets taken to ground
    fn network(&self, island: &Island, supplies: &[usize], pulls: &BTreeSet<NetId>) -> Network {
        let fixed = supplies.len() + 1;
        let node = |net: NetId| match self.terminal(net) {
            _ if pulls.contains(&net) => 0,
            Some(None) => 0,
            Some(Some(group)) => 1 + supplies.iter().position(|g| *g == group).unwrap_or(0),
            None => fixed + island.nets.iter().position(|n| *n == net).unwrap_or(0),
        };
        Network {
            fixed,
            free: island.nets.len(),
            links: island
                .links
                .iter()
                .map(|l| (node(l.a), node(l.b)))
                .collect(),
        }
    }

    /// The current that a supply gives into an island; with nets pulled to ground, what that adds
    fn island_current(&self, island: &Island, group: usize, pulls: &BTreeSet<NetId>) -> Reading {
        let supplies: Vec<usize> = island.ends.iter().copied().flatten().collect();
        let usual = self.network(island, &supplies, &BTreeSet::new());
        let pulled = self.network(island, &supplies, pulls);
        let mut from: Vec<Reading> = supplies.iter().map(|g| self.volts(Some(*g))).collect();
        from.extend(island.links.iter().map(|l| self.ohms(l)));
        let own = 1 + supplies.iter().position(|g| *g == group).unwrap_or(0);
        let from: Vec<&Reading> = from.iter().collect();
        compute(Unit::Ampere, &from, |v| {
            let (volts, ohms) = v.split_at(supplies.len());
            let current = match pulls.is_empty() {
                true => usual.drawn(own, volts, ohms),
                false => pulled.drawn(own, volts, ohms) - usual.drawn(own, volts, ohms),
            };
            // A negative supply takes in what the others give
            (current * volts[own - 1].signum()).max(0.0)
        })
    }

    fn ohms(&self, link: &Edge) -> Reading {
        match link.element {
            Element::Resistor(_) => self.cx.main_value(link.part),
            _ => Ok(Known {
                spread: Spread::exact(0.0),
                unit: Unit::Ohm,
                inputs: Vec::new(),
            }),
        }
    }

    /// The LEDs, each series path once
    fn leds(&mut self) {
        let cx = self.cx;
        // By both pins: several LEDs of one part may have an anode in common
        let mut seen: BTreeSet<(PinId, PinId)> = BTreeSet::new();
        let is_led = |e: &&Edge| e.element == Element::Diode && cx.classes.get(e.part).is_led();
        for led in cx.conduction.edges.iter().filter(is_led) {
            if seen.contains(&led.pins) {
                continue;
            }
            let (up, down) = (self.way(led, true), self.way(led, false));
            let diodes: Vec<Edge> = [&up.diodes[..], &[*led], &down.diodes[..]].concat();
            seen.extend(diodes.iter().map(|d| d.pins));
            let supply = |end: End| match end {
                End::At(terminal) => terminal,
                End::Pin(pin) => {
                    let net = cx.pins.get(pin)?.supply.as_ref()?.value;
                    self.supplies.group(net)
                }
                End::Unclear => None,
            };
            let high = supply(up.end);
            let low = match down.end {
                End::At(terminal) => terminal,
                _ => None,
            };
            let name = self.names(diodes.iter().map(|d| d.part));
            // Between a ground and a negative supply, the negative one gives the current
            let Some(group) = high.or(low) else {
                self.notes.push(format!(
                    "No supply counts {name}: what feeds it is not clear."
                ));
                continue;
            };
            if self.supplies.is_off(group) {
                continue;
            }
            let current = self.led_path(&up, &down, &diodes, high, low);
            let is_pin = matches!(up.end, End::Pin(_)) || matches!(down.end, End::Pin(_));
            let switch = up.switch.or(down.switch);
            let what = match (switch, is_pin) {
                (Some(switch), _) => format!("{name} while {} conducts", cx.part_name(switch)),
                (None, true) => format!("{name} while its pin drives it"),
                (None, false) => name,
            };
            self.add(group, switch.is_some() || is_pin, led.part, what, current);
        }
    }

    fn led_path(
        &self,
        up: &Way,
        down: &Way,
        diodes: &[Edge],
        high: Terminal,
        low: Terminal,
    ) -> Reading {
        let cx = self.cx;
        let name = cx.part_name(diodes[0].part);
        if up.end == End::Unclear || down.end == End::Unclear {
            return Err(Missing::new(format!(
                "{name} is in no plain series path between a supply and a ground or pin."
            )));
        }
        let resistors: Vec<PartId> = up
            .resistors
            .iter()
            .chain(&down.resistors)
            .copied()
            .collect();
        if resistors.is_empty() {
            return Err(Missing::new(format!(
                "{name} has no series resistor that sets its current."
            )));
        }
        let mut from = vec![self.volts(high), self.volts(low)];
        let forward = diodes
            .iter()
            .map(|d| stated(cx, d.part, "forward_voltage", Unit::Volt));
        from.extend(forward);
        from.extend(resistors.iter().map(|r| cx.main_value(*r)));
        let from: Vec<&Reading> = from.iter().collect();
        compute(Unit::Ampere, &from, |v| {
            let (forward, ohms) = v[2..].split_at(diodes.len());
            led_current(v[0], v[1], forward.iter().sum(), ohms.iter().sum())
        })
    }

    /// Follows the only way on from one side of an LED
    fn way(&self, led: &Edge, is_up: bool) -> Way {
        let cx = self.cx;
        let mut way = Way {
            end: End::Unclear,
            resistors: Vec::new(),
            diodes: Vec::new(),
            switch: None,
        };
        let mut from = *led;
        let mut net = if is_up { led.a } else { led.b };
        let mut seen = BTreeSet::new();
        while seen.insert(net) {
            if let Some(terminal) = self.terminal(net) {
                way.end = End::At(terminal);
                break;
            }
            let ways: Vec<Edge> = cx
                .conduction
                .edges_at(net)
                .filter(|e| **e != from && carries(e.element))
                .copied()
                .collect();
            let next = match (&ways[..], self.driver(net)) {
                ([], Some(pin)) => {
                    way.end = End::Pin(pin);
                    break;
                }
                ([next], None) => *next,
                _ => break,
            };
            match next.element {
                Element::Resistor(_) => way.resistors.push(next.part),
                Element::Diode if (if is_up { next.b } else { next.a }) == net => {
                    way.diodes.push(next);
                }
                element if is_switch(element) => way.switch = Some(next.part),
                element if is_wire(element) => {}
                _ => break,
            }
            net = next.far(net);
            from = next;
        }
        way
    }

    /// The parts with supply pins, converters left out
    fn ics(&mut self) {
        let cx = self.cx;
        let mut pins: BTreeMap<PartId, BTreeMap<usize, Vec<PinId>>> = BTreeMap::new();
        for (net, on) in &cx.tree.loads {
            let Some(group) = self
                .supplies
                .group(*net)
                .filter(|g| !self.supplies.is_off(*g))
            else {
                continue;
            };
            for pin in on {
                let part = cx.board().pin(*pin).part;
                if cx.tree.of_part(part).next().is_none() {
                    let groups = pins.entry(part).or_default();
                    groups.entry(group).or_default().push(*pin);
                }
            }
        }
        for (part, mut groups) in pins {
            let name = cx.part_name(part);
            groups.retain(|group, pins| {
                let is_kept = !pins.iter().all(|p| is_backup(cx, *p));
                if !is_kept {
                    let current = self.backup_current(pins[0]);
                    self.add(
                        *group,
                        false,
                        part,
                        format!("Backup supply of {name}"),
                        current,
                    );
                }
                is_kept
            });
            // The current of an input counts once, on the rail with most of the supply pins
            let main = groups.iter().rev().max_by_key(|(_, pins)| pins.len());
            let main = main.map(|(group, _)| *group);
            for group in groups.into_keys() {
                let current = match &self.ic {
                    Some(ic) if Some(group) == main => Ok(ic.clone()),
                    Some(_) => continue,
                    None => Err(self.no_current(part, group)),
                };
                self.add(group, false, part, "Supply current".to_owned(), current);
            }
        }
    }

    fn no_current(&self, part: PartId, group: usize) -> Missing {
        Missing::new(format!(
            "No source states the supply current of {}: the project file can state the `current` of {}.",
            self.cx.part_name(part),
            self.cx.net_name(self.supplies.name(group)),
        ))
    }

    fn backup_current(&self, pin: PinId) -> Reading {
        let cx = self.cx;
        let part = cx.board().pin(pin).part;
        let name = cx.pin_name(pin);
        let entry = cx.data.entries.get(&part);
        let mut stated = entry
            .into_iter()
            .flat_map(|e| &e.data.pins)
            .filter_map(|data| {
                let figure = data.backup_current.as_ref()?;
                let is_pin = named_pins(cx.view, part, &data.names).contains(&pin);
                is_pin
                    .then(|| from_figure(format!("{name} backup current"), figure, Unit::Ampere))?
            });
        stated.next().ok_or_else(|| {
            Missing::new(format!(
                "No source states the current of {name}: a part file for its MPN can state it as `backup_current`."
            ))
        })
    }

    /// The connectors on a rail that the board makes or passes on, which hand it to something else
    fn outlets(&self, stretch: &Stretch) -> BTreeSet<PartId> {
        let cx = self.cx;
        let mut nets = stretch.nets.iter();
        if stretch.from.is_none() && !nets.any(|n| cx.tree.made_by(*n).is_some()) {
            return BTreeSet::new();
        }
        let pins = stretch.nets.iter().flat_map(|n| net_pins(cx.board(), *n));
        let parts = pins.map(|p| cx.board().pin(p).part);
        parts
            .filter(|p| cx.view.fitted(*p) && cx.classes.get(*p).is_connector())
            .collect()
    }

    /// The load of a group that a supply feeds beside others
    fn shared_load(&self, part: PartId, rail: NetId, behind: usize) -> Row {
        let cx = self.cx;
        let net = cx.net_name(self.supplies.name(behind));
        let feeders = self.supplies.feeders(behind);
        let names = self.names(feeders.iter().map(|f| f.part));
        Row {
            part,
            rail,
            what: format!("Load on {net}"),
            current: Err(Missing::new(format!(
                "{names} feed {net} together, and no source states how they share its current."
            ))),
        }
    }

    /// What a supply gives with everything behind it; `None` for a net that is no supply and one looked at already
    fn draw(&self, root: usize, seen: &mut BTreeSet<usize>) -> Option<Draw> {
        if !self.supplies.is_supply(root) || !seen.insert(root) {
            return None;
        }
        let cx = self.cx;
        let stretches = self.supplies.stretches(root);
        let mut draw = Draw {
            rows: Vec::new(),
            switched: Vec::new(),
            counted: Err(Missing::new("Nothing on this supply has a known current.")),
            stated: stated_current(cx, &stretches[0].nets),
            unknown: BTreeSet::new(),
            outlets: BTreeSet::new(),
            stretches: Vec::new(),
        };
        let mut counted: Vec<Reading> = Vec::new();
        // A stated current stands for everything behind its net
        let mut covered: Vec<bool> = Vec::new();
        for stretch in &stretches {
            let was_covered = stretch.from.is_some_and(|i| covered[i]);
            let stated = stated_current(cx, &stretch.nets);
            let is_covered = was_covered || stated.is_some();
            covered.push(is_covered);
            if let Some(stated) = stated.filter(|_| !was_covered) {
                counted.push(Ok(stated));
            }
            let group = self.supplies.group(stretch.net);
            let of = |rows: &BTreeMap<usize, Vec<Row>>| {
                group
                    .and_then(|g| rows.get(&g))
                    .cloned()
                    .unwrap_or_default()
            };
            let mut rows = of(&self.rows);
            for taken in self.converters(stretch, seen) {
                if !is_covered {
                    draw.unknown.extend(taken.unknown);
                    draw.outlets.extend(taken.outlets);
                }
                rows.extend(taken.row);
            }
            for (part, behind) in group.map_or_else(Vec::new, |g| self.supplies.shared(g)) {
                if self.draw(behind, seen).is_some_and(|d| !d.is_empty()) {
                    rows.push(self.shared_load(part, stretch.net, behind));
                }
            }
            if !is_covered {
                draw.outlets.extend(self.outlets(stretch));
                let missing = rows.iter().filter(|r| r.current.is_err()).map(|r| r.part);
                draw.unknown.extend(missing);
                let known = rows.iter().filter(|r| r.current.is_ok());
                counted.extend(known.map(|r| r.current.clone()));
            }
            draw.rows.extend(rows);
            draw.switched.extend(of(&self.switched));
        }
        seen.remove(&root);
        if !counted.is_empty() {
            let from: Vec<&Reading> = counted.iter().collect();
            draw.counted = compute(Unit::Ampere, &from, |v| v.iter().sum());
        }
        draw.stretches = stretches;
        Some(draw)
    }

    /// What the converters on a stretch take
    fn converters(&self, stretch: &Stretch, seen: &mut BTreeSet<usize>) -> Vec<Taken> {
        let cx = self.cx;
        let group = self.supplies.group(stretch.net);
        let mut out = Vec::new();
        let mut own = BTreeSet::new();
        // Converters in parallel have one load
        let mut loads = BTreeSet::new();
        let is_on = |c: &&Converter| c.inputs.iter().any(|n| stretch.nets.contains(n));
        for c in cx.tree.converters.iter().filter(is_on) {
            let row = |what: String, current: Reading| Row {
                part: c.part,
                rail: stretch.net,
                what,
                current,
            };
            let name = cx.part_name(c.part);
            let is_main = c.power_input.is_some_and(|n| stretch.nets.contains(&n));
            if own.insert(c.part) {
                let current = match (&self.ic, group) {
                    _ if !is_main => Err(Missing::new(format!(
                        "{name} has several supply inputs, and no source states what this one takes."
                    ))),
                    (Some(ic), _) => Ok(ic.clone()),
                    (None, Some(group)) => Err(self.no_current(c.part, group)),
                    (None, None) => continue,
                };
                out.push(Taken::row(row("Own supply current".to_owned(), current)));
            }
            // A load switch passes its load on: the parts behind it are in the stretches
            if !is_main || c.kind == ConverterKind::LoadSwitch {
                continue;
            }
            if c.kind == ConverterKind::Charger {
                let current = Err(Missing::new(format!(
                    "The current through {name} depends on the state of the battery."
                )));
                out.push(Taken::row(row("Charging current".to_owned(), current)));
                continue;
            }
            let Some(output) = c.output else { continue };
            let Some(behind) = self.supplies.group(output) else {
                continue;
            };
            if self.supplies.is_off(behind) || loads.contains(&behind) {
                continue;
            }
            let Some(draw) = self.draw(behind, seen) else {
                continue;
            };
            loads.insert(behind);
            if draw.is_empty() {
                out.push(Taken {
                    outlets: draw.outlets,
                    ..Taken::default()
                });
                continue;
            }
            let feeders = self.supplies.feeders(behind);
            let is_like = |f: &Feeder| f.kind == Some(c.kind) && f.from == group;
            if !feeders.iter().all(is_like) {
                out.push(Taken::row(self.shared_load(c.part, stretch.net, behind)));
                continue;
            }
            let current = match c.kind {
                ConverterKind::Linear => draw.counted,
                _ => {
                    let volts = (self.volts(Some(behind)), self.volts(group));
                    let from = [&volts.0, &draw.counted, &volts.1, &self.efficiency];
                    compute(Unit::Ampere, &from, |v| {
                        input_current(v[0], v[1], v[2], v[3] / 100.0)
                    })
                }
            };
            let mut what = format!("Load on {}", cx.net_name(output));
            if feeders.len() > 1 {
                let names = self.names(feeders.iter().map(|f| f.part));
                what = format!("{what} through {names}");
            }
            out.push(Taken {
                row: Some(row(what, current)),
                unknown: draw.unknown,
                outlets: draw.outlets,
            });
        }
        out
    }

    fn entry(&self, root: usize, draw: &Draw) -> Entry {
        let cx = self.cx;
        let net = self.supplies.name(root);
        let rows = draw.rows.iter().chain(&draw.switched);
        let mut entry = Entry::new(format!("{} current", cx.net_name(net)))
            .about([net])
            .about(draw.stretches.iter().flat_map(|s| s.nets.iter().copied()))
            .about(draw.stretches.iter().flat_map(|s| s.via.iter().copied()))
            .about(rows.map(|r| r.part));
        entry.figures = self.figures(root, draw);
        let tables = [
            ("Consumers", &draw.rows),
            ("Switched loads", &draw.switched),
        ];
        for (name, rows) in tables {
            if !rows.is_empty() {
                entry.tables.push(row_table(name, rows));
            }
        }
        if let Some(state) = cx.state {
            entry
                .notes
                .push(format!("In the power state `{}`.", state.name));
        }
        if !draw.outlets.is_empty() {
            entry.notes.push(format!(
                "What takes current at {} is not on the board and does not count.",
                self.names(draw.outlets.iter().copied())
            ));
        }
        if draw.stated.is_some() {
            entry.notes.push(
                "The stated current of a net is its highest one, so a state of sleep takes less."
                    .to_owned(),
            );
        }
        entry
    }

    fn figures(&self, root: usize, draw: &Draw) -> Vec<Figure> {
        let total = match draw.unknown.is_empty() {
            true => draw.counted.clone(),
            false => Err(Missing::new(format!(
                "The current of these parts is not known: {}.",
                self.names(draw.unknown.iter().copied())
            ))),
        };
        let volts = self.volts(Some(root));
        let power = compute(Unit::Watt, &[&volts, &draw.counted], |v| v[0].abs() * v[1]);
        let mut figures = vec![
            Figure::new(
                "Counted current",
                "The sum of the currents that are known; the supply gives at least this much.",
                &draw.counted,
            ),
            Figure::new(
                "Total current",
                "The current that the supply gives to everything on it and behind it.",
                &total,
            ),
            Figure::new(
                "Counted power",
                "The voltage of the supply times the counted current.",
                &power,
            ),
        ];
        if let Some(stated) = &draw.stated {
            figures.push(Figure::new(
                "Stated current",
                "The current that the project states for this net; it counts in place of the parts on it.",
                &Ok(stated.clone()),
            ));
        }
        if !draw.switched.is_empty() {
            let from: Vec<&Reading> = draw.switched.iter().map(|r| &r.current).collect();
            figures.push(Figure::new(
                "Switched loads",
                "What the LEDs and pull-ups that a pin or switch turns on add while all of them are on.",
                &compute(Unit::Ampere, &from, |v| v.iter().sum()),
            ));
        }
        figures
    }
}

/// The largest first, what is not known last
fn row_table(name: &str, rows: &[Row]) -> Table {
    let mut table = Table::new(
        name,
        &[
            (
                "Part",
                "The part that takes the current, or the first of several",
            ),
            ("Rail", "The net it takes the current from"),
            ("What", "What the current is for"),
            ("Current", "The current from the rail"),
        ],
    );
    let amps = |r: &Row| r.current.as_ref().map_or(-1.0, |k| k.spread.nominal);
    let mut rows: Vec<&Row> = rows.iter().collect();
    rows.sort_by(|a, b| amps(b).total_cmp(&amps(a)));
    for row in rows {
        table.row(vec![
            Cell::item(row.part),
            Cell::item(row.rail),
            Cell::text(row.what.clone()),
            row.current.clone().into(),
        ]);
    }
    table
}

/// Whether a channel passes direct current without a voltage of note
fn is_wire(element: Element) -> bool {
    matches!(
        element,
        Element::Inductor | Element::Ferrite | Element::Short | Element::Fuse
    )
}

/// Whether something turns a channel on and off
fn is_switch(element: Element) -> bool {
    matches!(
        element,
        Element::Transistor { .. } | Element::Switch | Element::PassGate
    )
}

/// Whether a direct current can take a channel, which makes a path through its net no plain series path
fn carries(element: Element) -> bool {
    is_wire(element)
        || is_switch(element)
        || matches!(
            element,
            Element::Resistor(_) | Element::Diode | Element::Zener
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1e-9), "{a} is not {b}");
    }

    #[test]
    fn a_divider_draws_over_both_resistors() {
        let divider = Network {
            fixed: 2,
            free: 1,
            links: vec![(1, 2), (2, 0)],
        };
        // 4 V over 30k + 10k: 100 µA, and 1 V at the tap
        close(divider.drawn(1, &[4.0], &[30e3, 10e3]), 1e-4);
        close(divider.node_volts(&[4.0], &[30e3, 10e3])[2], 1.0);
    }

    #[test]
    fn two_supplies_meet_at_a_node() {
        let star = Network {
            fixed: 3,
            free: 1,
            links: vec![(1, 3), (2, 3), (3, 0)],
        };
        // 6 V and 3 V over 1k each onto 1k to ground: (6 + 3) / 3 = 3 V, so 3 mA and nothing
        let volts = [6.0, 3.0];
        close(star.drawn(1, &volts, &[1e3; 3]), 3e-3);
        assert!(star.drawn(2, &volts, &[1e3; 3]).abs() < 1e-12);
    }

    #[test]
    fn a_ladder_of_two_free_nodes() {
        let ladder = Network {
            fixed: 2,
            free: 2,
            links: vec![(1, 2), (2, 0), (2, 3), (3, 0)],
        };
        // 2k beside 1k + 1k is 1k, with 1k in front: 2 V give 1 mA, 1 V and 0.5 V
        let ohms = [1e3, 2e3, 1e3, 1e3];
        close(ladder.drawn(1, &[2.0], &ohms), 1e-3);
        let nodes = ladder.node_volts(&[2.0], &ohms);
        close(nodes[2], 1.0);
        close(nodes[3], 0.5);
    }

    #[test]
    fn an_led_takes_what_its_forward_voltage_leaves() {
        // (3.3 - 2.0) V / 1.3k = 1 mA
        close(led_current(3.3, 0.0, 2.0, 1.3e3), 1e-3);
        close(led_current(1.8, 0.0, 2.0, 1.3e3), 0.0);
    }

    #[test]
    fn a_converter_takes_its_output_power_over_its_efficiency() {
        // 3.3 V at 100 mA is 330 mW; at 80 % 412.5 mW, which is 82.5 mA from 5 V
        close(input_current(3.3, 0.1, 5.0, 0.8), 0.0825);
        close(input_current(-3.3, 0.1, 5.0, 0.8), 0.0825);
    }
}
