//! The trace as a layered diagram: nets with what hangs at them, the parts between them, and the pins it ends at. It
//! reads the trace and the focus, and returns what the person asked for as requests.

use super::query::{Contact, Direction, Effect, End, EndSupply, Rail, Side, Through, Trace, Way};
use crate::session::{Focus, Request};
use better_erc::workspace::ItemRef;
use better_erc::workspace::query::Supply;
use egui::{Color32, Ui};
use std::collections::BTreeSet;
use ve_diagram::{
    Arrow, Column, Diagram, DiagramView, Edge, Flow, Frame, Item, Node, NodeId, Row, State,
};
use ve_theme::UiExt;

/// The most side parts a net shows before it folds them
const SIDES_MAX: usize = 4;
/// The most ends of a net drawn as boxes of their own; more fold into one
const ENDS_MAX: usize = 6;
/// The most lines of one box of folded ends: a diagram's node shows no more
const LINES_MAX: usize = 60;

/// The most parts of one row that show their values
const VALUED_MAX: usize = 2;

const START: &str = "start";
const DASH: &str = "—";

const START_HERE: &str = "Double click: start the trace here.";
const IS_START: &str = "The trace starts here.";

/// What the person asked the view for in the diagram
#[derive(Debug, PartialEq)]
pub(super) enum Asked {
    /// Follow the signal on from this net
    GoOn(ItemRef),
    /// Start at this net or pin
    Start(ItemRef),
}

/// What a box stands for
enum Target {
    /// A click selects these
    Items(Vec<ItemRef>),
    /// A click selects these, a double click starts the trace at `start`
    Start { items: Vec<ItemRef>, start: ItemRef },
    /// A click follows the signal on from this net
    GoOn(ItemRef),
    /// Several pins; only its fold mark takes a click
    Group,
}

impl Target {
    /// What a click selects
    fn items(&self) -> Option<&[ItemRef]> {
        match self {
            Target::Items(items) | Target::Start { items, .. } => Some(items),
            Target::GoOn(_) | Target::Group => None,
        }
    }
}

/// The canvas, and which boxes the person folded or opened
#[derive(Debug)]
pub(super) struct Canvas {
    view: DiagramView,
    /// The boxes that are not as they come
    flipped: BTreeSet<NodeId>,
    /// The box clicked last: both clicks of a double click have to meet the same one, as the first may move them
    clicked: Option<NodeId>,
}

impl Default for Canvas {
    fn default() -> Canvas {
        Canvas {
            view: DiagramView::new("trace").title("Signal trace"),
            flipped: BTreeSet::new(),
            clicked: None,
        }
    }
}

impl Canvas {
    /// Shows another trace whole, with its boxes as they come
    pub(super) fn reset(&mut self) {
        *self = Canvas::default();
    }

    /// Draws the trace; what the person asked for beside the requests in `out`
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        focus: &Focus,
        trace: &Trace,
        out: &mut Vec<Request>,
    ) -> Option<Asked> {
        let categories = ui.tokens().colors.cat;
        let mut drawing = Drawing {
            diagram: Diagram::new(),
            targets: Vec::new(),
            has_frames: trace.boards.len() > 1,
            net: categories[1],
            end: categories[0],
        };
        drawing.trace(trace, &self.flipped);
        let Drawing {
            diagram, targets, ..
        } = drawing;

        let place = |lit: &dyn Fn(&[ItemRef]) -> bool| {
            let mut targets = targets.iter();
            let (id, _) = targets.find(|(_, target)| target.items().is_some_and(lit))?;
            Some(Item::Node(id.clone()))
        };
        self.view.select(place(&|items| focus.selects(items)));
        if let Some(item) = place(&|items| focus.hovers(items)) {
            self.view.highlight(item);
        }
        let shown = self.view.show(ui, &diagram);
        if let Some(id) = shown.fold_clicked
            && !self.flipped.remove(&id)
        {
            self.flipped.insert(id);
        }
        let target = |item: Option<Item>| {
            let Some(Item::Node(id)) = item else {
                return None;
            };
            targets.iter().find(|(t, _)| *t == id)
        };
        if let Some(items) = target(shown.hovered).and_then(|(_, t)| t.items()) {
            out.push(Request::Hover(items.to_vec()));
        }
        let (id, target) = target(shown.clicked)?;
        let is_second = self.clicked.replace(id.clone()).as_ref() == Some(id);
        let is_double = is_second
            && ui.input(|i| {
                i.pointer
                    .button_double_clicked(egui::PointerButton::Primary)
            });
        match target {
            Target::Start { items, start } if is_double => {
                out.push(Request::Select(items.clone()));
                Some(Asked::Start(start.clone()))
            }
            Target::Items(items) | Target::Start { items, .. } => {
                let adds = ui.input(|i| i.modifiers.command);
                out.push(match adds {
                    true => Request::Toggle(items.clone()),
                    false => Request::Select(items.clone()),
                });
                None
            }
            Target::GoOn(net) => Some(Asked::GoOn(net.clone())),
            Target::Group => None,
        }
    }
}

