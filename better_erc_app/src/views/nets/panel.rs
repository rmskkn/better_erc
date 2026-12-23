//! The panel of the Nets page (VIEW-5): the nets by class, the rails, the one-pin nets and the unnamed ones. The filter is there and the view follows it; the panel says that its
//! groups are not there yet. The pattern is the panel of the Parts page (`views/parts/panel.rs`).

use crate::session::{GroupFilter, Request, Session};
use better_erc::lookup::NetPower;
use better_erc::model::NetKind;
use better_erc::workspace::query::NetRow;
use egui::Ui;
use serde::{Deserialize, Serialize};
use ve_theme::EmptyState;

/// Which nets the page shows
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NetsFilter {
    /// By the net class of the board tool
    Class(String),
    /// Rails and grounds
    Rails,
    /// Nets with one pin, over every board they run over
    OnePin,
    /// Nets no label and no power symbol names
    Unnamed,
}

impl GroupFilter for NetsFilter {
    fn label(&self) -> String {
        match self {
            NetsFilter::Class(class) => format!("Class {class}"),
            NetsFilter::Rails => "Rails and grounds".to_owned(),
            NetsFilter::OnePin => "One pin".to_owned(),
            NetsFilter::Unnamed => "Unnamed".to_owned(),
        }
    }
}

impl NetsFilter {
    /// Whether the page shows `net`
    pub(super) fn shows(&self, net: &NetRow) -> bool {
        match self {
            NetsFilter::Class(class) => net.class.as_ref() == Some(class),
            NetsFilter::Rails => !matches!(net.power, NetPower::Signal),
            NetsFilter::OnePin => net.pins == 1,
            NetsFilter::Unnamed => matches!(net.kind, NetKind::Auto | NetKind::Unconnected),
        }
    }
}

/// Draws the page's panel
pub(crate) fn panel(ui: &mut Ui, _session: &Session, _out: &mut Vec<Request>) {
    let _nothing_to_click = EmptyState::new("No groups yet")
        .text("The nets by class, the rails, the one-pin nets and the unnamed ones are not listed here yet.")
        .show(ui);
}
