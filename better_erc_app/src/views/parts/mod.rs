//! Every part with its class, value, order code, footprint, sheet, supply and findings. This file has the widget and
//! what it keeps, `panel.rs` the page's panel and its filter, `query.rs` what the view asks and which rows show in which order, `table.rs` how they are drawn.

pub(crate) mod panel;
mod query;
mod table;

pub use panel::PartsFilter;
pub use query::PartsQuery;
pub(crate) use table::sheet;

use crate::draw::{self, Filtered};
use crate::session::{Session, ViewScope};
use query::PartChoice;
use table::Table;
use ve_app::prelude::*;

/// What the rows are called in the texts of the empty and loading states
const WHAT: &str = "parts";

/// The parts of the scope's boards
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PartsView {
    scope: ViewScope,
    choice: PartChoice,
    #[serde(skip)]
    table: Table,
}

#[typetag::serde(name = "parts")]
impl Widget for PartsView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Parts"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        let session = Session::of(cx);
        let focus = session.focus();
        let projects = session.workspace().projects();
        let scope = self.scope.of(&focus);
        let parts = session.ask(&scope, &PartsQuery);

        let filter = session.filters(&scope).parts;
        let page = Filtered {
            scope: &scope,
            current: filter.as_ref(),
        };

        let mut out = Vec::new();
        ui.push_id(id, |ui| {
            let total = parts.value.as_ref().map(|p| p.len());
            self.table.toolbar(ui, &mut self.choice, total, |ui| {
                page.chip(ui, &mut out);
                draw::scope_picker(ui, &mut self.scope, &session);
            });
            draw::content(
                ui,
                (&projects, &scope),
                (WHAT, &parts),
                &mut out,
                |ui, parts, out| {
                    self.table
                        .show(ui, (&focus, page), parts, &mut self.choice, out)
                },
            );
        });
        session.apply(out);
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "The parts of the open designs, each with its class, value, order code, footprint and sheet, \
                    whether it has its supply in the chosen power state, whether it is fitted, and its findings."
                .into(),
            ..FrameSpec::default()
        }
    }
}

inventory::submit!(WidgetInfo {
    base_title: "Parts",
    group_path: "",
    tags: &["part", "component", "bom", "order code", "footprint"],
    spawn_fn: || Box::<PartsView>::default(),
});
