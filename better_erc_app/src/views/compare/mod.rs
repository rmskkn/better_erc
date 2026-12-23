//! What changed between two revisions of a design (VIEW-50): nets, parts and BOM lines. The page is not there yet.
//! This file has the widget and what it keeps, `panel.rs` the page's panel and its filter, `query.rs` what it asks.

pub(crate) mod panel;
mod query;

pub use panel::CompareFilter;
pub use query::CompareQuery;

use ve_app::prelude::*;
use ve_theme::EmptyState;

/// What changed from an older revision to the open design
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CompareView {}

#[typetag::serde(name = "compare")]
impl Widget for CompareView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Compare"
    }

    fn ui(&mut self, ui: &mut Ui, _cx: &Context, id: Id) {
        ui.push_id(id, |ui| {
            let _nothing_to_click = EmptyState::new("The comparison is not there yet")
                .text("It will show the nets, parts and BOM lines that changed since another revision.")
                .show(ui);
        });
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "The nets, parts and BOM lines that changed between two revisions of a design."
                .into(),
            ..FrameSpec::default()
        }
    }
}

inventory::submit!(WidgetInfo {
    base_title: "Compare",
    group_path: "",
    tags: &["diff", "revision", "git", "change"],
    spawn_fn: || Box::<CompareView>::default(),
});
