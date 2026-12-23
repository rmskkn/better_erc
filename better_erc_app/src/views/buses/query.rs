//! What the view asks: the I2C buses as trees, and the other interfaces.
//!
//! The rows of a bus are the workspace's ([`Selection::i2c`]). Worked out here from the analyses: which buses hang
//! together over translators, multiplexers and ties, on which board each part is, and which parts share an address,
//! as the checks found it.

use super::interfaces::{InterfaceRow, interfaces};
use crate::session::Query;
use better_erc::Severity;
use better_erc::analysis::i2c::{BusIdx, Node};
use better_erc::checks::Status;
use better_erc::model::{BoardId, NetId, PartClass, PartId, Subject};
use better_erc::workspace::query::Selected;
use better_erc::workspace::query::{
    FindingFilter, GroupBy, I2cBusRow, I2cNode, I2cNodeKind, Named, PartRow, Supply, Waived,
};
use better_erc::workspace::{Circuit, Item, ItemRef, ProjectName, Selection};
use std::collections::{BTreeMap, BTreeSet};

/// The checks that find parts which answer at one address: on a bus, and behind the channels of a switch
const ADDRESS_CHECKS: [&str; 2] = ["I2C-5", OVER_CHANNELS];
const OVER_CHANNELS: &str = "I2C-15";

/// The I2C buses and the other interfaces of the selected boards
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BusesQuery;

/// The answer to [`BusesQuery`]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Buses {
    /// The I2C buses, those that reach each other together
    pub trees: Vec<BusTree>,
    /// Every interface but I2C
    pub interfaces: Vec<InterfaceRow>,
    /// Why the checks for shared addresses gave nothing, when they did not run
    pub not_checked: Option<String>,
}

/// I2C buses joined by translators, multiplexers and ties
#[derive(Clone, Debug, PartialEq)]
pub struct BusTree {
    /// The one nearest the controller first, each before those behind it
    pub buses: Vec<Bus>,
    /// What joins them
    pub crossings: Vec<Crossing>,
}

/// An I2C bus of a tree
#[derive(Clone, Debug, PartialEq)]
pub struct Bus {
    /// Its lines, pull-ups and name
    pub row: I2cBusRow,
    /// Both lines on every board they run over
    pub lines: Vec<ItemRef>,
    /// The boards it runs over, the one that names it first
    pub boards: Vec<String>,
    /// The board the pull-ups are on
    pub pull_up_board: Option<String>,
    pub parts: Vec<BusPart>,
    /// The connectors that carry it from board to board
    pub plugs: Vec<Plug>,
}

/// Two connectors plugged into each other, both on a bus
#[derive(Clone, Debug, PartialEq)]
pub struct Plug {
    pub ends: [PlugEnd; 2],
}

/// One connector of a [`Plug`]
#[derive(Clone, Debug, PartialEq)]
pub struct PlugEnd {
    pub part: Named,
    pub board: String,
}

/// A part on a bus, or the pair of parts that leads to another one
#[derive(Clone, Debug, PartialEq)]
pub struct BusPart {
    pub node: I2cNode,
    pub board: String,
    pub value: Option<String>,
    /// The class in words
    pub class: Option<String>,
    /// Whether it has its supply in the chosen power state; `None` when no rail of it is known
    pub supply: Option<Supply>,
    /// Whether it runs firmware, so that it can be the bus's controller
    pub is_controller: bool,
    /// Into [`BusTree::crossings`], when it leads to another bus
    pub crossing: Option<usize>,
    pub clash: Option<Clash>,
}

/// A part answers at an address that another one has too
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    /// Whether it is about the channels of a switch, which the firmware can join
    pub over_channels: bool,
    pub severity: Severity,
    /// The finding's text
    pub message: String,
}

/// What leads from bus to bus
#[derive(Clone, Debug, PartialEq)]
pub struct Crossing {
    pub kind: CrossingKind,
    /// One part, or the one on SCL and the one on SDA
    pub parts: Vec<Named>,
    pub board: String,
    pub value: Option<String>,
    /// The buses of the tree it is on, the one nearest the controller first
    pub sides: Vec<Side>,
}

/// A bus that a crossing is on
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Side {
    /// Into [`BusTree::buses`]
    pub bus: usize,
    /// The part's pin on SCL there (`SC0`)
    pub pin: Option<String>,
}

/// How a crossing joins its buses
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossingKind {
    /// A level translator, bus buffer or isolator
    Translator,
    /// One transistor per line
    Transistors,
    /// A multiplexer or a switch, from one bus to its channels
    Multiplexer,
    /// A resistor, ferrite, net tie or jumper per line
    Tie,
}

