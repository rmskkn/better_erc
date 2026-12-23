//! The panel of the Compare page (VIEW-50): the changes by kind. The panel says that its groups are not there yet. The
//! pattern is the panel of the Parts page (`views/parts/panel.rs`).

use crate::session::{GroupFilter, Request, Session};
use egui::Ui;
use serde::{Deserialize, Serialize};
use ve_theme::EmptyState;

/// Which changes the page shows
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompareFilter {
    Nets,
    Parts,
    /// The BOM lines
    Bom,
}

impl GroupFilter for CompareFilter {
    fn label(&self) -> String {
        match self {
            CompareFilter::Nets => "Nets",
            CompareFilter::Parts => "Parts",
            CompareFilter::Bom => "BOM lines",
        }
        .to_owned()
    }
}

/// Draws the page's panel
pub(crate) fn panel(ui: &mut Ui, _session: &Session, _out: &mut Vec<Request>) {
    let _nothing_to_click = EmptyState::new("No groups yet")
        .text("The changed nets, parts and BOM lines are not listed here yet.")
        .show(ui);
}
