//! The review of a design, net by net or part by part (VIEW-17). The page is not there yet; its verdicts are kept
//! ([`better_erc::review`]), and [`Request::Review`](crate::session::Request::Review) gives one. This file has the
//! widget and what it keeps, `panel.rs` the page's panel and its filter, `query.rs` what it asks.

pub(crate) mod panel;
mod query;

pub use panel::ReviewFilter;
pub use query::{ReviewQuery, ReviewRow, Reviewed};

use ve_app::prelude::*;
use ve_theme::EmptyState;

/// The nets and parts with their verdicts
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewView {}

#[typetag::serde(name = "review")]
impl Widget for ReviewView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Review"
    }

    fn ui(&mut self, ui: &mut Ui, _cx: &Context, id: Id) {
        ui.push_id(id, |ui| {
            let _nothing_to_click = EmptyState::new("The review is not there yet")
                .text("It will show each net and part with its interface and findings, to approve, reject or comment.")
                .show(ui);
        });
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "The nets and parts of a design one by one, each with its interface, its findings and your \
                    verdict."
                .into(),
            ..FrameSpec::default()
        }
    }
}

inventory::submit!(WidgetInfo {
    base_title: "Review",
    group_path: "",
    tags: &["review", "approve", "reject", "comment", "verdict"],
    spawn_fn: || Box::<ReviewView>::default(),
});