impl CrossingKind {
    /// In words
    pub fn name(self) -> &'static str {
        match self {
            CrossingKind::Translator => "translator",
            CrossingKind::Transistors => "transistor translator",
            CrossingKind::Multiplexer => "multiplexer",
            CrossingKind::Tie => "in series",
        }
    }
}

impl Buses {
    /// Whether they are on more than one board
    pub fn is_linked(&self) -> bool {
        let buses = self.trees.iter().flat_map(|t| &t.buses);
        let mut boards = buses.flat_map(|b| &b.boards);
        let first = boards.next();
        boards.any(|b| Some(b) != first)
    }
}

impl Query for BusesQuery {
    type Answer = Buses;

    fn run(&self, on: &Selection) -> Buses {
        let rows = on.i2c();
        let parts = on.parts();
        let about = About {
            parts: parts.iter().map(|p| (&p.part.item, p)).collect(),
            clashes: clashes(on),
        };
        let mut out = Buses {
            not_checked: not_checked(on),
            ..Buses::default()
        };
        for selected in &on.projects {
            let circuits = &selected.snapshot.circuits;
            let in_scope = |c: &&Circuit| selected.boards.iter().any(|b| c.has(*b));
            for circuit in circuits.iter().filter(in_scope) {
                let here = Here { selected, circuit };
                out.trees.extend(here.trees(&rows, &about));
                out.interfaces.extend(interfaces(&here));
            }
        }
        out
    }
}

/// What is known of the parts, by item
struct About<'a> {
    parts: BTreeMap<&'a ItemRef, &'a PartRow>,
    clashes: BTreeMap<ItemRef, Clash>,
}

/// The parts that the checks found at an address of another one, with the worst finding of each
fn clashes(on: &Selection) -> BTreeMap<ItemRef, Clash> {
    let filter = FindingFilter {
        checks: ADDRESS_CHECKS.map(str::to_owned).to_vec(),
        waived: Waived::Show,
        ..FindingFilter::default()
    };
    let mut out: BTreeMap<ItemRef, Clash> = BTreeMap::new();
    let groups = on.findings(&filter, GroupBy::Severity);
    for finding in groups.into_iter().flat_map(|g| g.findings) {
        let is_part = |n: &&Named| matches!(n.item.item, Item::Part(_));
        let parts: Vec<&Named> = finding.subjects.iter().filter(is_part).collect();
        // The capacitance of a switch's channels is about the switch alone
        if parts.len() < 2 {
            continue;
        }
        let message = match finding.waived {
            true => format!("{} (waived)", finding.message),
            false => finding.message.clone(),
        };
        for part in parts {
            // Worst first: the one that is there stays
            out.entry(part.item.clone()).or_insert_with(|| Clash {
                over_channels: finding.check == OVER_CHANNELS,
                severity: finding.severity,
                message: message.clone(),
            });
        }
    }
    out
}

/// Why nothing is known of shared addresses
fn not_checked(on: &Selection) -> Option<String> {
    let failed = on.not_checked();
    if let Some((project, error)) = failed.first() {
        return Some(format!("{project}: {error}"));
    }
    let runs = on
        .projects
        .iter()
        .filter_map(|p| p.snapshot.run.as_ref().ok());
    let mut statuses = runs.flat_map(|run| &run.report.checks);
    statuses.find_map(|s| match &s.status {
        Status::NotRun(why) if why.check == ADDRESS_CHECKS[0] => Some(why.hint.clone()),
        _ => None,
    })
}

/// A circuit of a selected project
#[derive(Clone, Copy)]
pub(super) struct Here<'a> {
    selected: &'a Selected,
    pub(super) circuit: &'a Circuit,
}

