//! One bus tree as a diagram: the controller at the left, then its bus, then what is on it, and the buses behind the
//! translators further right. Every board of a linked design is a frame.

use super::query::{Bus, BusPart, BusTree, Clash, Crossing, CrossingKind, Plug, PlugEnd};
use super::words;
use crate::session::{Focus, Request};
use better_erc::Severity;
use better_erc::workspace::ItemRef;
use better_erc::workspace::query::{I2cNodeKind, Named, Supply};
use egui::Ui;
use std::collections::{BTreeMap, VecDeque};
use ve_diagram::{
    Column, Diagram, DiagramView, Edge, Flow, Frame, Item, Node, NodeId, Port, Row, State,
};

/// What joins a bus's box to a part's
const WIRES: &str = "SCL and SDA";

/// A tree's diagram and what each box stands for
pub(super) struct TreeDiagram {
    diagram: Diagram,
    items: BTreeMap<NodeId, Vec<ItemRef>>,
}

/// A bus on one board
type Segment = (usize, String);

impl TreeDiagram {
    pub(super) fn new(tree: &BusTree) -> TreeDiagram {
        let mut out = TreeDiagram {
            diagram: Diagram::new(),
            items: BTreeMap::new(),
        };
        let boards: Vec<&String> = tree.buses.iter().flat_map(|b| &b.boards).collect();
        let is_linked = boards.iter().any(|b| *b != boards[0]);
        if is_linked {
            let mut framed: Vec<&String> = Vec::new();
            for board in boards {
                if !framed.contains(&board) {
                    out.diagram.frame(
                        Frame::new(frame_id(board), board.as_str())
                            .tooltip(format!("Board {board}")),
                    );
                    framed.push(board);
                }
            }
        }
        let order = segments(tree);
        for segment in &order {
            out.bus(&tree.buses[segment.0], segment, is_linked);
        }
        for (i, bus) in tree.buses.iter().enumerate() {
            for part in &bus.parts {
                out.part(i, bus, part, is_linked);
            }
            for plug in &bus.plugs {
                let [a, b] = &plug.ends;
                let place = |board: &String| {
                    let at = |s: &Segment| s.0 == i && s.1 == *board;
                    order.iter().position(at)
                };
                let (from, to) = match place(&a.board) <= place(&b.board) {
                    true => (a, b),
                    false => (b, a),
                };
                for end in [from, to] {
                    let node = Node::new(part_id(&end.part), end.part.name.as_str())
                        .row(Row::new(
                            "connector",
                            format!("to {}", other(plug, end).part.name),
                        ))
                        .tooltip("Plugged into the connector of the other board");
                    out.node(
                        lit(node, bus),
                        &end.board,
                        is_linked,
                        vec![end.part.item.clone()],
                    );
                }
                let (from_id, to_id) = (part_id(&from.part), part_id(&to.part));
                out.wire(bus, segment_id(&(i, from.board.clone())), from_id.clone());
                out.wire(bus, from_id, to_id.clone());
                out.wire(bus, to_id, segment_id(&(i, to.board.clone())));
            }
        }
        for crossing in &tree.crossings {
            out.crossing(tree, crossing, &order, is_linked);
        }
        out
    }

    /// Draws it in `view`, lit and selected as in the other views
    pub(super) fn show(
        &self,
        ui: &mut Ui,
        view: &mut DiagramView,
        focus: &Focus,
        out: &mut Vec<Request>,
    ) {
        let first = |is: &dyn Fn(&[ItemRef]) -> bool| {
            let mut found = self.items.iter().filter(|(_, items)| is(items));
            found.next().map(|(id, _)| Item::Node(id.clone()))
        };
        view.select(first(&|items| focus.selects(items)));
        if let Some(item) = first(&|items| focus.hovers(items)) {
            view.highlight(item);
        }
        let response = view.show(ui, &self.diagram);
        let items = |item: &Option<Item>| match item {
            Some(Item::Node(id)) => self.items.get(id).cloned(),
            _ => None,
        };
        if let Some(hovered) = items(&response.hovered) {
            out.push(Request::Hover(hovered));
        }
        if let Some(clicked) = items(&response.clicked) {
            let adds = ui.input(|i| i.modifiers.command);
            out.push(match adds {
                true => Request::Toggle(clicked),
                false => Request::Select(clicked),
            });
        }
    }

