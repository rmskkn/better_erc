//! Accepting the open finding in the project file (CFG-3). The button is off until the form for the reason and the last
//! day is there. A waiver is made with `Waiver::of` and written with [`Request::Edit`]; the pattern is the voltage of
//! a net in `panels/inspector/net.rs`.

use super::query::Row;
use crate::session::Request;
use egui::Ui;
use ve_theme::ActionButton;

const NOT_THERE_YET: &str =
    "The app cannot waive a finding yet. Until then `berc waive` writes a waiver.";

/// Draws the button that waives the finding `row`
pub(super) fn button(ui: &mut Ui, _row: &Row, _out: &mut Vec<Request>) {
    let waive = ActionButton::new("Waive…", "Accepts the finding in the project file");
    ui.add(waive.disabled_because(Some(NOT_THERE_YET)));
}
