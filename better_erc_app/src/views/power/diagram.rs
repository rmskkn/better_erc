//! The power maps as a diagram: which node, wire and switch stands for what.

use super::backfeed::{Backfeed, Fed};
use super::query::{
    At, Click, Output, Part, Position, PowerMap, Rail, Source, Switch as Contact, bare, board_of,
};
use better_erc::analysis::feed::SourceKind;
use better_erc::workspace::query::{Named, Supply};
use better_erc::workspace::{ItemRef, ProjectName};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use ve_device::{Flow, State};
use ve_diagram::{
    Arrow, Column, Diagram, Edge, EdgeId, Frame, FrameId, Item, Node, NodeId, Port, PortPlace, Row,
    Style, Switch,
};

/// With more rails than this a node starts as one line, so that the whole stays readable
const OPEN_RAILS_MAX: usize = 12;
/// The most rows a node of loads gets; more loads share a row
const LOAD_ROWS_MAX: usize = 60;
/// What stands for a value berc does not know
const DASH: &str = "—";

/// A diagram with what its items stand for
pub(super) struct Picture {
    pub(super) diagram: Diagram,
    /// What a click on a node, a wire or a frame selects
    items: HashMap<Item, Vec<ItemRef>>,
    pub(super) switches: HashMap<EdgeId, Asked>,
    pub(super) style: Style,
}

/// What the switch of a wire asks for, and of which project
#[derive(Clone, Debug)]
pub(super) struct Asked {
    pub(super) project: ProjectName,
    /// The rail behind the switch
    pub(super) rail: String,
    pub(super) click: Click,
    /// The power map it is in
    pub(super) map: usize,
}

impl Picture {
    /// The picture of `maps`; the nodes in `turned` are folded where they would be open and the other way round
    pub(super) fn new(maps: &[PowerMap], turned: &BTreeSet<String>) -> Self {
        let rails: usize = maps.iter().map(|m| m.rails.len()).sum();
        let boards: usize = maps.iter().map(|m| m.boards.len()).sum();
        let mut picture = Self {
            diagram: Diagram::new(),
            items: HashMap::new(),
            switches: HashMap::new(),
            style: if rails > OPEN_RAILS_MAX {
                Style {
                    header: 22.0,
                    node_gap: 5.0,
                    edge_gap: 7.0,
                    edge_node_gap: 5.0,
                    ..Style::default()
                }
            } else {
                Style::default()
            },
        };
        for (index, map) in maps.iter().enumerate() {
            let mut draw = Draw {
                picture: &mut picture,
                map,
                index,
                turned,
                is_compact: rails > OPEN_RAILS_MAX,
                has_frames: boards > 1,
                extra: BTreeSet::new(),
                nodes: Vec::new(),
                edges: Vec::new(),
            };
            draw.all();
            draw.finish();
        }
        picture
    }

    pub(super) fn items(&self, item: &Item) -> &[ItemRef] {
        self.items.get(item).map_or(&[], Vec::as_slice)
    }

    /// The node or wire that stands for one of `wanted`, nodes first
    pub(super) fn find(&self, wanted: impl Fn(&[ItemRef]) -> bool) -> Option<Item> {
        let nodes = self.diagram.nodes().iter();
        let mut nodes = nodes.map(|n| Item::Node(n.id.clone()));
        nodes.find(|n| wanted(self.items(n)))
    }

    /// The node of a rail
    pub(super) fn rail_node(rail: &Rail) -> Item {
        Item::Node(NodeId::from(rail_id(rail, 0).as_str()))
    }
}

fn rail_id(rail: &Rail, place: usize) -> String {
    rail.places
        .get(place)
        .map_or_else(|| rail.row.net.item.to_string(), |p| p.net.item.to_string())
}

/// Volts with up to three decimals: `3.3 V`
pub(super) fn volts(volts: f64) -> String {
    let digits = format!("{volts:.3}");
    let digits = digits.trim_end_matches('0').trim_end_matches('.');
    format!("{digits} V")
}

/// Why a rail has no supply, for all that hangs on it
fn supply_state(name: &str, supply: &Supply) -> State {
    match supply {
        Supply::On => State::Ready,
        Supply::Off { reason, .. } => State::not_now(format!("{name} is off: {reason}")),
        Supply::Unknown { reason, .. } => {
            State::unread(format!("berc cannot tell whether {name} is on: {reason}"))
        }
    }
}