/// The diagram while it is put together
struct Drawing {
    diagram: Diagram,
    targets: Vec<(NodeId, Target)>,
    has_frames: bool,
    /// The header of a net
    net: Color32,
    /// The header of a pin the signal ends at
    end: Color32,
}

impl Drawing {
    fn trace(&mut self, trace: &Trace, flipped: &BTreeSet<NodeId>) {
        if self.has_frames {
            for (at, board) in trace.boards.iter().enumerate() {
                let frame = Frame::new(frame(at), board.as_str());
                self.diagram.frame(frame.tooltip("Board"));
            }
        }
        if let Some(start) = &trace.start {
            let node = self.end(START, start, IS_START).column(Column::First);
            self.add(
                node,
                trace.wires[0].board,
                Target::Items(vec![start.pin.item.clone()]),
            );
            // Seen from the wire the pin is on the left, so its arrow turns round
            let arrow = match arrow(start.direction) {
                Arrow::To => Arrow::From,
                Arrow::From => Arrow::To,
                same => same,
            };
            self.wire_to_end(START, &wire(0), start, arrow);
        }
        for at in 0..trace.wires.len() {
            self.wire(trace, at, flipped);
        }
        for (at, step) in trace.steps.iter().enumerate() {
            let (from, to) = (&trace.wires[step.from], &trace.wires[step.to]);
            match &step.way {
                Way::Part(part) => {
                    let id = format!("part{at}");
                    let node = through(&id, part);
                    self.add(
                        node,
                        from.board,
                        Target::Items(vec![part.part.item.clone()]),
                    );
                    let (enters, leaves) = match part.effect {
                        Effect::OneWay { along: true } => (Arrow::To, Arrow::To),
                        Effect::OneWay { along: false } => (Arrow::From, Arrow::From),
                        _ => (Arrow::None, Arrow::None),
                    };
                    self.edge(Edge::new(wire(step.from), id.as_str()).arrow(enters));
                    self.edge(Edge::new(id.as_str(), wire(step.to)).arrow(leaves));
                }
                Way::Mated(near, far) => {
                    let ids = [format!("near{at}"), format!("far{at}")];
                    for (id, contact, board) in
                        [(&ids[0], near, from.board), (&ids[1], far, to.board)]
                    {
                        let item = contact.part.item.clone();
                        self.add(connector(id, contact), board, Target::Items(vec![item]));
                    }
                    let tooltip = format!("{} plugs into {}", near.part.name, far.part.name);
                    let mated = Edge::new(ids[0].as_str(), ids[1].as_str()).width(3.0);
                    self.edge(Edge::new(wire(step.from), ids[0].as_str()).arrow(Arrow::None));
                    self.edge(mated.arrow(Arrow::None).tooltip(tooltip));
                    self.edge(Edge::new(ids[1].as_str(), wire(step.to)).arrow(Arrow::None));
                }
            }
        }
    }

    fn add(&mut self, node: Node, board: usize, target: Target) {
        let node = match self.has_frames {
            true => node.frame(frame(board)),
            false => node,
        };
        self.targets.push((node.id.clone(), target));
        self.diagram.node(node);
    }

    fn edge(&mut self, edge: Edge) {
        self.diagram.edge(edge);
    }

