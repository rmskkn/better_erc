//! What the view asks: the power graph with its places on each board, the position of each switch, what a click on it
//! asks for, and the backfeed paths.

use super::backfeed::{self, Backfeed};
use crate::session::Query;
use better_erc::analysis::feed::SourceKind;
use better_erc::analysis::power_tree::ConverterKind;
use better_erc::model::{BoardId, NetId, PartClass, PartId, PinId, Subject};
use better_erc::workspace::query::{
    ConverterRow, FeedControl, FeedRow, Named, PowerGraph, PowerSourceRow, PowerStateRow, RailRow,
    Supply, SwitchOff,
};
use better_erc::workspace::{Circuit, Item, ItemRef, ProjectName, Selection, Snapshot};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// The supplies of the selected boards, linked boards as one
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PowerQuery;

impl Query for PowerQuery {
    type Answer = Vec<PowerMap>;

    fn run(&self, on: &Selection) -> Vec<PowerMap> {
        let findings = backfeed::findings(on);
        on.power()
            .into_iter()
            .filter_map(|graph| {
                let mut projects = on.projects.iter();
                let selected = projects.find(|s| s.snapshot.project == graph.project)?;
                let snapshot = &selected.snapshot;
                let first = graph.rails.first().map(|r| &r.net.item);
                let first = first.or(graph.converters.first().map(|c| &c.part.item))?;
                let circuit = snapshot.circuit(snapshot.board_of(first)?)?;
                let maker = Maker {
                    snapshot,
                    circuit,
                    graph: &graph,
                };
                let mut map = maker.map();
                map.backfeeds = backfeed::paths(&map, circuit, snapshot, &findings);
                Some(map)
            })
            .collect()
    }
}

/// A rail at one of its places: its index in [`PowerMap::rails`], and that of the place
pub(super) type At = (usize, usize);

/// The supplies of one circuit, ready to draw
#[derive(Clone, Debug, PartialEq)]
pub struct PowerMap {
    pub(super) project: ProjectName,
    pub(super) name: String,
    /// The state shown; `None`: everything on
    pub(super) state: Option<String>,
    pub(super) states: Vec<StateRow>,
    /// The boards with a rail on them
    pub(super) boards: Vec<Named>,
    pub(super) sources: Vec<Source>,
    pub(super) parts: Vec<Part>,
    pub(super) rails: Vec<Rail>,
    pub(super) backfeeds: Vec<Backfeed>,
}

/// A power state, and the rails it takes away
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct StateRow {
    pub(super) name: String,
    pub(super) off: Vec<String>,
}

/// A connector or battery that brings power
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Source {
    pub(super) part: Named,
    pub(super) kind: SourceKind,
    pub(super) value: Option<String>,
    pub(super) wires: Vec<(At, Switch)>,
}

/// A part between two rails
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Part {
    pub(super) part: Named,
    /// `buck`, `diode`
    pub(super) kind: String,
    pub(super) value: Option<String>,
    /// Makes one voltage from another: it shows both
    pub(super) is_converter: bool,
    pub(super) inputs: Vec<At>,
    pub(super) outputs: Vec<Output>,
    pub(super) enables: Vec<Enable>,
}

/// A wire from a part to the rail it feeds
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Output {
    pub(super) from: At,
    pub(super) to: At,
    /// Passes power either way
    pub(super) is_two_way: bool,
    /// `None`: nothing in the circuit opens it
    pub(super) switch: Option<Switch>,
    /// What says when it passes power
    pub(super) because: String,
}

/// The pin that switches a part, and what drives it
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Enable {
    pub(super) pin: Named,
    /// The pin's name (`EN`)
    pub(super) label: String,
    /// `None`: berc cannot tell, [`Enable::because`] says why
    pub(super) driven_by: Option<String>,
    pub(super) because: String,
}