    fn node(&mut self, node: Node, board: &str, is_linked: bool, items: Vec<ItemRef>) {
        let node = match is_linked {
            true => node.frame(frame_id(board)),
            false => node,
        };
        self.items.insert(node.id.clone(), items);
        self.diagram.node(node);
    }

    fn wire(&mut self, bus: &Bus, from: String, to: String) {
        let edge = Edge::new(from, to)
            .flow(flow(bus))
            .state(state(bus))
            .tooltip(format!("{WIRES} of {}", bus.row.name));
        self.diagram.edge(edge);
    }

    /// The box of a bus on one board
    fn bus(&mut self, bus: &Bus, segment: &Segment, is_linked: bool) {
        let mut node = Node::new(segment_id(segment), bus.row.name.as_str())
            .tooltip(format!("{}, {}", bus.row.scl.name, bus.row.sda.name));
        node = lit(node, bus);
        let here = bus.pull_up_board.as_ref().unwrap_or(&bus.boards[0]);
        if segment.1 == *here {
            node = match &bus.row.pull_up {
                Some(pull_up) => {
                    let value = words::pull_up_value(pull_up);
                    let parts = words::names([&pull_up.scl, &pull_up.sda]);
                    let volts = match pull_up.volts {
                        Some(v) => Row::new("rail voltage", format!("{v} V")),
                        None => Row::new("rail voltage", "—")
                            .tooltip("Neither the rail's name nor the project file states it."),
                    };
                    node.row(
                        Row::new("pull-ups", value.unwrap_or_else(|| "—".to_owned()))
                            .tooltip(format!("{parts}, from SCL and SDA")),
                    )
                    .row(
                        Row::new("to", words::own_name(&pull_up.rail))
                            .tooltip(pull_up.rail.name.as_str()),
                    )
                    .row(volts)
                }
                None => node.row(Row::new("pull-ups", "—").tooltip(words::no_pull_up(&bus.row))),
            };
            if !bus.row.redundant_pull_ups.is_empty() {
                node = node.row(
                    Row::new("more pull-ups", words::names(&bus.row.redundant_pull_ups))
                        .tooltip("Resistors to the same rail besides the pair"),
                );
            }
        }
        // Boxes of their own would push the devices apart
        for (kind, label) in [
            (I2cNodeKind::TestPoint, "test points"),
            (I2cNodeKind::Unknown, "other parts"),
        ] {
            let is_here = |p: &&BusPart| p.node.kind == kind && p.board == segment.1;
            let parts = bus.parts.iter().filter(is_here);
            let names = words::names(parts.flat_map(|p| &p.node.parts));
            if !names.is_empty() {
                node = node.row(Row::new(label, names));
            }
        }
        self.node(node, &segment.1, is_linked, bus.lines.clone());
    }

