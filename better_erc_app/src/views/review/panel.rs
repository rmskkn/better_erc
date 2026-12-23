//! The panel of the Review page (VIEW-17): the items by their verdict. The panel says that its groups are not there
//! yet. The pattern is the panel of the Parts page (`views/parts/panel.rs`).

use super::query::ReviewRow;
use crate::session::{GroupFilter, Request, Session};
use better_erc::review::{Standing, Verdict};
use egui::Ui;
use serde::{Deserialize, Serialize};
use ve_theme::EmptyState;

/// Which items the page shows
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReviewFilter {
    /// Still to review: never judged, or with a comment only
    Open,
    /// Judged, and changed since
    Changed,
    Approved,
    Rejected,
}

impl GroupFilter for ReviewFilter {
    fn label(&self) -> String {
        match self {
            ReviewFilter::Open => "To review",
            ReviewFilter::Changed => "Changed since",
            ReviewFilter::Approved => "Approved",
            ReviewFilter::Rejected => "Rejected",
        }
        .to_owned()
    }
}

impl ReviewFilter {
    /// Whether the page shows `row`. An item whose standing is not known is in no group.
    pub fn shows(&self, row: &ReviewRow) -> bool {
        let group = match &row.standing {
            Standing::Unknown(_) => return false,
            Standing::Open => ReviewFilter::Open,
            Standing::Changed(_) => ReviewFilter::Changed,
            Standing::Given(review) => match review.verdict {
                Verdict::Approved => ReviewFilter::Approved,
                Verdict::Rejected => ReviewFilter::Rejected,
                Verdict::Comment => ReviewFilter::Open,
            },
        };
        *self == group
    }
}

/// Draws the page's panel
pub(crate) fn panel(ui: &mut Ui, _session: &Session, _out: &mut Vec<Request>) {
    let _nothing_to_click = EmptyState::new("No groups yet")
        .text(
            "The items to review, the changed, approved and rejected ones are not listed here yet.",
        )
        .show(ui);
}
