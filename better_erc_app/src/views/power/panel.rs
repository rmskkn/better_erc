//! The panel of the Power page (VIEW-46): the rails with their voltage and state. The filter is there and the view follows it; the panel says that its
//! groups are not there yet. The pattern is the panel of the Parts page (`views/parts/panel.rs`).

use crate::session::{GroupFilter, Request, Session};
use better_erc::workspace::query::Named;
use egui::Ui;
use serde::{Deserialize, Serialize};
use ve_theme::EmptyState;

/// The rail the page goes to, by its net: the view selects it and brings it into sight, the others stay
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerFilter(pub Named);

impl GroupFilter for PowerFilter {
    fn label(&self) -> String {
        self.0.name.clone()
    }
}

/// Draws the page's panel
pub(crate) fn panel(ui: &mut Ui, _session: &Session, _out: &mut Vec<Request>) {
    let _nothing_to_click = EmptyState::new("No groups yet")
        .text("The rails are not listed here yet.")
        .show(ui);
}
