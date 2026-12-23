//! The right panel: what is selected, with its pins, nets and findings, and what each value comes from.

mod board;
mod net;
mod part;
mod parts;
mod query;
mod source;

use crate::draw;
use crate::item_findings;
use crate::session::{Focus, Reply, Request, Session};
use better_erc::workspace::Scope;
use egui::Ui;
use query::{Brief, Detail, DetailQuery, Details, What};
use std::sync::Arc;
use ve_theme::loading::SkeletonRows;
use ve_theme::props::notice;
use ve_theme::{EmptyState, Tone, UiExt};

const SKELETON_ROWS: usize = 6;

/// The right panel
#[derive(Debug, Default)]
pub(crate) struct Inspector {
    last: Option<Arc<Details>>,
}

impl Inspector {
    pub(crate) fn show(&mut self, ui: &mut Ui, session: &Session) {
        let focus = session.focus();
        if focus.selection.is_empty() {
            self.last = None;
            let _nothing_to_click = EmptyState::new("Nothing is selected")
                .text("Click the name of a part, a pin or a net in any view.")
                .show(ui);
            return;
        }
        let query = DetailQuery(focus.selection.iter().cloned().collect());
        let details = session
            .ask(&Scope::Workspace, &query)
            .or_last(&mut self.last);
        let mut out = Vec::new();
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| show_details(ui, &focus, &details, &mut out));
        session.apply(out);
    }
}

fn show_details(ui: &mut Ui, focus: &Focus, details: &Reply<Details>, out: &mut Vec<Request>) {
    if let Some(error) = &details.error {
        notice(ui, Tone::Crit, error.as_str());
    }
    match details.value.as_deref() {
        Some(Details::One(detail)) => one(ui, focus, detail, out),
        Some(Details::Several(briefs)) => several(ui, focus, briefs, out),
        None if details.pending => {
            ui.add(SkeletonRows::new(SKELETON_ROWS).waiting_for("Reading the selected items"));
        }
        None => {}
    }
}

fn one(ui: &mut Ui, focus: &Focus, detail: &Detail, out: &mut Vec<Request>) {
    match &detail.what {
        What::Net(net, more) => net::show(ui, focus, net, more, out),
        What::Part(part, more) => part::show(ui, focus, part, more, out),
        What::Pin(pin, part, volts) => {
            part::show_pin(ui, focus, pin, part, volts.as_ref(), out);
        }
        What::Board(board) => board::show(ui, board),
        What::Other(name) => parts::title(ui, name, "item", ""),
        What::Gone(name) => {
            parts::title(ui, name, "item", "");
            ui.muted_label("The design has this item no more.");
            return;
        }
    }
    parts::gap(ui);
    item_findings::show(ui, focus, &detail.findings, out);
    if let What::Part(_, more) = &detail.what {
        part::fields(ui, more);
    }
}

/// Which items are selected: a click on one selects it alone
fn several(ui: &mut Ui, focus: &Focus, briefs: &[Brief], out: &mut Vec<Request>) {
    let help = "Click one to see its details";
    ui.section_header(format!("{} items selected", briefs.len()), help);
    ui.muted_label(help);
    for brief in briefs {
        parts::row(
            ui,
            2,
            |ui| {
                draw::name(ui, focus, &brief.named, &brief.members, out);
                parts::muted_cut(ui, &brief.about);
            },
            |ui| {
                ui.muted_label(brief.kind);
            },
        );
    }
}
