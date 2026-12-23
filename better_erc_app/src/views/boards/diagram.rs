//! The boards diagram: each board a node with its connectors as ports, each link an edge.

use super::query::{BoardBox, Boards, End, Link};
use crate::session::{Focus, Request};
use better_erc::workspace::ItemRef;
use better_erc::workspace::query::Supply;
use egui::Ui;
use std::collections::BTreeSet;
use std::sync::Arc;
use ve_diagram::{
    Arrow, Diagram, DiagramView, Edge, EdgeId, Flow, Item, Node, Port, Row, Side, State,
};

/// The canvas with the diagram of the answer drawn last
pub(super) struct Canvas {
    view: DiagramView,
    drawn: Option<(Arc<Boards>, Diagram)>,
}

impl Default for Canvas {
    fn default() -> Self {
        Canvas {
            view: DiagramView::new("boards").title("The boards and their links"),
            drawn: None,
        }
    }
}

impl Canvas {
    /// Draws the boards; the link that was clicked. `open` is the one whose pins show below.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        focus: &Focus,
        (boards, open): (&Arc<Boards>, Option<&Link>),
        out: &mut Vec<Request>,
    ) -> Option<usize> {
        let is_same = |(of, _): &(Arc<Boards>, Diagram)| Arc::ptr_eq(of, boards);
        if !self.drawn.as_ref().is_some_and(is_same) {
            self.drawn = Some((boards.clone(), diagram(boards)));
        }
        let (_, diagram) = self.drawn.as_ref()?;
        let board = |b: &&BoardBox| focus.selects(std::slice::from_ref(&b.board.item));
        let selected = match boards.boards.iter().find(board) {
            Some(board) => Some(node_item(&board.board.item)),
            None => open.map(|l| Item::Edge(edge_id(l))),
        };
        self.view.select(selected);
        if let Some(item) = hovered_elsewhere(focus, boards) {
            self.view.highlight(item);
        }
        let shown = self.view.show(ui, diagram);
        if let Some(items) = shown.hovered.and_then(|i| items_of(&i, boards)) {
            out.push(Request::Hover(items));
        }
        let clicked = shown.clicked?;
        out.push(Request::Select(items_of(&clicked, boards)?));
        link_of(&clicked, boards)
    }
}

fn diagram(boards: &Boards) -> Diagram {
    let mut out = Diagram::new();
    for board in &boards.boards {
        out.node(node(board, &boards.links));
    }
    for link in &boards.links {
        let edge = Edge::new(end_id(&link.host), end_id(&link.far))
            .arrow(Arrow::None)
            .state(state(link))
            .tooltip(format!(
                "{} of {} to {} of {}. Click: show the pins that meet.",
                link.host.port, link.host.board_name, link.far.port, link.far.board_name
            ));
        out.edge(edge);
    }
    out
}

fn node(board: &BoardBox, links: &[Link]) -> Node {
    let item = &board.board.item;
    let mut node = Node::new(item.to_string(), board.board.name.as_str())
        .row(Row::new("Parts", board.parts.to_string()).tooltip("The parts on the board"));
    node = match &board.power {
        Some(Supply::On) => node.flow(Flow::Live).row(power(
            "on",
            "A rail of the board has its supply in the chosen power state",
        )),
        Some(Supply::Off { reason, .. }) => node.flow(Flow::Idle).row(power(
            "off",
            &format!("No rail of the board has its supply in the chosen power state: {reason}"),
        )),
        Some(Supply::Unknown { reason, .. }) => {
            let why = format!("berc cannot tell whether the board has power: {reason}");
            node.row(power("—", &why))
        }
        None => node,
    };
    let mut seen = BTreeSet::new();
    for link in links {
        for (end, side) in [(&link.host, Side::Right), (&link.far, Side::Left)] {
            if end.board == *item && seen.insert(end.port.as_str()) {
                let about = match &end.value {
                    Some(value) => format!("{}: {value}", end.port),
                    None => end.port.clone(),
                };
                node = node.port(Port::new(side, end.port.as_str()).tooltip(about));
            }
        }
    }
    node.tooltip("Click: select the board")
}

fn power(word: &str, about: &str) -> Row {
    Row::new("Power", word).tooltip(about)
}

/// A clash however it is plugged is trouble, one that a turn makes or cures a warning
fn state(link: &Link) -> State {
    let clash = |way: &super::query::Way| {
        let name = way
            .name
            .as_deref()
            .map_or(String::new(), |n| format!("{n}: "));
        match way.clashes {
            0 => format!("{name}no clash"),
            n => format!("{name}{}", super::pins_clash(n)),
        }
    };
    let why = link.ways.iter().map(clash).collect::<Vec<_>>().join("; ");
    match link.ways.iter().filter(|w| w.clashes > 0).count() {
        0 => State::Ready,
        n if n == link.ways.len() => State::trouble("clash", why),
        _ => State::warning("clash", why),
    }
}

fn node_item(board: &ItemRef) -> Item {
    Item::Node(board.to_string().as_str().into())
}

fn end_id(end: &End) -> ve_diagram::End {
    (end.board.to_string().as_str(), end.port.as_str()).into()
}

fn edge_id(link: &Link) -> EdgeId {
    EdgeId {
        from: end_id(&link.host),
        to: end_id(&link.far),
    }
}

fn link_of(item: &Item, boards: &Boards) -> Option<usize> {
    let Item::Edge(id) = item else {
        return None;
    };
    boards.links.iter().position(|l| edge_id(l) == *id)
}

/// What a click on `item` selects
fn items_of(item: &Item, boards: &Boards) -> Option<Vec<ItemRef>> {
    if let Some(link) = link_of(item, boards) {
        return Some(boards.links[link].parts().cloned().collect());
    }
    let mut nodes = boards.boards.iter();
    let board = nodes.find(|b| node_item(&b.board.item) == *item)?;
    Some(vec![board.board.item.clone()])
}

/// The board or link that is under the pointer in some view
fn hovered_elsewhere(focus: &Focus, boards: &Boards) -> Option<Item> {
    let mut nodes = boards.boards.iter();
    if let Some(b) = nodes.find(|b| focus.hover.contains(&b.board.item)) {
        return Some(node_item(&b.board.item));
    }
    let mut links = boards.links.iter();
    let link = links.find(|l| l.parts().any(|p| focus.hover.contains(p)))?;
    Some(Item::Edge(edge_id(link)))
}
