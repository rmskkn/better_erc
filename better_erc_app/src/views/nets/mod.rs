//! Every net with its voltage, supply, class and pins. This is the pattern of a view (`docs/app-views.md`): this
//! file has the widget and what it keeps, `query.rs` what it asks, `table.rs` how the answer is drawn.

mod query;
mod table;

pub use query::NetsQuery;

use crate::draw;
use crate::session::{Session, ViewScope};
use query::NetFilter;
use table::Table;
use ve_app::prelude::*;

/// What the rows are called in the texts of the empty and loading states
const WHAT: &str = "nets";

/// The nets of the scope's boards
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NetsView {
    scope: ViewScope,
    filter: NetFilter,
    #[serde(skip)]
    table: Table,
}

#[typetag::serde(name = "nets")]
impl Widget for NetsView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Nets"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        let session = Session::of(cx);
        let focus = session.focus();
        let projects = session.workspace().projects();
        let scope = self.scope.of(&focus);
        let nets = session.ask(&scope, &NetsQuery);

        let mut out = Vec::new();
        ui.push_id(id, |ui| {
            let total = nets.value.as_ref().map(|n| n.len());
            self.table.toolbar(ui, &mut self.filter, total, |ui| {
                draw::scope_picker(ui, &mut self.scope, &focus.scope, &projects);
            });
            draw::content(
                ui,
                (&projects, &scope),
                (WHAT, &nets),
                &mut out,
                |ui, nets, out| self.table.show(ui, &focus, nets, &mut self.filter, out),
            );
        });
        session.apply(out);
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "The nets of the open designs, each with its voltage, whether it has its supply in the chosen \
                    power state, its net class and its pins."
                .into(),
            ..FrameSpec::default()
        }
    }
}

inventory::submit!(WidgetInfo {
    base_title: "Nets",
    group_path: "",
    tags: &["net", "rail", "voltage", "supply"],
    spawn_fn: || Box::<NetsView>::default(),
});