    /// The box of a device or a connector
    fn part(&mut self, index: usize, bus: &Bus, part: &BusPart, is_linked: bool) {
        let is_boxed = matches!(part.node.kind, I2cNodeKind::Device | I2cNodeKind::Connector);
        if part.crossing.is_some() || !is_boxed {
            return;
        }
        let named = &part.node.parts[0];
        // A controller of two buses is one box
        let id = part_id(named);
        let segment = segment_id(&(index, part.board.clone()));
        let is_connector = part.node.kind == I2cNodeKind::Connector;
        if !self.items.contains_key(&NodeId::from(id.as_str())) {
            let mut node = Node::new(id.as_str(), named.name.as_str());
            let address = part.node.device.as_ref();
            let written = address.and_then(words::address);
            node = match (written, address) {
                (Some(text), Some(device)) => {
                    node.row(Row::new("address", text).tooltip(words::address_help(device)))
                }
                _ if is_connector => node.row(Row::new("connector", "off the board")),
                _ if part.is_controller => {
                    node.row(Row::new("role", "controller").tooltip(words::CONTROLLER))
                }
                _ => node.row(Row::new("address", "—").tooltip(words::NO_ADDRESS)),
            };
            if let Some(value) = &part.value {
                node = node.row(Row::new("part", value.as_str()));
            }
            node = match is_connector {
                true => lit(node, bus).column(Column::Last),
                false => powered(node, part),
            };
            if let Some(clash) = &part.clash {
                node = node.state(clashing(clash));
            }
            self.node(node, &part.board, is_linked, vec![named.item.clone()]);
        }
        match part.is_controller {
            true => self.wire(bus, id, segment),
            false => self.wire(bus, segment, id),
        }
    }

    /// The box between buses
    fn crossing(
        &mut self,
        tree: &BusTree,
        crossing: &Crossing,
        order: &[Segment],
        is_linked: bool,
    ) {
        let id = crossing_id(crossing);
        let mut clashes = None;
        let mut node = Node::new(id.as_str(), words::names(&crossing.parts))
            .row(Row::new("role", crossing.kind.name()));
        if let Some(value) = &crossing.value {
            node = node.row(Row::new("part", value.as_str()));
        }
        // The address of a multiplexer is on the bus before it
        let itself = tree.buses.iter().flat_map(|b| &b.parts);
        for part in itself.filter(|p| p.node.parts == crossing.parts) {
            if let Some(device) = &part.node.device
                && let Some(address) = words::address(device)
            {
                node = node.row(Row::new("address", address).tooltip(words::address_help(device)));
            }
            if let Some(clash) = &part.clash {
                clashes = Some(clash);
            }
        }
        let place = |bus: usize| {
            let at = |s: &Segment| s.0 == bus && s.1 == crossing.board;
            order.iter().position(at)
        };
        let mut sides: Vec<_> = crossing.sides.iter().collect();
        sides.sort_by_key(|s| place(s.bus));
        if sides.len() < 2 {
            node = node.tooltip("Its other bus is on no board in scope");
        }
        let has_ports = crossing.kind == CrossingKind::Multiplexer;
        let mut wires = Vec::new();
        for (i, side) in sides.iter().enumerate() {
            let port = side.pin.clone().filter(|_| has_ports);
            if let Some(port) = &port {
                node = node.port(match i {
                    0 => Port::left(port.as_str()),
                    _ => Port::right(port.as_str()),
                });
            }
            wires.push((side.bus, port));
        }
        if let Some(first) = sides.first() {
            node = lit(node, &tree.buses[first.bus]);
        }
        if let Some(clash) = clashes {
            node = node.state(clashing(clash));
        }
        let items = crossing.parts.iter().map(|p| p.item.clone()).collect();
        self.node(node, &crossing.board, is_linked, items);
        for (i, (index, port)) in wires.into_iter().enumerate() {
            let bus = &tree.buses[index];
            let segment = segment_id(&(index, crossing.board.clone()));
            let edge = match (i, port) {
                (0, Some(port)) => Edge::new(segment, (id.clone(), port)),
                (0, None) => Edge::new(segment, id.clone()),
                (_, Some(port)) => Edge::new((id.clone(), port), segment),
                (_, None) => Edge::new(id.clone(), segment),
            };
            self.diagram.edge(
                edge.flow(flow(bus))
                    .state(state(bus))
                    .tooltip(format!("{WIRES} of {}", bus.row.name)),
            );
        }
    }
}

