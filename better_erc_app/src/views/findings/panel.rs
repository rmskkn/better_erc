//! The panel of the Findings page (VIEW-45): the findings by severity, check and sheet. The filter is there and the view follows it; the panel says that its
//! groups are not there yet. The pattern is the panel of the Parts page (`views/parts/panel.rs`).

use super::query::Row;
use super::toolbar::plural;
use crate::session::{GroupFilter, Request, Session};
use better_erc::Severity;
use better_erc::workspace::query::Named;
use egui::Ui;
use serde::{Deserialize, Serialize};
use ve_theme::EmptyState;

/// Which findings the page shows
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FindingsFilter {
    /// By the catalogue id (`I2C-1`)
    Check(String),
    Severity(Severity),
    /// Those about something on the sheet, by its path
    Sheet(Named),
}

impl GroupFilter for FindingsFilter {
    fn label(&self) -> String {
        match self {
            FindingsFilter::Check(id) => id.clone(),
            FindingsFilter::Severity(severity) => plural(*severity).to_owned(),
            FindingsFilter::Sheet(sheet) => format!("Sheet {}", sheet.name),
        }
    }
}

impl FindingsFilter {
    /// Whether the page shows `row`
    pub(super) fn shows(&self, row: &Row) -> bool {
        match self {
            FindingsFilter::Check(id) => row.found.check == *id,
            FindingsFilter::Severity(severity) => row.found.severity == *severity,
            FindingsFilter::Sheet(sheet) => row.sheets.contains(&sheet.item),
        }
    }
}

/// Draws the page's panel
pub(crate) fn panel(ui: &mut Ui, _session: &Session, _out: &mut Vec<Request>) {
    let _nothing_to_click = EmptyState::new("No groups yet")
        .text("The findings by check, severity and sheet are not listed here yet.")
        .show(ui);
}