    /// A net with its side parts, its ends and where it goes on
    fn wire(&mut self, trace: &Trace, at: usize, flipped: &BTreeSet<NodeId>) {
        let net = &trace.wires[at];
        let id = wire(at);
        let is_flipped = |id: &str| flipped.contains(&NodeId::from(id));
        let is_folded = (net.sides.len() > SIDES_MAX) != is_flipped(&id);
        let title = match net.sides.len() {
            count if is_folded => format!("{} with {}", net.net.name, counted(count, "side part")),
            _ => net.net.name.clone(),
        };
        let mut node = Node::new(id.as_str(), title).color(self.net).tooltip(
            match at == 0 && trace.start.is_none() {
                true => format!("Net. {IS_START}"),
                false => format!("Net. {START_HERE}"),
            },
        );
        if !net.sides.is_empty() {
            node = node.folded(is_folded);
        }
        for side in &net.sides {
            node = node.row(side_row(side));
        }
        let target = Target::Start {
            items: net.members.clone(),
            start: net.net.item.clone(),
        };
        self.add(node, net.board, target);

        if net.ends.len() > ENDS_MAX {
            for (part, ends) in net.ends.chunks(LINES_MAX).enumerate() {
                let group = format!("ends{at}.{part}");
                let title = format!("{} of {}", counted(ends.len(), "end"), net.net.name);
                let mut node = Node::new(group.as_str(), title)
                    .color(self.end)
                    .tooltip("Find one of these pins in the search field to start the trace there.")
                    .folded(!is_flipped(&group));
                for end in ends {
                    node = node.row(Row::new(end.title.as_str(), end_line(end)));
                }
                self.add(node, net.board, Target::Group);
                self.edge(Edge::new(id.as_str(), group.as_str()).arrow(Arrow::None));
            }
        } else {
            for (place, end) in net.ends.iter().enumerate() {
                let end_id = format!("end{at}.{place}");
                let node = self.end(&end_id, end, START_HERE);
                let target = Target::Start {
                    items: vec![end.pin.item.clone()],
                    start: end.pin.item.clone(),
                };
                self.add(node, net.board, target);
                self.wire_to_end(&id, &end_id, end, arrow(end.direction));
            }
        }
        if net.left > 0 {
            let more = format!("more{at}");
            let title = format!("Go on through {}", counted(net.left, "part"));
            let node = Node::new(more.as_str(), title).tooltip(
                "The trace stops here at its limit. Click to follow the signal on from this net.",
            );
            self.add(node, net.board, Target::GoOn(net.net.item.clone()));
            let edge = Edge::new(id.as_str(), more.as_str()).arrow(Arrow::None);
            self.edge(edge.dashed().tooltip("Not followed: the limit is reached"));
        }
    }

    fn wire_to_end(&mut self, from: &str, to: &str, end: &End, arrow: Arrow) {
        let edge = Edge::new(from, to).arrow(arrow);
        let supply = match &end.supply {
            EndSupply::Rail(rail) => rail.supply.as_ref(),
            _ => None,
        };
        self.edge(match supply {
            Some(Supply::Unknown { reason, .. }) => edge.state(State::unread(format!(
                "berc cannot tell whether the part has its supply: {reason}"
            ))),
            Some(Supply::Off { reason, .. }) => edge
                .flow(Flow::Idle)
                .tooltip(format!("The part is off: {reason}")),
            _ => edge,
        });
    }

    /// A pin, with `hint` on what a double click does
    fn end(&self, id: &str, end: &End, hint: &str) -> Node {
        let class = end.class.as_deref().unwrap_or("Pin");
        let mut node = Node::new(id, end.title.as_str())
            .color(self.end)
            .tooltip(format!("{class}. {hint}"));
        if let EndSupply::Rail(rail) = &end.supply {
            node = with_flow(node, std::slice::from_ref(rail));
        }
        if let Some(value) = &end.value {
            node = node.row(Row::new("part", value.as_str()));
        }
        if let Some(function) = &end.function {
            node = node.row(Row::new("pin", function.as_str()));
        }
        node = node.row(match end.direction {
            Some(direction) => Row::new("direction", direction_name(direction)),
            None => Row::new("direction", DASH)
                .tooltip("Neither the symbol nor the part data says which way the pin works."),
        });
        match &end.supply {
            EndSupply::None => node,
            EndSupply::Rail(rail) => node.row(rail_row("supply", rail)),
            EndSupply::Unknown(why) => node.row(Row::new("supply", DASH).tooltip(why.as_str())),
        }
    }
}

/// The id of a net's box
fn wire(at: usize) -> String {
    format!("net{at}")
}

fn frame(board: usize) -> String {
    format!("board{board}")
}