/// A switch in a wire
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Switch {
    pub(super) position: Position,
    pub(super) click: Click,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Position {
    Closed,
    Open,
    Unknown,
}

/// What a click on a switch asks for
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Click {
    /// One of these power states, the best first; never empty
    States(Vec<String>),
    EverythingOn,
    /// Nothing, and why
    Nothing(String),
}

/// A rail at its places
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Rail {
    pub(super) row: RailRow,
    /// The net on every board it runs over, one per place
    pub(super) members: Vec<ItemRef>,
    pub(super) places: Vec<Place>,
    pub(super) crossings: Vec<Crossing>,
}

/// A rail on one board
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Place {
    /// With the name the board itself gives it
    pub(super) net: Named,
    /// The parts it supplies there but for those drawn for themselves
    pub(super) loads: Vec<Named>,
}

/// The connector pins at which a rail goes from one place to another
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Crossing {
    pub(super) from: usize,
    pub(super) to: usize,
    /// `J3.1`, one for each pair of pins
    pub(super) from_pins: Vec<String>,
    pub(super) to_pins: Vec<String>,
}

impl PowerMap {
    /// The parts that feed a rail, sources first
    pub(super) fn fed_by(&self, rail: usize) -> Vec<&Named> {
        let sources = self.sources.iter();
        let sources = sources.filter(|s| s.wires.iter().any(|(at, _)| at.0 == rail));
        let parts = self.parts.iter();
        let parts = parts.filter(|p| p.outputs.iter().any(|o| o.to.0 == rail));
        let parts = parts.map(|p| &p.part);
        sources.map(|s| &s.part).chain(parts).collect()
    }

    pub(super) fn rail(&self, at: At) -> &Rail {
        &self.rails[at.0]
    }

    pub(super) fn place(&self, at: At) -> &Place {
        &self.rails[at.0].places[at.1]
    }

    /// The rail of a net, by any of its members
    pub(super) fn find_rail(&self, net: &ItemRef) -> Option<At> {
        self.rails.iter().enumerate().find_map(|(i, rail)| {
            let place = rail.members.iter().position(|m| m == net)?;
            Some((i, place))
        })
    }
}

/// The name of an item without its board: the board's frame says it
pub(super) fn bare(named: &Named) -> String {
    match &named.item.item {
        Item::Part(part) => part.name.clone(),
        Item::Pin { part, pin } => format!("{}.{}", part.name, pin.name),
        Item::Net(net) => net.name.clone(),
        _ => named.name.clone(),
    }
}

/// `text` of a fact without the word of what states it (`derived U1.3 (EN) follows +5V`)
fn reason(text: &str) -> &str {
    text.split_once(' ').map_or(text, |(_, rest)| rest)
}

struct Maker<'a> {
    snapshot: &'a Snapshot,
    circuit: &'a Circuit,
    graph: &'a PowerGraph,
}

