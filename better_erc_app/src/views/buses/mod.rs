//! The I2C buses as a map and a table, and the other interfaces as a list. `query.rs` has the buses and how they hang
//! together, `interfaces.rs` the others; `diagram.rs`, `table.rs` and `list.rs` draw them.

mod diagram;
mod interfaces;
mod list;
pub(crate) mod panel;
mod query;
mod table;
mod words;

pub use panel::BusesFilter;
pub use query::BusesQuery;

use query::{BusTree, Buses};

use crate::draw::{self, Filtered};
use crate::session::{Focus, Request, Session, ViewScope};
use better_erc::workspace::ItemRef;
use diagram::TreeDiagram;
use list::List;
use std::collections::BTreeSet;
use std::sync::Arc;
use table::Table;
use ve_app::prelude::*;
use ve_diagram::DiagramView;
use ve_theme::props::{filter_field, notice};
use ve_theme::segments::{Segment, Segments};
use ve_theme::{EmptyAction, EmptyState, Tone};

/// What the rows are called in the texts of the empty and loading states
const WHAT: &str = "buses";
const FILTER_WIDTH: f32 = 200.0;
const CLEAR: &str = "clear";
/// The part of the height the diagram has before the person drags its edge
const DIAGRAM_SHARE: f32 = 0.55;
/// Neither the diagram nor the table gets smaller
const LEAST_HEIGHT: f32 = 120.0;