fn through(id: &str, part: &Through) -> Node {
    let mut node = Node::new(id, part.part.name.as_str())
        .tooltip(part.class.as_deref().unwrap_or("Part of an unknown kind"));
    node = with_flow(node, &part.rails);
    let value = part.value.as_deref();
    let value = value.map_or_else(
        || Row::new("value", DASH).tooltip("The schematic gives it no value."),
        |v| Row::new("value", v),
    );
    node = node.row(value).row(effect_row(&part.effect));
    if part.has_more_pins {
        node = node.row(Row::new(
            "pins",
            format!("{} → {}", part.pins.0, part.pins.1),
        ));
    }
    for rail in &part.rails {
        node = node.row(rail_row("supply", rail));
    }
    node
}

fn effect_row(effect: &Effect) -> Row {
    match effect {
        Effect::Series => Row::new("signal", "in series"),
        Effect::Joins => Row::new("signal", "joined"),
        Effect::AcOnly => {
            Row::new("signal", "AC only").tooltip("Changes pass, a DC level does not.")
        }
        Effect::OneWay { along: true } => Row::new("signal", "one way, →"),
        Effect::OneWay { along: false } => Row::new("signal", "one way, ←"),
        Effect::SwitchedBy(net) => Row::new("switched by", net.as_str())
            .tooltip("The signal passes while this net turns the part on."),
        Effect::Switch => {
            Row::new("signal", "switched").tooltip("It passes in one position of the switch.")
        }
        Effect::Isolates => {
            Row::new("signal", "isolated").tooltip("The signal passes, no current does.")
        }
        Effect::Level(Some(a), Some(b)) if a == b => {
            Row::new("level", format!("{} both sides", volts(Some(*a))))
        }
        Effect::Level(a, b) => {
            let row = Row::new("level", format!("{} → {}", volts(*a), volts(*b)));
            match (a, b) {
                (Some(_), Some(_)) => row,
                _ => row.tooltip("The supply of a side marked — is not known."),
            }
        }
    }
}

fn connector(id: &str, contact: &Contact) -> Node {
    let mut node =
        Node::new(id, contact.part.name.as_str()).tooltip("Connector between two boards");
    if let Some(value) = &contact.value {
        node = node.row(Row::new("part", value.as_str()));
    }
    let label = if contact.pins.len() == 1 {
        "pin"
    } else {
        "pins"
    };
    node.row(Row::new(label, contact.pins.join(", ")))
}

/// The light of a part by its rails: one that is off takes the part with it, and what is not known gives no light
fn with_flow(node: Node, rails: &[Rail]) -> Node {
    let mut supplies = rails.iter().map(|r| r.supply.as_ref());
    if supplies
        .clone()
        .any(|s| matches!(s, Some(Supply::Off { .. })))
    {
        node.flow(Flow::Idle)
    } else if !rails.is_empty() && supplies.all(|s| matches!(s, Some(Supply::On))) {
        node.flow(Flow::Live)
    } else {
        node
    }
}

/// A rail with its voltage, and `off` or a dash when it is not known to be on
fn rail_row(label: &str, rail: &Rail) -> Row {
    let line = rail_line(rail);
    match &rail.supply {
        Some(Supply::Off { reason, .. }) => Row::new(label, format!("{line}, off"))
            .tooltip(format!("Off in the chosen power state: {reason}")),
        Some(Supply::Unknown { reason, .. }) => Row::new(label, format!("{line}, on: {DASH}"))
            .tooltip(format!("berc cannot tell whether it is on: {reason}")),
        _ if rail.volts.is_none() => {
            Row::new(label, line).tooltip("No source states the rail's voltage.")
        }
        _ => Row::new(label, line),
    }
}

/// `+3V3` for a rail named after its voltage, else the name with the voltage
fn rail_line(rail: &Rail) -> String {
    match rail.is_rail {
        true => format!("{} {}", rail.name, volts(rail.volts)),
        false => rail.name.clone(),
    }
}

fn volts(volts: Option<f64>) -> String {
    match volts {
        Some(volts) => format!("{} V", (volts * 100.0).round() / 100.0),
        None => format!("{DASH} V"),
    }
}

fn side_row(side: &Side) -> Row {
    let parts = side.parts.iter().map(|(part, value)| match value {
        Some(value) => format!("{} {value}", part.name),
        None => part.name.clone(),
    });
    let valued = parts.collect::<Vec<_>>().join(", ");
    // A long divider keeps its values for the tooltip, or the row is cut
    let is_long = side.parts.len() > VALUED_MAX;
    let names = side.parts.iter().map(|(part, _)| part.name.as_str());
    let label = match is_long {
        true => names.collect::<Vec<_>>().join(", "),
        false => valued.clone(),
    };
    let row = match &side.to {
        None => Row::new(label, side.does.as_str()),
        Some(rail) => {
            let to = rail_row("", rail);
            Row::new(label, format!("{} {}", side.does, to.value)).tooltip(to.tooltip)
        }
    };
    match is_long && row.tooltip.is_empty() {
        true => row.tooltip(valued),
        false => row,
    }
}