impl Here<'_> {
    pub(super) fn project(&self) -> &ProjectName {
        &self.selected.snapshot.project
    }

    fn item(&self, subject: Subject) -> ItemRef {
        let snapshot = &self.selected.snapshot;
        snapshot
            .item(self.circuit.origin(subject))
            .expect("a circuit's items are those of the snapshot's design")
    }

    fn board_name(&self, board: BoardId) -> String {
        self.selected.snapshot.design.board(board).name.clone()
    }

    pub(super) fn part(&self, part: PartId) -> Named {
        Named {
            item: self.item(Subject::Part(self.circuit.board, part)),
            name: self.circuit.on().part(part).designator.clone(),
        }
    }

    pub(super) fn net(&self, net: NetId) -> Named {
        Named {
            item: self.item(Subject::Net(self.circuit.board, net)),
            name: self.circuit.on().net(net).name.clone(),
        }
    }

    /// A net on every board it runs over
    pub(super) fn members(&self, net: NetId) -> Vec<ItemRef> {
        let snapshot = &self.selected.snapshot;
        let members = self.circuit.members(net).iter();
        members
            .filter_map(|(b, n)| snapshot.item(Subject::Net(*b, *n)))
            .collect()
    }

    /// Whether a net is on a selected board
    pub(super) fn selects_net(&self, net: NetId) -> bool {
        let mut members = self.circuit.members(net).iter();
        members.any(|(b, _)| self.selected.boards.contains(b))
    }

    pub(super) fn class(&self, part: PartId) -> PartClass {
        self.circuit.analyses.classes.get(part)
    }

    /// The I2C buses of the circuit, those that reach each other in one tree
    fn trees(&self, rows: &[I2cBusRow], about: &About<'_>) -> Vec<BusTree> {
        let buses = &self.circuit.analyses.i2c.buses;
        // The rows come sorted by name, and so do the trees by their first one
        let index: BTreeMap<(ItemRef, ItemRef), BusIdx> = (buses.iter().enumerate())
            .map(|(i, bus)| ((self.net(bus.scl).item, self.net(bus.sda).item), i))
            .collect();
        let mut known: Vec<(BusIdx, &I2cBusRow)> = Vec::new();
        for row in rows.iter().filter(|r| r.project == *self.project()) {
            let key = (row.scl.item.clone(), row.sda.item.clone());
            if let Some(i) = index.get(&key)
                && !known.iter().any(|(k, _)| k == i)
            {
                known.push((*i, row));
            }
        }
        let found = self.crossings();
        let mut out = Vec::new();
        let mut done: BTreeSet<BusIdx> = BTreeSet::new();
        for (first, _) in &known {
            if done.contains(first) {
                continue;
            }
            let together = reached(*first, &found);
            let members: Vec<(BusIdx, &I2cBusRow)> = known
                .iter()
                .copied()
                .filter(|(i, _)| together.contains(i))
                .collect();
            done.extend(members.iter().map(|(i, _)| *i));
            out.push(self.tree(&members, &found, about));
        }
        out
    }

    /// Everything that leads from bus to bus, with the buses it is on
    fn crossings(&self) -> Vec<Found> {
        let buses = &self.circuit.analyses.i2c.buses;
        let mut out: Vec<Found> = Vec::new();
        let mut add = |kind, parts: Vec<PartId>, on: [BusIdx; 2]| match out
            .iter_mut()
            .find(|f| f.parts == parts)
        {
            Some(found) => found.on.extend(on),
            None => out.push(Found {
                kind,
                parts,
                on: on.into(),
            }),
        };
        let mut devices: BTreeMap<PartId, Vec<BusIdx>> = BTreeMap::new();
        for (i, bus) in buses.iter().enumerate() {
            for node in &bus.nodes {
                match *node {
                    Node::Translator { part, other_side } => {
                        add(CrossingKind::Translator, vec![part], [i, other_side]);
                    }
                    Node::DiscreteTranslator {
                        scl_fet,
                        sda_fet,
                        other_side,
                        ..
                    } => add(
                        CrossingKind::Transistors,
                        vec![scl_fet, sda_fet],
                        [i, other_side],
                    ),
                    Node::Tie {
                        scl_tie,
                        sda_tie,
                        other_side,
                    } => add(CrossingKind::Tie, vec![scl_tie, sda_tie], [i, other_side]),
                    // A multiplexer is a device on each of its buses
                    Node::Device(part) if !self.class(part).is_programmable() => {
                        devices.entry(part).or_default().push(i);
                    }
                    _ => {}
                }
            }
        }
        devices.retain(|part, on| self.is_multiplexer(*part, on));
        for (part, on) in devices {
            for pair in on.windows(2) {
                add(CrossingKind::Multiplexer, vec![part], [pair[0], pair[1]]);
            }
        }
        out
    }

    /// The tree of `members`, which hang together over some of `found`
    fn tree(
        &self,
        members: &[(BusIdx, &I2cBusRow)],
        found: &[Found],
        about: &About<'_>,
    ) -> BusTree {
        let order = self.order_from_controller(members, found);
        let place = |bus: BusIdx| order.iter().position(|i| *i == bus);
        let row = |bus: BusIdx| members.iter().find(|(i, _)| *i == bus).map(|(_, r)| *r);
        let here: Vec<&Found> = found
            .iter()
            .filter(|f| f.on.iter().any(|i| place(*i).is_some()))
            .collect();
        let crossings = here.iter().map(|f| {
            let mut on: Vec<(usize, BusIdx)> =
                f.on.iter().filter_map(|i| Some((place(*i)?, *i))).collect();
            on.sort_unstable();
            on.dedup();
            let sides = on.into_iter().map(|(bus, i)| Side {
                bus,
                pin: self.scl_pin(f, i),
            });
            Crossing {
                kind: f.kind,
                parts: f.parts.iter().map(|p| self.part(*p)).collect(),
                board: self.board_of(f.parts[0]),
                value: self.value(f.parts[0], about),
                sides: sides.collect(),
            }
        });
        let crossings: Vec<Crossing> = crossings.collect();
        let buses = order
            .iter()
            .enumerate()
            .filter_map(|(at, i)| Some(self.bus((at, *i), row(*i)?, &crossings, about)));
        BusTree {
            buses: buses.collect(),
            crossings,
        }
    }

    /// `members` from the controller outwards. Without a controller the bus with the most parts is taken for the
    /// first: a multiplexer's upstream one, mostly.
    fn order_from_controller(
        &self,
        members: &[(BusIdx, &I2cBusRow)],
        found: &[Found],
    ) -> Vec<BusIdx> {
        let buses = &self.circuit.analyses.i2c.buses;
        let has_controller = |bus: BusIdx| {
            buses[bus]
                .nodes
                .iter()
                .any(|n| matches!(n, Node::Device(p) if self.class(*p).is_programmable()))
        };
        let is_in = |bus: &BusIdx| members.iter().any(|(i, _)| i == bus);
        let mut starts: Vec<BusIdx> = members.iter().map(|(i, _)| *i).collect();
        starts.sort_by_key(|i| {
            (
                !has_controller(*i),
                std::cmp::Reverse(buses[*i].nodes.len()),
            )
        });
        let mut order: Vec<BusIdx> = Vec::new();
        for start in starts {
            let mut next = vec![start];
            while let Some(bus) = next.pop() {
                if order.contains(&bus) {
                    continue;
                }
                order.push(bus);
                let beside = found.iter().filter(|f| f.on.contains(&bus));
                let mut others: Vec<BusIdx> = beside
                    .flat_map(|f| f.on.iter().copied())
                    .filter(|i| is_in(i) && !order.contains(i))
                    .collect();
                others.reverse();
                next.extend(others);
            }
        }
        order
    }

    /// The bus `index` of the analysis, at place `at` of its tree
    fn bus(
        &self,
        (at, index): (usize, BusIdx),
        row: &I2cBusRow,
        crossings: &[Crossing],
        about: &About<'_>,
    ) -> Bus {
        let bus = &self.circuit.analyses.i2c.buses[index];
        let plugs = self.plugs([bus.scl, bus.sda]);
        let is_plug = |item: &ItemRef| {
            let mut ends = plugs.iter().flat_map(|p| &p.ends);
            ends.any(|e| e.part.item == *item)
        };
        let part = |node: &I2cNode| {
            let first = &node.parts[0];
            let known = about.parts.get(&first.item);
            let crossing = crossings.iter().position(|c| c.parts == node.parts);
            // Of a switch's channels the finding names the switch too, which shares no address itself
            let is_its_own = |c: &&Clash| crossing.is_none() || !c.over_channels;
            let mut node = node.clone();
            // Known by its pins or its address, though its class is not
            if node.kind == I2cNodeKind::Unknown
                && (node.device.is_some() || self.has_clock_pin(index, &first.item))
            {
                node.kind = I2cNodeKind::Device;
            }
            // A multiplexer answers on the bus before it, not on its channels
            let side = crossing.and_then(|c| crossings[c].sides.iter().find(|s| s.bus == at));
            if side.is_some_and(|s| s.pin.as_deref().is_some_and(is_channel)) {
                node.device = None;
            }
            BusPart {
                board: first.item.board.name.clone(),
                value: known.and_then(|p| p.value.clone()),
                class: known.and_then(|p| p.class.clone()),
                supply: known.and_then(|p| p.supply.clone()),
                is_controller: node.kind == I2cNodeKind::Device && self.is_controller(&first.item),
                crossing,
                clash: about.clashes.get(&first.item).filter(is_its_own).cloned(),
                node,
            }
        };
        let mut lines = self.members(bus.scl);
        lines.extend(self.members(bus.sda));
        let mut boards: Vec<String> = Vec::new();
        for (board, _) in self.circuit.members(bus.scl) {
            let name = self.board_name(*board);
            if !boards.contains(&name) {
                boards.push(name);
            }
        }
        Bus {
            row: row.clone(),
            lines,
            boards,
            pull_up_board: bus.pull_up.map(|p| self.board_of(p.scl)),
            parts: (row.nodes.iter())
                .filter(|n| !is_plug(&n.parts[0].item))
                .map(part)
                .collect(),
            plugs,
        }
    }

    /// The connector pairs that both lines run through
    fn plugs(&self, lines: [NetId; 2]) -> Vec<Plug> {
        let design = &self.selected.snapshot.design;
        let board = self.circuit.on();
        let is_on = |part: PartId| {
            let on = better_erc::analysis::graph::part_nets(board, part);
            lines.iter().all(|n| on.contains(n))
        };
        let links = design.links.iter().filter_map(|link| {
            let end = |(board, part)| {
                let part = self.circuit.part(board, part)?;
                is_on(part).then(|| PlugEnd {
                    part: self.part(part),
                    board: self.board_name(board),
                })
            };
            Some(Plug {
                ends: [end(link.a)?, end(link.b)?],
            })
        });
        links.collect()
    }

    /// Whether a part leads from one bus to the others it is on: by its class, or by pins named as the channels of an
    /// I2C switch, `SC0` beside `SCL`
    fn is_multiplexer(&self, part: PartId, on: &[BusIdx]) -> bool {
        if on.len() < 2 {
            return false;
        }
        let pins: Vec<String> = on
            .iter()
            .filter_map(|i| self.scl_pin_of(part, *i))
            .collect();
        let channels = pins.iter().filter(|p| is_channel(p)).count();
        self.class(part).is_translator()
            || (pins.iter().any(|p| p == "SCL") && channels + 1 == on.len())
    }

    fn is_controller(&self, item: &ItemRef) -> bool {
        let part = self.part_id(item);
        part.is_some_and(|p| self.class(p).is_programmable())
    }

    /// Whether the part's pin on the bus's SCL is called that
    fn has_clock_pin(&self, bus: BusIdx, item: &ItemRef) -> bool {
        let pin = self.part_id(item).and_then(|p| self.scl_pin_of(p, bus));
        pin.is_some_and(|p| p == "SCL")
    }

    fn part_id(&self, item: &ItemRef) -> Option<PartId> {
        match self.selected.snapshot.resolve(item)? {
            Subject::Part(board, part) => self.circuit.part(board, part),
            _ => None,
        }
    }

    fn board_of(&self, part: PartId) -> String {
        let subject = Subject::Part(self.circuit.board, part);
        self.board_name(self.circuit.origin(subject).board())
    }

    fn value(&self, part: PartId, about: &About<'_>) -> Option<String> {
        about.parts.get(&self.part(part).item)?.value.clone()
    }

    /// The name of the pin that a crossing's part has on a bus's SCL
    fn scl_pin(&self, found: &Found, bus: BusIdx) -> Option<String> {
        match found.parts[..] {
            [part] => self.scl_pin_of(part, bus),
            _ => None,
        }
    }

    fn scl_pin_of(&self, part: PartId, bus: BusIdx) -> Option<String> {
        let board = self.circuit.on();
        let scl = self.circuit.analyses.i2c.buses[bus].scl;
        let mut pins = board.part(part).pins.iter().map(|p| board.pin(*p));
        let name = &pins.find(|p| p.net == Some(scl))?.name;
        (!name.is_empty() && name != "~").then(|| name.clone())
    }
}

/// A crossing by the ids of the analyses
struct Found {
    kind: CrossingKind,
    parts: Vec<PartId>,
    on: BTreeSet<BusIdx>,
}

/// The buses that hang together with `first`
fn reached(first: BusIdx, found: &[Found]) -> BTreeSet<BusIdx> {
    let mut out = BTreeSet::from([first]);
    loop {
        let before = out.len();
        for f in found {
            if f.on.iter().any(|i| out.contains(i)) {
                out.extend(&f.on);
            }
        }
        if out.len() == before {
            return out;
        }
    }
}

/// Whether a clock pin's name is that of a switch's channel: `SC0`, `SCL1`
fn is_channel(pin: &str) -> bool {
    let number = pin.strip_prefix("SCL").or_else(|| pin.strip_prefix("SC"));
    number.is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}