fn flow(supply: &Supply) -> Flow {
    match supply {
        Supply::On => Flow::Live,
        Supply::Off { .. } | Supply::Unknown { .. } => Flow::Idle,
    }
}

struct Draw<'a> {
    picture: &'a mut Picture,
    map: &'a PowerMap,
    index: usize,
    turned: &'a BTreeSet<String>,
    /// Nodes start folded
    is_compact: bool,
    has_frames: bool,
    /// The parts drawn only because a backfeed goes through them
    extra: BTreeSet<String>,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
}

impl Draw<'_> {
    fn all(&mut self) {
        let map = self.map;
        if self.has_frames {
            for board in &map.boards {
                let id = FrameId::from(board.item.to_string().as_str());
                self.keep(Item::Frame(id.clone()), vec![board.item.clone()]);
                let frame = Frame::new(id, board.name.as_str())
                    .tooltip(format!("The supplies on board {}", board.name));
                self.picture.diagram.frame(frame);
            }
        }
        let signs = self.signs();
        for source in &map.sources {
            self.source(source, &signs);
        }
        for part in &map.parts {
            self.part(part, &signs);
        }
        for (i, rail) in map.rails.iter().enumerate() {
            self.rail(i, rail, &signs);
        }
        for path in &map.backfeeds {
            self.backfeed(path);
        }
    }

    /// Gives the nodes the ports their wires end at, and hands both over
    fn finish(self) {
        let mut ends: BTreeMap<NodeId, BTreeSet<Arc<str>>> = BTreeMap::new();
        for edge in &self.edges {
            for end in [&edge.id.from, &edge.id.to] {
                let ports = ends.entry(end.node.clone()).or_default();
                ports.extend(end.port.clone());
            }
        }
        for mut node in self.nodes {
            for port in ends.remove(&node.id).unwrap_or_default() {
                node = match &*port {
                    "in" => node.port(Port::left(port).at(PortPlace::Title)),
                    "out" => node.port(Port::right(port).at(PortPlace::Title)),
                    "fed back" => node.port(Port::left(port).at(PortPlace::Row(0))),
                    "feeds back" => node.port(Port::right(port).at(PortPlace::Row(0))),
                    // The pins of a connector have theirs already
                    _ => node,
                };
            }
            self.picture.diagram.node(node);
        }
        for edge in self.edges {
            self.picture.diagram.edge(edge);
        }
    }

    fn keep(&mut self, item: Item, items: Vec<ItemRef>) {
        self.picture.items.insert(item, items);
    }

    fn add(&mut self, node: Node, on: &ItemRef, items: Vec<ItemRef>) {
        let node = if self.has_frames {
            node.frame(board_of(on).to_string().as_str())
        } else {
            node
        };
        self.keep(Item::Node(node.id.clone()), items);
        self.nodes.push(node);
    }

    fn wire(&mut self, edge: Edge, items: Vec<ItemRef>) {
        self.keep(Item::Edge(edge.id.clone()), items);
        self.edges.push(edge);
    }

    fn is_folded(&self, id: &str) -> bool {
        self.is_compact != self.turned.contains(id)
    }

    /// The warnings of findings that name no path, by the item that gets the sign
    fn signs(&self) -> BTreeMap<ItemRef, String> {
        let mut signs: BTreeMap<ItemRef, String> = BTreeMap::new();
        for path in self.map.backfeeds.iter().filter(|p| p.to.is_empty()) {
            for item in &path.about {
                let item = match self.map.find_rail(item) {
                    Some(at) => self.map.place(at).net.item.clone(),
                    None => item.clone(),
                };
                let text = signs.entry(item).or_default();
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&told(path));
            }
        }
        signs
    }

    fn source(&mut self, source: &Source, signs: &BTreeMap<ItemRef, String>) {
        let id = source_id(source);
        let is_out = !source.wires.is_empty()
            && source
                .wires
                .iter()
                .all(|(_, s)| s.position == Position::Open);
        let kind = match source.kind {
            SourceKind::Battery => "battery",
            _ => "connector",
        };
        let name = bare(&source.part);
        let mut about = format!("Power enters at {name}, a {kind}");
        if let Some(value) = &source.value {
            about = format!("{about}: {value}");
        }
        let mut node = Node::new(id.as_str(), format!("{name} {kind}"))
            .column(Column::First)
            .flow(if is_out { Flow::Idle } else { Flow::Live })
            .tooltip(about);
        if is_out {
            let state = self.map.state.as_deref().unwrap_or("this state");
            node = node.state(State::not_now(format!("{name} is absent in {state}")));
        } else if let Some(sign) = signs.get(&source.part.item) {
            node = node.state(State::warning("backfeed", sign.as_str()));
        }
        self.add(node, &source.part.item, vec![source.part.item.clone()]);
        for (to, switch) in &source.wires {
            let rail = self.map.rail(*to);
            let edge = Edge::new((id.as_str(), "out"), (self.rail_id(*to).as_str(), "in"));
            let edge = self.switched(
                edge,
                switch,
                *to,
                if is_out { Flow::Idle } else { Flow::Live },
            );
            let edge = edge.tooltip(format!("{name} brings {}", rail.row.net.name));
            self.wire(edge, vec![source.part.item.clone()]);
        }
    }

    fn rail_id(&self, at: At) -> String {
        rail_id(self.map.rail(at), at.1)
    }

    /// Puts a switch into the wire to a rail; `flow` is what the wire carries before the switch
    fn switched(&mut self, edge: Edge, switch: &Contact, to: At, flow: Flow) -> Edge {
        let rail = self.map.rail(to);
        self.picture.switches.insert(
            edge.id.clone(),
            Asked {
                project: self.map.project.clone(),
                rail: rail.row.net.name.clone(),
                click: switch.click.clone(),
                map: self.index,
            },
        );
        let edge = edge.flow(flow).switch(match switch.position {
            Position::Closed => Switch::Closed,
            Position::Open => Switch::Open,
            Position::Unknown => Switch::Unknown,
        });
        match (&switch.click, switch.position) {
            (Click::Nothing(why), Position::Unknown) => edge.state(State::unread(why.as_str())),
            (Click::Nothing(why), Position::Open) => edge.state(State::not_now(why.as_str())),
            // A wire that carries power keeps its colour: a click says why
            _ => edge,
        }
    }

    fn part(&mut self, part: &Part, signs: &BTreeMap<ItemRef, String>) {
        let id = part.part.item.to_string();
        let name = bare(&part.part);
        let mut about = format!("{name}, a {}", part.kind);
        if let Some(value) = &part.value {
            about = format!("{about}: {value}");
        }
        for output in &part.outputs {
            let (from, to) = (self.map.rail(output.from), self.map.rail(output.to));
            about = format!(
                "{about}\n{} to {}: {}",
                from.row.net.name, to.row.net.name, output.because
            );
        }
        let mut node = Node::new(id.as_str(), format!("{name} {}", part.kind)).tooltip(about);
        if let Some(state) = self.part_down(part) {
            node = node.state(state);
        } else if let Some(sign) = signs.get(&part.part.item) {
            node = node.state(State::warning("backfeed", sign.as_str()));
        }
        let rows = self.part_rows(part);
        if !rows.is_empty() {
            let is_folded = self.is_folded(&id);
            node = rows.into_iter().fold(node.folded(is_folded), Node::row);
        }
        self.add(node, &part.part.item, vec![part.part.item.clone()]);
        // A charger feeds its battery and is fed by it: one wire both ways, no loop
        let is_fed = |at: &At| part.outputs.iter().any(|o| o.to == *at);
        let has_other = part.inputs.iter().any(|i| !is_fed(i));
        let inputs = part.inputs.iter().filter(|i| !(has_other && is_fed(i)));
        for input in inputs {
            let supply = &self.map.rail(*input).row.supply;
            let from = self.rail_id(*input);
            let edge = Edge::new((from.as_str(), "out"), (id.as_str(), "in"));
            let rail = &self.map.rail(*input).row.net.name;
            let edge = with_supply(edge, rail, supply).tooltip(format!("{rail} feeds {name}"));
            self.wire(edge, vec![part.part.item.clone()]);
        }
        for output in &part.outputs {
            self.output(&id, part, output);
        }
    }

    fn output(&mut self, id: &str, part: &Part, output: &Output) {
        let (from, to) = (self.map.rail(output.from), self.map.rail(output.to));
        let (from, to) = (&from.row, &to.row);
        let edge = Edge::new((id, "out"), (self.rail_id(output.to).as_str(), "in"));
        let edge = match &output.switch {
            Some(switch) => self.switched(edge, switch, output.to, flow(&from.supply)),
            None => with_supply(edge, &from.net.name, &from.supply),
        };
        if let Some(known) = self.edges.iter_mut().find(|e| e.id == edge.id) {
            // Two rails feed one through the same part: the wire is as live as the better of them
            if from.supply == Supply::On {
                *known = with_supply(known.clone(), &from.net.name, &from.supply);
            }
            return;
        }
        let is_input = part.inputs.contains(&output.to) && part.inputs.len() > 1;
        let edge = if output.is_two_way || is_input {
            edge.arrow(Arrow::Both)
        } else {
            edge
        };
        let mut told = format!(
            "{} feeds {}: {}",
            bare(&part.part),
            to.net.name,
            output.because
        );
        if let Some(Contact {
            click: Click::Nothing(why),
            position: Position::Closed,
        }) = &output.switch
        {
            told = format!("{told}\nNo power state switches it off: {why}");
        }
        self.wire(edge.tooltip(told), vec![part.part.item.clone()]);
    }

    /// Why a part is down: none of the rails that feed it is on
    fn part_down(&self, part: &Part) -> Option<State> {
        let supply = |at: &At| &self.map.rail(*at).row.supply;
        let is_off = |at: &At| matches!(supply(at), Supply::Off { .. });
        if part.inputs.is_empty() || !part.inputs.iter().all(is_off) {
            return None;
        }
        let first = self.map.rail(*part.inputs.first()?);
        Some(supply_state(&first.row.net.name, &first.row.supply))
    }

    fn part_rows(&self, part: &Part) -> Vec<Row> {
        let mut rows = Vec::new();
        if part.is_converter {
            let outputs: BTreeSet<At> = part.outputs.iter().map(|o| o.to).collect();
            let inputs: BTreeSet<At> = part.inputs.iter().copied().collect();
            for (label, ats) in [("In", inputs), ("Out", outputs)] {
                let is_one = ats.len() == 1;
                if ats.is_empty() {
                    let why = format!(
                        "berc does not know the net of its {}put",
                        label.to_lowercase()
                    );
                    rows.push(Row::new(label, DASH).tooltip(why));
                }
                for at in ats {
                    let rail = self.map.rail(at);
                    let label = if is_one {
                        label.to_owned()
                    } else {
                        format!("{label} {}", rail.row.net.name)
                    };
                    rows.push(volts_row(&label, rail));
                }
            }
        }
        for enable in &part.enables {
            let value = enable.driven_by.as_deref().unwrap_or(DASH);
            let about = format!("{} {}: {}", bare(&enable.pin), enable.label, enable.because);
            rows.push(Row::new(enable.label.as_str(), value).tooltip(about));
        }
        rows
    }

    fn rail(&mut self, index: usize, rail: &Rail, signs: &BTreeMap<ItemRef, String>) {
        let row = &rail.row;
        let state = supply_state(&row.net.name, &row.supply);
        for (place, on) in rail.places.iter().enumerate() {
            let id = rail_id(rail, place);
            let is_folded = self.is_folded(&id);
            let title = match row.volts {
                Some(v) if is_folded => format!("{}  {}", on.net.name, volts(v)),
                None if is_folded => format!("{}  {DASH}", on.net.name),
                _ => on.net.name.clone(),
            };
            let mut node = Node::new(id.as_str(), title)
                .flow(flow(&row.supply))
                .folded(is_folded)
                .tooltip(rail_about(rail));
            for row in rail_rows(rail) {
                node = node.row(row);
            }
            for crossing in &rail.crossings {
                if crossing.from == place {
                    let port = Port::right(crossing.from_pins.join(", "));
                    node = node.port(port.tooltip("The connector pins it leaves this board at"));
                }
                if crossing.to == place {
                    let port = Port::left(crossing.to_pins.join(", "));
                    node = node.port(port.tooltip("The connector pins it comes to this board at"));
                }
            }
            if matches!(state, State::NotNow(_)) {
                node = node.state(state.clone());
            } else if let Some(sign) = signs.get(&on.net.item) {
                node = node.state(State::warning("backfeed", sign.as_str()));
            }
            self.add(node, &on.net.item, rail.members.clone());
            self.loads(&id, rail, on.loads.as_slice());
        }
        for crossing in &rail.crossings {
            let (from, to) = (crossing.from_pins.join(", "), crossing.to_pins.join(", "));
            let ends = [(index, crossing.from), (index, crossing.to)].map(|at| self.rail_id(at));
            let edge = Edge::new(
                (ends[0].as_str(), from.as_str()),
                (ends[1].as_str(), to.as_str()),
            );
            let edge = with_supply(edge, &row.net.name, &row.supply)
                .tooltip(format!("{} crosses from {from} to {to}", row.net.name));
            self.wire(edge, rail.members.clone());
        }
    }

    /// The loads of a rail as one node that opens to their names
    fn loads(&mut self, rail_id: &str, rail: &Rail, loads: &[Named]) {
        let Some(first) = loads.first() else {
            return;
        };
        let id = format!("loads of {rail_id}");
        let names: Vec<String> = loads.iter().map(bare).collect();
        let supply = &rail.row.supply;
        let title = match names.as_slice() {
            [one] => one.clone(),
            many => format!("{} loads", many.len()),
        };
        let mut node = Node::new(id.as_str(), title).tooltip(format!(
            "{} supplies {}",
            rail.row.net.name,
            names.join(", ")
        ));
        if names.len() > 1 {
            node = node.folded(!self.turned.contains(&id));
            for some in names.chunks(names.len().div_ceil(LOAD_ROWS_MAX)) {
                node = node.row(Row::new(some.join(", "), ""));
            }
        }
        let state = supply_state(&rail.row.net.name, supply);
        if matches!(state, State::NotNow(_)) {
            node = node.state(state);
        }
        let items: Vec<ItemRef> = loads.iter().map(|l| l.item.clone()).collect();
        self.add(node, &first.item, items.clone());
        let edge = Edge::new((rail_id, "out"), (id.as_str(), "in"));
        let edge = with_supply(edge, &rail.row.net.name, supply).tooltip(format!(
            "{} supplies {}",
            rail.row.net.name,
            names.join(", ")
        ));
        self.wire(edge, items);
    }

    fn backfeed(&mut self, path: &Backfeed) {
        let warning = State::warning("backfeed", told(path));
        for to in &path.to {
            // A rail behind another one feeds it against the layout's direction
            if let (Some(from), Fed::Rail(to)) = (path.from, to)
                && self.is_drawn(path)
            {
                let is_behind = self.is_behind(from, *to);
                let (first, last, arrow) = match (path.is_directed, is_behind) {
                    (false, _) => (from, *to, Arrow::Both),
                    (true, true) => (*to, from, Arrow::From),
                    (true, false) => (from, *to, Arrow::To),
                };
                let (first, last) = (self.rail_id(first), self.rail_id(last));
                let edge = Edge::new((first.as_str(), "feeds back"), (last.as_str(), "fed back"));
                self.warn(edge.arrow(arrow), &warning, path);
                continue;
            }
            self.through_part(path, to, &warning);
        }
    }

    /// From a rail through a part that only the backfeed draws, or from a source
    fn through_part(&mut self, path: &Backfeed, to: &Fed, warning: &State) {
        let Some(via) = &path.via else {
            return;
        };
        let source = self.map.sources.iter().find(|s| s.part.item == via.item);
        if let (Some(source), Fed::Rail(rail)) = (source, to) {
            // Every source among the parts can feed the rail: the wires it has get the sign
            for source in std::iter::once(source).chain(
                self.map
                    .sources
                    .iter()
                    .filter(|s| path.about.contains(&s.part.item)),
            ) {
                let id = source_id(source);
                let edge = Edge::new((id.as_str(), "out"), (self.rail_id(*rail).as_str(), "in"));
                if let Some(known) = self.edges.iter_mut().find(|e| e.id == edge.id) {
                    known.state = warning.clone();
                } else {
                    self.warn(edge, warning, path);
                }
            }
            return;
        }
        let from_part = self.extra(via, path);
        if let Some(from) = path.from {
            let edge = Edge::new(
                (self.rail_id(from).as_str(), "feeds back"),
                (from_part.as_str(), "in"),
            );
            self.warn(edge, warning, path);
        }
        let edge = match to {
            Fed::Rail(rail) => Edge::new(
                (from_part.as_str(), "out"),
                (self.rail_id(*rail).as_str(), "fed back"),
            ),
            Fed::Part(part) => {
                let part = self.extra(part, path);
                Edge::new((from_part.as_str(), "out"), (part.as_str(), "in"))
            }
        };
        self.warn(edge, warning, path);
    }

    /// Adds a backfeed wire; a second finding on the same way adds its text
    fn warn(&mut self, edge: Edge, warning: &State, path: &Backfeed) {
        if let Some(known) = self.edges.iter_mut().find(|e| e.id == edge.id) {
            if let (State::Warning { why, .. }, Some(more)) = (&mut known.state, warning.why())
                && !why.contains(more)
            {
                why.push('\n');
                why.push_str(more);
            }
            return;
        }
        self.wire(edge.state(warning.clone()), path.about.clone());
    }

    /// Whether the part of a path is between its two rails already
    fn is_drawn(&self, path: &Backfeed) -> bool {
        path.via.as_ref().is_none_or(|via| {
            let mut parts = self.map.parts.iter();
            parts.any(|p| p.part.item == via.item)
        })
    }

    /// Whether a part feeds `rail` from `other`
    fn is_behind(&self, rail: At, other: At) -> bool {
        let mut outputs = self.map.parts.iter().flat_map(|p| &p.outputs);
        outputs.any(|o| (o.from.0, o.to.0) == (other.0, rail.0))
    }

    /// The node of a part that no feed draws
    fn extra(&mut self, part: &Named, path: &Backfeed) -> String {
        let id = part.item.to_string();
        let source = self.map.sources.iter().find(|s| s.part.item == part.item);
        if let Some(source) = source {
            return source_id(source);
        }
        let is_drawn = self.map.parts.iter().any(|p| p.part.item == part.item);
        if !is_drawn && self.extra.insert(id.clone()) {
            let node =
                Node::new(id.as_str(), bare(part)).state(State::warning("backfeed", told(path)));
            self.add(node, &part.item, vec![part.item.clone()]);
        }
        id
    }
}

