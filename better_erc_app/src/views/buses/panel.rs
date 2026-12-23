//! The panel of the Buses page (VIEW-48): the I2C buses, and the interfaces by kind. The filter is there and the view follows it; the panel says that its
//! groups are not there yet. The pattern is the panel of the Parts page (`views/parts/panel.rs`).

use super::interfaces::InterfaceRow;
use super::query::Bus;
use crate::session::{GroupFilter, Request, Session};
use better_erc::analysis::buses::InterfaceKind;
use better_erc::workspace::query::Named;
use egui::Ui;
use serde::{Deserialize, Serialize};
use ve_theme::EmptyState;

/// What the page shows
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BusesFilter {
    /// An I2C bus with what is on it, by its SCL net and the bus's name
    Bus(Named),
    /// The interfaces of a kind
    Interface(InterfaceKind),
}

impl GroupFilter for BusesFilter {
    fn label(&self) -> String {
        match self {
            BusesFilter::Bus(bus) => bus.name.clone(),
            BusesFilter::Interface(kind) => kind.name().to_owned(),
        }
    }
}

impl BusesFilter {
    /// Whether the page shows `bus`
    pub(super) fn shows_bus(&self, bus: &Bus) -> bool {
        match self {
            BusesFilter::Bus(wanted) => bus.row.scl.item == wanted.item,
            BusesFilter::Interface(_) => false,
        }
    }

    /// Whether the page shows the interface `row`
    pub(super) fn shows_interface(&self, row: &InterfaceRow) -> bool {
        matches!(self, BusesFilter::Interface(kind) if *kind == row.kind)
    }
}

/// Draws the page's panel
pub(crate) fn panel(ui: &mut Ui, _session: &Session, _out: &mut Vec<Request>) {
    let _nothing_to_click = EmptyState::new("No groups yet")
        .text("The I2C buses and the interfaces by kind are not listed here yet.")
        .show(ui);
}