/// An end in one line, for a box of many
fn end_line(end: &End) -> String {
    let mut words: Vec<String> = end.function.iter().cloned().collect();
    words.push(end.direction.map_or(DASH, direction_name).to_owned());
    if let EndSupply::Rail(rail) = &end.supply {
        words.push(rail_line(rail));
    }
    words.join(", ")
}

fn direction_name(direction: Direction) -> &'static str {
    match direction {
        Direction::Input => "input",
        Direction::Output => "output",
        Direction::OpenDrain => "open drain",
        Direction::OpenSource => "open source",
        Direction::ThreeState => "three-state",
        Direction::Both => "both ways",
    }
}

/// The arrow between a net and the pin at its right
fn arrow(direction: Option<Direction>) -> Arrow {
    match direction {
        Some(Direction::Input) => Arrow::To,
        Some(Direction::Output | Direction::OpenSource | Direction::ThreeState) => Arrow::From,
        Some(Direction::OpenDrain | Direction::Both) => Arrow::Both,
        None => Arrow::None,
    }
}

/// `1 part`, `3 parts`
pub(super) fn counted(count: usize, what: &str) -> String {
    match count {
        1 => format!("1 {what}"),
        _ => format!("{count} {what}s"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::trace::query::Wire;
    use better_erc::workspace::query::Named;

    fn named(name: &str) -> Named {
        Named {
            item: format!("p:p/{name}").parse().unwrap(),
            name: name.to_owned(),
        }
    }

    fn drawn(sides: usize, ends: usize, flipped: &[&str]) -> Diagram {
        let side = |n| Side {
            parts: vec![(named(&format!("C{n}")), None)],
            does: "not fitted".to_owned(),
            to: None,
        };
        let end = |n| End {
            pin: named(&format!("J{n}.1")),
            title: format!("J{n}.1"),
            class: None,
            value: None,
            function: None,
            direction: None,
            supply: EndSupply::None,
        };
        let trace = Trace {
            boards: vec!["p".to_owned()],
            wires: vec![Wire {
                net: named("net:/A"),
                members: Vec::new(),
                board: 0,
                depth: 0,
                sides: (0..sides).map(side).collect(),
                ends: (0..ends).map(end).collect(),
                left: 0,
            }],
            ..Trace::default()
        };
        let mut drawing = Drawing {
            diagram: Diagram::new(),
            targets: Vec::new(),
            has_frames: false,
            net: Color32::WHITE,
            end: Color32::WHITE,
        };
        drawing.trace(
            &trace,
            &flipped.iter().map(|id| NodeId::from(*id)).collect(),
        );
        drawing.diagram
    }

    #[test]
    fn many_side_parts_come_folded_and_counted() {
        let few = drawn(SIDES_MAX, 0, &[]);
        assert_eq!(few.nodes()[0].folded, Some(false));
        let many = drawn(SIDES_MAX + 1, 0, &[]);
        assert_eq!(many.nodes()[0].folded, Some(true));
        assert_eq!(&*many.nodes()[0].title, "net:/A with 5 side parts");
        let opened = drawn(SIDES_MAX + 1, 0, &["net0"]);
        assert_eq!(opened.nodes()[0].folded, Some(false));
        assert_eq!(opened.nodes()[0].rows.len(), SIDES_MAX + 1);
    }

    #[test]
    fn the_hover_text_says_where_a_double_click_starts() {
        let drawn = drawn(0, 1, &[]);
        let tooltips: Vec<&str> = drawn.nodes().iter().map(|n| &*n.tooltip).collect();
        assert_eq!(
            tooltips,
            [
                "Net. The trace starts here.",
                "Pin. Double click: start the trace here."
            ]
        );
    }

    #[test]
    fn many_ends_share_one_box() {
        assert_eq!(drawn(0, ENDS_MAX, &[]).nodes().len(), 1 + ENDS_MAX);
        let many = drawn(0, ENDS_MAX + 1, &[]);
        assert_eq!(many.nodes().len(), 2);
        assert_eq!(&*many.nodes()[1].title, "7 ends of net:/A");
        assert_eq!(many.nodes()[1].rows.len(), ENDS_MAX + 1);
    }
}