fn source_id(source: &Source) -> String {
    format!("source {}", source.part.item)
}

fn told(path: &Backfeed) -> String {
    format!("{}: {}", path.check, path.message)
}

/// A wire that hangs on a rail: grey when that is off, dotted when berc cannot tell
fn with_supply(edge: Edge, rail: &str, supply: &Supply) -> Edge {
    let state = supply_state(rail, supply);
    edge.flow(flow(supply)).state(state)
}

fn volts_row(label: &str, rail: &Rail) -> Row {
    let name = &rail.row.net.name;
    match rail.row.volts {
        Some(v) => Row::new(label, volts(v)).tooltip(name.as_str()),
        None => Row::new(label, DASH).tooltip(format!("berc does not know the voltage of {name}")),
    }
}

fn rail_rows(rail: &Rail) -> Vec<Row> {
    let row = &rail.row;
    let mut rows = vec![match row.volts {
        Some(v) => Row::new("Voltage", volts(v)).tooltip("Nominal"),
        None => Row::new("Voltage", DASH)
            .tooltip("Neither the net's name nor the project file nor a converter states it"),
    }];
    rows.push(match row.span {
        Some(s) if s.min < s.max => {
            let low = volts(s.min);
            let low = low.trim_end_matches(" V");
            Row::new("Span", format!("{low} to {}", volts(s.max))).tooltip("Lowest and highest")
        }
        _ => Row::new("Span", DASH).tooltip("No tolerance is stated"),
    });
    rows.push(match row.volts_from.as_deref() {
        Some(from) => Row::new("Stated by", stated_by(from)),
        None => Row::new("Stated by", DASH).tooltip("Nothing states its voltage"),
    });
    if let Supply::Unknown { reason, .. } = &row.supply {
        rows.push(Row::new("On", DASH).tooltip(format!("berc cannot tell: {reason}")));
    }
    rows
}

/// What states a voltage, in words
fn stated_by(kind: &str) -> &str {
    match kind {
        "sch" | "net" => "its name",
        "project" => "project file",
        "derived" => "what feeds it",
        "partdb" | "store" | "vendor" | "datasheet" | "distributor" => "part data",
        "manual" => "hand",
        other => other,
    }
}

fn rail_about(rail: &Rail) -> String {
    let row = &rail.row;
    let mut about = row.net.name.clone();
    if let Some(v) = row.volts {
        about = format!("{about}, {}", volts(v));
    }
    if rail.places.len() > 1 {
        about = format!("{about}, on {}", row.boards.join(" and "));
    }
    if let Supply::Unknown { reason, .. } = &row.supply {
        about = format!("{about}\nberc cannot tell whether it is on: {reason}");
    }
    about
}