/// The buses on each of their boards, from the controller outwards
fn segments(tree: &BusTree) -> Vec<Segment> {
    let mut starts: Vec<Segment> = Vec::new();
    for (i, bus) in tree.buses.iter().enumerate() {
        starts.extend(bus.boards.iter().map(|b| (i, b.clone())));
    }
    let has_controller = |(i, board): &Segment| {
        let mut parts = tree.buses[*i].parts.iter();
        parts.any(|p| p.is_controller && p.board == *board)
    };
    starts.sort_by_key(|s| !has_controller(s));
    let mut out: Vec<Segment> = Vec::new();
    for start in starts {
        let mut next = VecDeque::from([start]);
        while let Some(at) = next.pop_front() {
            if out.contains(&at) {
                continue;
            }
            for plug in &tree.buses[at.0].plugs {
                let [a, b] = &plug.ends;
                for (near, far) in [(a, b), (b, a)] {
                    if near.board == at.1 {
                        next.push_back((at.0, far.board.clone()));
                    }
                }
            }
            let crossings = tree.crossings.iter().filter(|c| c.board == at.1);
            for crossing in crossings.filter(|c| c.sides.iter().any(|s| s.bus == at.0)) {
                next.extend(crossing.sides.iter().map(|s| (s.bus, at.1.clone())));
            }
            out.push(at);
        }
    }
    out
}

/// Whether the pull-ups hold the lines high
fn flow(bus: &Bus) -> Flow {
    let supply = bus.row.pull_up.as_ref().and_then(|p| p.supply.as_ref());
    match supply {
        Some(Supply::On) => Flow::Live,
        _ => Flow::Idle,
    }
}

fn state(bus: &Bus) -> State {
    let Some(pull_up) = &bus.row.pull_up else {
        return State::unread(words::no_pull_up(&bus.row));
    };
    let rail = &pull_up.rail.name;
    match &pull_up.supply {
        Some(Supply::On) => State::Ready,
        Some(Supply::Off { reason, .. }) => {
            State::not_now(format!("The pull-ups' rail {rail} is off: {reason}"))
        }
        Some(Supply::Unknown { reason, .. }) => State::unread(format!(
            "berc cannot tell whether the pull-ups' rail {rail} is on: {reason}"
        )),
        None => State::unread(format!("No supply of the pull-ups' rail {rail} is known.")),
    }
}

/// Lights a bus's box by its pull-ups' rail. What is not known marks the wires alone: a box without a reading shows
/// a dash in place of all it says.
fn lit(node: Node, bus: &Bus) -> Node {
    match state(bus) {
        State::Unread(_) => node,
        state => node.flow(flow(bus)).state(state),
    }
}

/// Lights a device's box by its supply
fn powered(node: Node, part: &BusPart) -> Node {
    let unknown = |why: &str| Row::new("supply", "—").tooltip(why);
    match &part.supply {
        Some(Supply::On) => node.flow(Flow::Live),
        Some(Supply::Off { reason, .. }) => node
            .flow(Flow::Idle)
            .state(State::not_now(format!("Its supply is off: {reason}"))),
        Some(Supply::Unknown { reason, .. }) => node.row(unknown(&format!(
            "berc cannot tell whether its supply is on: {reason}"
        ))),
        None => node.row(unknown(words::NO_SUPPLY)),
    }
}

fn clashing(clash: &Clash) -> State {
    match clash.severity {
        Severity::Error => State::trouble("same address", clash.message.as_str()),
        _ => State::warning("same address", clash.message.as_str()),
    }
}

/// The other end of a plug
fn other<'a>(plug: &'a Plug, end: &PlugEnd) -> &'a PlugEnd {
    let [a, b] = &plug.ends;
    match a.part.item == end.part.item {
        true => b,
        false => a,
    }
}

fn frame_id(board: &str) -> String {
    format!("board {board}")
}

fn segment_id((bus, board): &Segment) -> String {
    format!("bus {bus} {board}")
}

fn part_id(part: &Named) -> String {
    format!("part {}", part.item)
}

fn crossing_id(crossing: &Crossing) -> String {
    let parts: Vec<String> = crossing.parts.iter().map(|p| p.item.to_string()).collect();
    format!("crossing {}", parts.join(" "))
}
