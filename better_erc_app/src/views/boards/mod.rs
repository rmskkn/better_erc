//! The boards of a system and how they plug into each other. `query.rs` asks and says why two pins clash,
//! `diagram.rs` draws the boards, `pins.rs` the pins of the link that is open, `panel.rs` lists the boards and `link.rs`
//! links another open project.

mod diagram;
mod link;
pub(crate) mod panel;
mod pins;
mod query;

pub use panel::BoardsFilter;
pub use query::BoardsQuery;

use crate::draw::{self, Filtered, Follow};
use crate::session::{Focus, Request, Session, ViewScope};
use better_erc::workspace::ItemRef;
use diagram::Canvas;
use query::{Boards, Link};
use std::sync::Arc;
use ve_app::prelude::*;
use ve_theme::{EmptyAction, EmptyState, UiExt};

/// What the answer is called in the texts of the empty and loading states
const WHAT: &str = "boards";
const CLEAR: &str = "clear";
const PINS_HEIGHT: f32 = 340.0;
const PINS_HEIGHT_MIN: f32 = 120.0;
/// What the pins leave of the view to the diagram
const DIAGRAM_HEIGHT_MIN: f32 = 140.0;
const HOW_TO_LINK: &str = "In berc.toml, [internals.sensor] with schematic = \"sensor.kicad_sch\" adds a board, and \
                           [parts.J1] with internals = \"sensor:J2\" plugs J1 into its J2. The \
                           page's panel writes both for a design that is open too.";

/// The boards of the scope, their links and the pins of one link
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BoardsView {
    scope: ViewScope,
    /// A connector of the link whose pins show; `None` until the person picks one
    open: Option<ItemRef>,
    /// Which way that link is plugged
    way: usize,
    #[serde(skip)]
    canvas: Canvas,
    #[serde(skip)]
    around: Around,
    #[serde(skip)]
    follow_link: Follow,
    #[serde(skip)]
    follow_pin: Follow,
}

/// The boards the page's filter leaves, made again only when that or the answer changes
#[derive(Default)]
struct Around {
    made: Option<(Arc<Boards>, BoardsFilter, Arc<Boards>)>,
}

impl Around {
    fn of(&mut self, boards: &Arc<Boards>, filter: Option<&BoardsFilter>) -> Arc<Boards> {
        let Some(filter) = filter else {
            return boards.clone();
        };
        if let Some((of, by, left)) = &self.made
            && Arc::ptr_eq(of, boards)
            && by == filter
        {
            return left.clone();
        }
        let left = Arc::new(boards.around(&filter.0.item));
        self.made = Some((boards.clone(), filter.clone(), left.clone()));
        left
    }
}

#[typetag::serde(name = "boards")]
impl Widget for BoardsView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Boards"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        let session = Session::of(cx);
        let focus = session.focus();
        let projects = session.workspace().projects();
        let scope = self.scope.of(&focus);
        let boards = session.ask(&scope, &BoardsQuery);

        let filter = session.filters(&scope).boards;
        let page = Filtered {
            scope: &scope,
            current: filter.as_ref(),
        };

        let mut out = Vec::new();
        ui.push_id(id, |ui| {
            ui.horizontal_wrapped(|ui| {
                draw::scope_picker(ui, &mut self.scope, &session);
                page.chip(ui, &mut out);
                if let Some(b) = &boards.value {
                    let b = self.around.of(b, page.current);
                    let count = |n: usize, one: &str| match n {
                        1 => format!("1 {one}"),
                        n => format!("{n} {one}s"),
                    };
                    let (nodes, links) = (b.boards.len(), b.links.len());
                    ui.muted_label(format!(
                        "{}, {}",
                        count(nodes, "board"),
                        count(links, "link")
                    ))
                    .on_hover_text(
                        "The boards that show, of those in scope and those linked to them",
                    );
                }
            });
            draw::content(
                ui,
                (&projects, &scope),
                (WHAT, &boards),
                &mut out,
                |ui, boards, out| self.boards(ui, (&focus, id, page), boards, out),
            );
        });
        session.apply(out);
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "The boards that are plugged together, the pins that meet in each link, and which of them clash, \
                    also when a plug is turned."
                .into(),
            ..FrameSpec::default()
        }
    }
}

impl BoardsView {
    fn boards(
        &mut self,
        ui: &mut Ui,
        (focus, id, page): (&Focus, Id, Filtered<'_, BoardsFilter>),
        boards: &Arc<Boards>,
        out: &mut Vec<Request>,
    ) {
        if boards.links.is_empty() {
            let _nothing_to_click = EmptyState::new("No linked boards")
                .text(HOW_TO_LINK)
                .show(ui);
            return;
        }
        let boards = &self.around.of(boards, page.current);
        if boards.links.is_empty() {
            let board = page.current.map_or("the board", |f| f.0.name.as_str());
            let clear = EmptyAction::new(CLEAR, "Clear the filter", "Show every link again");
            let shown = EmptyState::new(format!("Nothing is plugged into {board}"))
                .action(clear)
                .show(ui);
            if shown.clicked.is_some() {
                page.clear(out);
            }
            return;
        }
        let is_selected = |l: &&Link| focus.selection.iter().any(|i| l.has(i));
        let selected = || boards.links.iter().position(|l| is_selected(&l));
        if let Some(link) = self.follow_link.row(focus, selected) {
            self.open(&boards.links[link]);
        }
        let Some(link) = self.link(boards) else {
            return;
        };
        let height_max = (ui.available_height() - DIAGRAM_HEIGHT_MIN).max(PINS_HEIGHT_MIN);
        egui::Panel::bottom(id.with("pins"))
            .resizable(true)
            .default_size(PINS_HEIGHT)
            .size_range(PINS_HEIGHT_MIN..=height_max)
            .show(ui, |ui| {
                let way = self.way.min(link.ways.len() - 1);
                if let Some(wanted) = pins::head(ui, link, way) {
                    self.way = wanted;
                }
                pins::table(ui, focus, (&link.ways[way], &mut self.follow_pin), out);
            });
        if let Some(clicked) = self.canvas.show(ui, focus, (boards, Some(link)), out) {
            self.open(&boards.links[clicked]);
        }
    }

    /// The link that is open
    fn link<'a>(&self, boards: &'a Boards) -> Option<&'a Link> {
        let open = self.open.as_ref();
        let link = open.and_then(|part| boards.links.iter().find(|l| l.has(part)));
        link.or_else(|| boards.first())
    }

    /// Shows the pins of `link`, as drawn unless it is the one that shows
    fn open(&mut self, link: &Link) {
        if !self.open.as_ref().is_some_and(|part| link.has(part)) {
            self.way = 0;
        }
        self.open = link.parts().next().cloned();
    }
}

/// `3 pins clash`
fn pins_clash(n: usize) -> String {
    match n {
        1 => "1 pin clashes".to_owned(),
        n => format!("{n} pins clash"),
    }
}

inventory::submit!(WidgetInfo {
    base_title: "Boards",
    group_path: "",
    tags: &["board", "link", "connector", "plug", "mate", "clash"],
    spawn_fn: || Box::<BoardsView>::default(),
});