impl Maker<'_> {
    fn map(&self) -> PowerMap {
        let graph = self.graph;
        let mut map = PowerMap {
            project: graph.project.clone(),
            name: graph.name.clone(),
            state: self.chosen().map(|s| s.name.clone()),
            states: self.states(),
            boards: Vec::new(),
            sources: Vec::new(),
            parts: Vec::new(),
            rails: graph.rails.iter().map(|r| self.rail(r)).collect(),
            backfeeds: Vec::new(),
        };
        map.sources = graph.sources.iter().map(|s| self.source(&map, s)).collect();
        map.parts = self.parts(&map);
        self.cross(&mut map);
        self.sort_loads(&mut map);
        map.boards = self.boards(&map);
        map
    }

    /// The state shown when it is not that with everything on
    fn chosen(&self) -> Option<&PowerStateRow> {
        let name = self.graph.state.as_ref()?;
        let others = self.graph.states.get(1..).unwrap_or_default();
        others.iter().find(|s| s.name == *name)
    }

    /// Whether the state shown is one of the project file: that says which rails are off, not which switches are open
    fn is_given(&self) -> bool {
        let state = self.circuit.state(self.graph.state.as_deref());
        state.is_some_and(|s| s.source.is_some())
    }

    fn states(&self) -> Vec<StateRow> {
        let Some((all_on, others)) = self.circuit.states().split_first() else {
            return Vec::new();
        };
        let rails = &self.circuit.analyses.power.rails;
        let row = |state: &better_erc::analysis::power_states::PowerState| {
            let off = rails
                .keys()
                .filter(|n| state.is_off(**n) && !all_on.is_off(**n));
            StateRow {
                name: state.name.clone(),
                off: off
                    .map(|n| self.circuit.on().net(*n).name.clone())
                    .collect(),
            }
        };
        others.iter().map(row).collect()
    }

    fn rail(&self, row: &RailRow) -> Rail {
        let members: Vec<ItemRef> = self
            .members(&row.net.item)
            .iter()
            .filter_map(|(b, n)| self.snapshot.item(Subject::Net(*b, *n)))
            .collect();
        let place = |item: &ItemRef| Place {
            net: Named {
                item: item.clone(),
                name: match &item.item {
                    Item::Net(net) => net.name.clone(),
                    _ => row.net.name.clone(),
                },
            },
            loads: Vec::new(),
        };
        Rail {
            places: members.iter().map(place).collect(),
            members,
            row: row.clone(),
            crossings: Vec::new(),
        }
    }

    /// The nets that a net of the circuit joins
    fn members(&self, net: &ItemRef) -> &[(BoardId, NetId)] {
        match self.snapshot.resolve(net) {
            Some(Subject::Net(board, net)) => self
                .circuit
                .net(board, net)
                .map_or(&[], |net| self.circuit.members(net)),
            _ => &[],
        }
    }

    /// Where a part meets a rail: at the net its pin is on, on its own board
    fn at(&self, map: &PowerMap, net: &Named, part: &Named) -> Option<At> {
        let (rail, _) = map.find_rail(&net.item)?;
        let members = &map.rails[rail].members;
        let nets: BTreeSet<ItemRef> = match self.snapshot.resolve(&part.item) {
            Some(Subject::Part(board, part)) => {
                let on = self.snapshot.design.board(board);
                let nets = on.part(part).pins.iter().filter_map(|p| on.pin(*p).net);
                nets.filter_map(|n| self.snapshot.item(Subject::Net(board, n)))
                    .collect()
            }
            _ => BTreeSet::new(),
        };
        let met = members.iter().position(|m| nets.contains(m));
        let near = || members.iter().position(|m| m.board == part.item.board);
        Some((rail, met.or_else(near).unwrap_or(0)))
    }

    fn value(&self, part: &Named) -> Option<String> {
        let (board, id) = self.part(part)?;
        let text = self
            .circuit
            .view()
            .value_text(self.circuit.part(board, id)?)?;
        (!matches!(text.trim(), "" | "~")).then(|| text.to_owned())
    }

    fn part(&self, part: &Named) -> Option<(BoardId, PartId)> {
        match self.snapshot.resolve(&part.item)? {
            Subject::Part(board, part) => Some((board, part)),
            _ => None,
        }
    }

    fn class(&self, part: &Named) -> Option<PartClass> {
        let (board, id) = self.part(part)?;
        let id = self.circuit.part(board, id)?;
        Some(self.circuit.analyses.classes.get(id))
    }

    fn source(&self, map: &PowerMap, row: &PowerSourceRow) -> Source {
        let is_out = self.chosen().is_some_and(|s| s.absent.contains(&row.part));
        let wires = row.rails.iter().filter_map(|net| {
            let at = self.at(map, net, &row.part)?;
            let position = match self.is_given() {
                true => self.given_position(None, net, &row.part),
                false if is_out => Position::Open,
                false => Position::Closed,
            };
            let opens = |s: &PowerStateRow| s.absent.contains(&row.part);
            let click = self.click(map, at, position, opens);
            Some((at, Switch { position, click }))
        });
        Source {
            wires: wires.collect(),
            part: row.part.clone(),
            kind: row.kind,
            value: self.value(&row.part),
        }
    }

    /// The states that open a switch; those that take its rail away some other way when none does
    fn click(
        &self,
        map: &PowerMap,
        to: At,
        position: Position,
        opens: impl Fn(&PowerStateRow) -> bool,
    ) -> Click {
        if position == Position::Open && self.chosen().is_some() {
            return Click::EverythingOn;
        }
        match &map.rail(to).row.switch_off {
            SwitchOff::Impossible { reason } => Click::Nothing(reason.clone()),
            SwitchOff::Possible { states } => {
                let row = |name: &String| self.graph.states.iter().find(|s| s.name == *name);
                let own = states.iter().filter(|s| row(s).is_some_and(&opens));
                let own: Vec<String> = own.cloned().collect();
                Click::States(if own.is_empty() { states.clone() } else { own })
            }
        }
    }

    fn parts(&self, map: &PowerMap) -> Vec<Part> {
        let mut parts: Vec<Part> = Vec::new();
        for row in &self.graph.converters {
            let part = self.converter(map, row);
            // A charger has a row per output
            match parts.iter_mut().find(|p| p.part.item == part.part.item) {
                Some(known) => known.inputs.extend(part.inputs),
                None => parts.push(part),
            }
        }
        for feed in &self.graph.feeds {
            let (Some(from), Some(to)) = (
                self.at(map, &feed.from, &feed.part),
                self.at(map, &feed.to, &feed.part),
            ) else {
                continue;
            };
            let place = parts
                .iter()
                .position(|p| p.part.item == feed.part.item)
                .unwrap_or_else(|| {
                    parts.push(self.plain(&feed.part));
                    parts.len() - 1
                });
            let part = &mut parts[place];
            let back = part
                .outputs
                .iter_mut()
                .find(|o| (o.from, o.to) == (to, from));
            if let Some(back) = back {
                back.is_two_way = true;
                if self.is_fed_without(&feed.from, &feed.part)
                    && !self.is_fed_without(&feed.to, &feed.part)
                {
                    (back.from, back.to) = (from, to);
                }
                continue;
            }
            if part.outputs.iter().any(|o| (o.from, o.to) == (from, to)) {
                continue;
            }
            if !part.inputs.contains(&from) {
                part.inputs.push(from);
            }
            part.outputs.push(Output {
                from,
                to,
                is_two_way: false,
                switch: self.switch(map, feed, to),
                because: reason(&feed.because).to_owned(),
            });
            if let Some(pin) = &feed.enable {
                let enable = self.enable(pin, feed);
                match part.enables.iter_mut().find(|e| e.pin.item == pin.item) {
                    Some(known) => *known = enable,
                    None => part.enables.push(enable),
                }
            }
        }
        for part in &mut parts {
            // A two-way part's direction is known only after all its feeds
            let outputs = &part.outputs;
            if !part.is_converter {
                part.inputs = outputs.iter().map(|o| o.from).collect();
            }
            part.inputs.sort_unstable();
            part.inputs.dedup();
        }
        parts
    }

    /// Whether something else than `part` brings a net up
    fn is_fed_without(&self, net: &Named, part: &Named) -> bool {
        let sources = &self.graph.sources;
        sources.iter().any(|s| s.rails.contains(net))
            || self
                .graph
                .feeds
                .iter()
                .any(|f| f.to == *net && f.part != *part)
    }

    fn converter(&self, map: &PowerMap, row: &ConverterRow) -> Part {
        let kind = match row.kind {
            ConverterKind::Linear => "linear regulator",
            ConverterKind::Buck => "buck",
            ConverterKind::Boost => "boost",
            ConverterKind::BuckBoost => "buck-boost",
            ConverterKind::Switching => "switching converter",
            ConverterKind::Charger => "charger",
            ConverterKind::LoadSwitch => "load switch",
        };
        let enable = row.enable.iter().map(|pin| Enable {
            label: self.pin_label(pin),
            pin: pin.clone(),
            driven_by: None,
            because: "its output is not known, so berc did not look for what drives it".to_owned(),
        });
        Part {
            part: row.part.clone(),
            kind: kind.to_owned(),
            value: self.value(&row.part),
            is_converter: true,
            inputs: row
                .inputs
                .iter()
                .filter_map(|net| self.at(map, net, &row.part))
                .collect(),
            outputs: Vec::new(),
            enables: enable.collect(),
        }
    }

    /// A diode, a fuse, a transistor
    fn plain(&self, part: &Named) -> Part {
        let class = self.class(part).filter(|c| *c != PartClass::Unknown);
        Part {
            part: part.clone(),
            kind: class.map_or_else(|| "part".to_owned(), PartClass::describe),
            value: self.value(part),
            is_converter: false,
            inputs: Vec::new(),
            outputs: Vec::new(),
            enables: Vec::new(),
        }
    }

    fn pin(&self, pin: &Named) -> Option<(BoardId, PinId)> {
        match self.snapshot.resolve(&pin.item)? {
            Subject::Pin(board, pin) => Some((board, pin)),
            _ => None,
        }
    }

    fn pin_label(&self, pin: &Named) -> String {
        let name = self.pin(pin).map(|(board, id)| {
            let on = self.snapshot.design.board(board);
            on.pin(id).name.clone()
        });
        name.filter(|n| !matches!(n.as_str(), "" | "~"))
            .unwrap_or_else(|| "Control".to_owned())
    }

    fn enable(&self, pin: &Named, feed: &FeedRow) -> Enable {
        let names = |rails: &[Named]| rails.iter().map(bare).collect::<Vec<_>>().join(", ");
        let because = reason(&feed.because);
        let driver = |driver: &Named, level: &str| {
            let label = self.pin_label(driver);
            format!("{} ({label}) {level}", bare(driver))
        };
        let driven_by = match &feed.control {
            FeedControl::High { driver: pin } => Some(driver(pin, "high")),
            FeedControl::Low { driver: pin } => Some(driver(pin, "low")),
            FeedControl::RailsOn { rails } => Some(format!("{} on", names(rails))),
            FeedControl::RailsOff { rails } => Some(format!("{} off", names(rails))),
            FeedControl::Never => Some("held off".to_owned()),
            FeedControl::Always => {
                // `U1.3 (EN) follows +12V`: the row's label says which pin
                let told = because.split_once(") ").map(|(_, rest)| rest.to_owned());
                Some(told.unwrap_or_else(|| "always on".to_owned()))
            }
            FeedControl::Unknown => None,
        };
        Enable {
            label: self.pin_label(pin),
            pin: pin.clone(),
            driven_by,
            because: because.to_owned(),
        }
    }

    fn switch(&self, map: &PowerMap, feed: &FeedRow, to: At) -> Option<Switch> {
        let position = self.position(feed)?;
        let click = match &feed.control {
            FeedControl::Never => Click::Nothing(format!("held off: {}", reason(&feed.because))),
            FeedControl::Unknown => Click::Nothing(format!(
                "berc cannot tell when it closes: {}",
                reason(&feed.because)
            )),
            control => self.click(map, to, position, |s| match control {
                FeedControl::High { driver } | FeedControl::Low { driver } => {
                    s.switched_off.contains(driver)
                }
                _ => s.unclear.contains(&feed.part),
            }),
        };
        Some(Switch { position, click })
    }

    /// Whether a feed passes power in the state shown; `None` when nothing switches it
    fn position(&self, feed: &FeedRow) -> Option<Position> {
        let is_on = |net: &Named| matches!(self.supply(net), Some(Supply::On));
        let is_off = |net: &Named| matches!(self.supply(net), Some(Supply::Off { .. }));
        let position = |closed: bool, open: bool| match (closed, open) {
            (true, _) => Position::Closed,
            (_, true) => Position::Open,
            _ => Position::Unknown,
        };
        Some(match &feed.control {
            FeedControl::Always => return None,
            FeedControl::Never => Position::Open,
            FeedControl::Unknown => Position::Unknown,
            FeedControl::RailsOn { rails } => {
                position(rails.iter().all(is_on), rails.iter().any(is_off))
            }
            FeedControl::RailsOff { rails } => {
                position(rails.iter().any(is_off), rails.iter().all(is_on))
            }
            FeedControl::High { .. } | FeedControl::Low { .. } if self.is_given() => {
                self.given_position(Some(&feed.from), &feed.to, &feed.part)
            }
            FeedControl::High { driver } | FeedControl::Low { driver } => {
                let opened = self
                    .chosen()
                    .is_some_and(|s| s.switched_off.contains(driver));
                // Off behind a rail that is on: whatever drives it lets go
                if opened || (is_on(&feed.from) && is_off(&feed.to)) {
                    Position::Open
                } else if is_on(&feed.from) && !is_on(&feed.to) {
                    Position::Unknown
                } else {
                    Position::Closed
                }
            }
        })
    }

    /// The supply of a rail in the state shown
    fn supply(&self, net: &Named) -> Option<&Supply> {
        let mut rails = self.graph.rails.iter();
        let rail = rails.find(|r| r.net.item == net.item);
        rail.map(|r| &r.supply)
    }

    /// The position of a switch of `part` in a state of the project file, as far as the rails tell it: `from` is the
    /// rail in front, `None` for a source
    fn given_position(&self, from: Option<&Named>, to: &Named, part: &Named) -> Position {
        if from.is_some_and(|f| !matches!(self.supply(f), Some(Supply::On))) {
            return Position::Unknown;
        }
        let sources = self.graph.sources.iter();
        let mut sources = sources.filter(|s| s.rails.iter().any(|r| r.item == to.item));
        let mut feeds = self.graph.feeds.iter().filter(|f| f.to.item == to.item);
        let has_other =
            sources.any(|s| s.part.item != part.item) || feeds.any(|f| f.part.item != part.item);
        match self.supply(to) {
            Some(Supply::Off { .. }) => Position::Open,
            Some(Supply::On) if !has_other => Position::Closed,
            _ => Position::Unknown,
        }
    }

    /// Finds the pins at which each rail goes from board to board, from the board that feeds it on
    fn cross(&self, map: &mut PowerMap) {
        let mut fed: BTreeSet<At> = BTreeSet::new();
        fed.extend(map.sources.iter().flat_map(|s| s.wires.iter().map(|w| w.0)));
        fed.extend(
            map.parts
                .iter()
                .flat_map(|p| p.outputs.iter().map(|o| o.to)),
        );
        for (i, rail) in map.rails.iter_mut().enumerate() {
            if rail.places.len() < 2 {
                continue;
            }
            let joins = self.joins(rail);
            let mut open: VecDeque<usize> = (0..rail.places.len())
                .filter(|p| fed.contains(&(i, *p)))
                .collect();
            if open.is_empty() {
                open.push_back(0);
            }
            let mut seen: BTreeSet<usize> = open.iter().copied().collect();
            let mut done = BTreeSet::new();
            while let Some(here) = open.pop_front() {
                for (ends, pins) in &joins {
                    let to = match *ends {
                        (a, b) if a == here => b,
                        (a, b) if b == here => a,
                        _ => continue,
                    };
                    if !done.insert(*ends) {
                        continue;
                    }
                    let (mut from_pins, mut to_pins): (Vec<_>, Vec<_>) =
                        pins.iter().cloned().unzip();
                    if ends.0 != here {
                        std::mem::swap(&mut from_pins, &mut to_pins);
                    }
                    rail.crossings.push(Crossing {
                        from: here,
                        to,
                        from_pins,
                        to_pins,
                    });
                    if seen.insert(to) {
                        open.push_back(to);
                    }
                }
            }
        }
    }

    /// The pairs of connector pins between two places of a rail
    fn joins(&self, rail: &Rail) -> BTreeMap<(usize, usize), Vec<(String, String)>> {
        let design = &self.snapshot.design;
        let place = |board: BoardId, pin: PinId| {
            let net = design.board(board).pin(pin).net?;
            let net = self.snapshot.item(Subject::Net(board, net))?;
            rail.members.iter().position(|m| *m == net)
        };
        let mut joins: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for link in &design.links {
            let ((a_board, _), (b_board, _)) = (link.a, link.b);
            for (a, b) in link.pairs(design) {
                let (Some(from), Some(to)) = (place(a_board, a), place(b_board, b)) else {
                    continue;
                };
                let names = (
                    design.board(a_board).pin_name(a),
                    design.board(b_board).pin_name(b),
                );
                if from < to {
                    joins.entry((from, to)).or_default().push(names);
                } else if to < from {
                    joins
                        .entry((to, from))
                        .or_default()
                        .push((names.1, names.0));
                }
            }
        }
        joins
    }

    /// Puts each load at its board's place, but for the parts drawn for themselves
    fn sort_loads(&self, map: &mut PowerMap) {
        let drawn: BTreeSet<&ItemRef> = map
            .sources
            .iter()
            .map(|s| &s.part.item)
            .chain(map.parts.iter().map(|p| &p.part.item))
            .collect();
        let mut loads = Vec::new();
        for rail in &map.rails {
            for load in &rail.row.loads {
                if drawn.contains(&load.item) {
                    continue;
                }
                if let Some(at) = self.at(map, &rail.row.net, load) {
                    loads.push((at, load.clone()));
                }
            }
        }
        for ((rail, place), load) in loads {
            map.rails[rail].places[place].loads.push(load);
        }
    }

    fn boards(&self, map: &PowerMap) -> Vec<Named> {
        let mut boards: Vec<Named> = Vec::new();
        let items = map.rails.iter().flat_map(|r| &r.members);
        let items = items.chain(map.parts.iter().map(|p| &p.part.item));
        for item in items {
            let board = board_of(item);
            if !boards.iter().any(|b| b.item == board) {
                boards.push(Named {
                    name: board.board.name.clone(),
                    item: board,
                });
            }
        }
        boards
    }
}

/// The board an item is on
pub(super) fn board_of(item: &ItemRef) -> ItemRef {
    ItemRef {
        item: Item::Board,
        ..item.clone()
    }
}