/// The I2C buses and other interfaces of the scope's boards
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BusesView {
    scope: ViewScope,
    filter: String,
    page: Page,
    #[serde(skip)]
    map: Map,
    #[serde(skip)]
    table: Table,
    #[serde(skip)]
    list: List,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
enum Page {
    #[default]
    I2c,
    Others,
}

impl Page {
    /// The one that shows what `filter` is about
    fn of(filter: &BusesFilter) -> Page {
        match filter {
            BusesFilter::Bus(_) => Page::I2c,
            BusesFilter::Interface(_) => Page::Others,
        }
    }
}

/// The diagram of one tree, and which one that is
struct Map {
    view: DiagramView,
    /// The tree, by the SCL net of its first bus: another answer has other places
    tree: Option<ItemRef>,
    selection: Arc<BTreeSet<ItemRef>>,
    /// The page's filter in the last frame
    filter: Option<BusesFilter>,
    drawn: Option<(Arc<Buses>, usize, TreeDiagram)>,
}

impl Default for Map {
    fn default() -> Self {
        Map {
            view: DiagramView::new("i2c map").title("The I2C bus and what is on it"),
            tree: None,
            selection: Arc::default(),
            filter: None,
            drawn: None,
        }
    }
}

impl Map {
    /// The tree that shows: that of the bus or of the selection picked last, else the first
    fn tree(
        &mut self,
        (focus, filter): (&Focus, Option<&BusesFilter>),
        buses: &Buses,
    ) -> Option<usize> {
        let id = |tree: &BusTree| tree.buses.first().map(|b| b.row.scl.item.clone());
        if self.selection != focus.selection {
            self.selection = focus.selection.clone();
            if let Some(tree) = buses.trees.iter().find(|t| touches(t, focus)) {
                self.tree = id(tree);
            }
        }
        if self.filter.as_ref() != filter {
            self.filter = filter.cloned();
            let has = |f: &BusesFilter, t: &BusTree| t.buses.iter().any(|b| f.shows_bus(b));
            if let Some(f @ BusesFilter::Bus(_)) = filter
                && let Some(tree) = buses.trees.iter().find(|t| has(f, t))
            {
                self.tree = id(tree);
            }
        }
        let last = buses.trees.iter().position(|t| id(t) == self.tree);
        last.or((!buses.trees.is_empty()).then_some(0))
    }

    fn show(
        &mut self,
        ui: &mut Ui,
        (focus, filter): (&Focus, Option<&BusesFilter>),
        buses: &Arc<Buses>,
        out: &mut Vec<Request>,
    ) {
        let Some(tree) = self.tree((focus, filter), buses) else {
            return;
        };
        let is_drawn =
            |(of, at, _): &(Arc<Buses>, usize, TreeDiagram)| Arc::ptr_eq(of, buses) && *at == tree;
        if !self.drawn.as_ref().is_some_and(is_drawn) {
            if self.drawn.as_ref().is_some_and(|(_, at, _)| *at != tree) {
                self.view.fit();
            }
            let diagram = TreeDiagram::new(&buses.trees[tree]);
            self.drawn = Some((buses.clone(), tree, diagram));
        }
        if let Some((_, _, diagram)) = &self.drawn {
            diagram.show(ui, &mut self.view, focus, out);
        }
    }
}

/// Whether one of the selected items is in a tree
fn touches(tree: &BusTree, focus: &Focus) -> bool {
    tree.buses.iter().any(|bus| {
        let nodes = bus.parts.iter().flat_map(|p| &p.node.parts);
        let plugs = bus.plugs.iter().flat_map(|p| &p.ends).map(|e| &e.part);
        let pull_ups = bus.row.pull_up.iter().flat_map(|p| [&p.scl, &p.sda]);
        focus.selects(&bus.lines)
            || (nodes.chain(plugs).chain(pull_ups))
                .any(|n| focus.selects(std::slice::from_ref(&n.item)))
    })
}

impl BusesView {
    fn toolbar(
        &mut self,
        ui: &mut Ui,
        on_page: Filtered<'_, BusesFilter>,
        buses: Option<&Buses>,
        out: &mut Vec<Request>,
        scope: impl FnOnce(&mut Ui, &mut ViewScope),
    ) {
        ui.horizontal_wrapped(|ui| {
            let count = |name: &str, n: Option<usize>| match n {
                Some(n) => format!("{name} ({n})"),
                None => name.to_owned(),
            };
            let i2c = buses.map(|b| b.trees.iter().map(|t| t.buses.len()).sum());
            let others = buses.map(|b| b.interfaces.len());
            let pages = [
                (
                    Page::I2c,
                    Segment::text(count("I2C", i2c), "Show the I2C buses as a map and a table"),
                ),
                (
                    Page::Others,
                    Segment::text(
                        count("Other interfaces", others),
                        "List SPI, UART, CAN, USB, SWD and the others that names tell",
                    ),
                ),
            ];
            let height = ui.spacing().interact_size.y;
            let picked = Segments::new("page")
                .choice(&self.page, pages)
                .height(height)
                .show(ui)
                .picked;
            if let Some(page) = picked {
                // The filter is about one of the two: the other shows without it
                if page != self.page {
                    on_page.clear(out);
                }
                self.page = page;
            }
            ui.allocate_ui(egui::vec2(FILTER_WIDTH, height), |ui| {
                filter_field(ui, &mut self.filter, "Filter by bus, part or address");
            });
            on_page.chip(ui, out);
            scope(ui, &mut self.scope);
        });
    }

    fn page(
        &mut self,
        ui: &mut Ui,
        (focus, page): (&Focus, Filtered<'_, BusesFilter>),
        buses: &Arc<Buses>,
        out: &mut Vec<Request>,
    ) {
        let is_empty = match self.page {
            Page::I2c => buses.trees.is_empty(),
            Page::Others => buses.interfaces.is_empty(),
        };
        if is_empty {
            let (title, text) = match self.page {
                Page::I2c => (
                    "No I2C bus",
                    "No two nets of the boards in scope are named as SCL and SDA of one bus.",
                ),
                Page::Others => (
                    "No other interface",
                    "No net name and no pin name of the boards in scope tells one.",
                ),
            };
            let _nothing_to_click = EmptyState::new(title).text(text).show(ui);
            return;
        }
        let has_lines = match self.page {
            Page::I2c => {
                if let Some(why) = &buses.not_checked {
                    let text = format!("Shared addresses are not marked: {}", words::reason(why));
                    notice(ui, Tone::Warn, text);
                }
                let room = ui.available_height();
                egui::Panel::top("map")
                    .resizable(true)
                    .default_size(room * DIAGRAM_SHARE)
                    .size_range(LEAST_HEIGHT..=(room - LEAST_HEIGHT).max(LEAST_HEIGHT))
                    .show(ui, |ui| {
                        self.map.show(ui, (focus, page.current), buses, out)
                    });
                self.table
                    .show(ui, focus, buses, (&self.filter, page.current), out)
            }
            Page::Others => self
                .list
                .show(ui, focus, buses, (&self.filter, page.current), out),
        };
        if !has_lines {
            let clear = EmptyAction::new(CLEAR, "Clear the filters", "Show every line again");
            let shown = EmptyState::new("Nothing matches the filters")
                .action(clear)
                .show(ui);
            if shown.clicked.is_some() {
                self.filter.clear();
                page.clear(out);
            }
        }
    }
}

#[typetag::serde(name = "buses")]
impl Widget for BusesView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Buses"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        let session = Session::of(cx);
        let focus = session.focus();
        let projects = session.workspace().projects();
        let scope = self.scope.of(&focus);
        let buses = session.ask(&scope, &BusesQuery);

        let filter = session.filters(&scope).buses;
        let page = Filtered {
            scope: &scope,
            current: filter.as_ref(),
        };

        if let Some(filter) = page.current {
            self.page = Page::of(filter);
        }

        let mut out = Vec::new();
        ui.push_id(id, |ui| {
            self.toolbar(ui, page, buses.value.as_deref(), &mut out, |ui, own| {
                draw::scope_picker(ui, own, &session);
            });
            draw::content(
                ui,
                (&projects, &scope),
                (WHAT, &buses),
                &mut out,
                |ui, buses, out| self.page(ui, (&focus, page), buses, out),
            );
        });
        self.table.own(&out);
        self.list.own(&out);
        session.apply(out);
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "The I2C buses of the open designs with their devices, addresses, pull-ups and translators, and \
                    the other interfaces that the names of nets and pins tell."
                .into(),
            ..FrameSpec::default()
        }
    }
}

inventory::submit!(WidgetInfo {
    base_title: "Buses",
    group_path: "",
    tags: &[
        "i2c",
        "address",
        "pull-up",
        "spi",
        "uart",
        "can",
        "usb",
        "swd",
        "interface"
    ],
    spawn_fn: || Box::<BusesView>::default(),
});
