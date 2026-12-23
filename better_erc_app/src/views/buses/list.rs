//! The other interfaces in a list: a line for each, and under it one for each of its nets.

use super::interfaces::{InterfaceRow, Line, Source};
use super::panel::BusesFilter;
use super::query::Buses;
use crate::draw::{self, Shown};
use crate::session::{Focus, Request};
use egui::{Align, Layout, Ui};
use egui_extras::{Column, TableBuilder, TableRow};
use std::sync::Arc;
use ve_theme::UiExt;

const ROW_HEIGHT: f32 = 22.0;
const INDENT: f32 = 18.0;

const COLUMNS: [(&str, &str); 4] = [
    (
        "Interface",
        "The kind and what its nets are called, then its signals",
    ),
    ("Net", "The net of a signal; click its name to select it"),
    (
        "Parts and pins",
        "The parts on the interface, then the pins on each net; resistors in series are left out",
    ),
    (
        "Known from",
        "What told berc the signal: the net's name, a pin's name, or a resistor in series",
    ),
];

/// What the list keeps between frames, none of it saved
#[derive(Default)]
pub(super) struct List {
    shown: Shown<Buses, (String, Option<BusesFilter>)>,
    follow: draw::Follow,
}

impl List {
    /// Stays where it is after a click of its own ([`draw::Follow::own`])
    pub(super) fn own(&mut self, requests: &[Request]) {
        self.follow.own(requests);
    }

    /// The lines that show under the text and the page's filter; `false` when none is left
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        focus: &Focus,
        buses: &Arc<Buses>,
        (text, on_page): (&str, Option<&BusesFilter>),
        out: &mut Vec<Request>,
    ) -> bool {
        let rows = &buses.interfaces;
        let key = (text.trim().to_lowercase(), on_page.cloned());
        let shown = self.shown.rows(buses, &key, |buses, (text, on_page)| {
            let rows = buses.interfaces.iter().enumerate();
            rows.filter(|(_, r)| on_page.as_ref().is_none_or(|f| f.shows_interface(r)))
                .filter(|(_, r)| matches(r, text))
                .map(|(i, _)| i)
                .collect()
        });
        if shown.is_empty() {
            return false;
        }
        // An interface's own line, then its nets
        let lines: Vec<(usize, Option<usize>)> = shown
            .iter()
            .flat_map(|i| {
                std::iter::once((*i, None)).chain((0..rows[*i].lines.len()).map(|l| (*i, Some(l))))
            })
            .collect();
        let is_selected = |(i, line): &(usize, Option<usize>)| {
            line.is_some_and(|l| focus.selects(&rows[*i].lines[l].members))
        };
        let place = || lines.iter().position(is_selected);
        let wide = |w: f32| Column::initial(w).at_least(80.0).clip(true).resizable(true);
        let mut table = TableBuilder::new(ui)
            .striped(true)
            .auto_shrink(false)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(wide(220.0))
            .column(wide(260.0))
            .column(wide(560.0))
            .column(Column::remainder().at_least(80.0).clip(true));
        if let Some(row) = self.follow.row(focus, place) {
            table = table.scroll_to_row(row, None);
        }
        table
            .header(ROW_HEIGHT, |mut header| {
                for (title, help) in COLUMNS {
                    header.col(|ui| {
                        ui.muted_label(title).on_hover_text(help);
                    });
                }
            })
            .body(|body| {
                body.rows(ROW_HEIGHT, lines.len(), |mut row| {
                    let at = lines[row.index()];
                    row.set_selected(is_selected(&at));
                    let interface = &rows[at.0];
                    match at.1 {
                        Some(l) => net_line(&mut row, focus, &interface.lines[l], out),
                        None => interface_line(&mut row, focus, interface, out),
                    }
                });
            });
        true
    }
}

fn matches(row: &InterfaceRow, text: &str) -> bool {
    let has = |t: &str| t.to_lowercase().contains(text);
    has(row.kind.name())
        || row.name.as_deref().is_some_and(has)
        || row.parts.iter().any(|p| has(&p.name))
        || row.lines.iter().any(|l| has(&l.net.name))
}

fn interface_line(
    row: &mut TableRow<'_, '_>,
    focus: &Focus,
    interface: &InterfaceRow,
    out: &mut Vec<Request>,
) {
    row.col(|ui| {
        ui.strong(interface.kind.name());
        if let Some(name) = &interface.name {
            ui.label(name);
        }
    });
    row.col(|ui| {
        ui.muted_label(match interface.lines.len() {
            1 => "1 net".to_owned(),
            n => format!("{n} nets"),
        });
    });
    row.col(|ui| {
        if interface.parts.is_empty() {
            draw::text_or_dash(ui, None, "No IC and no connector is on its nets.");
        }
        for part in &interface.parts {
            draw::name(ui, focus, part, &[], out);
        }
    });
    row.col(|_| {});
}

fn net_line(row: &mut TableRow<'_, '_>, focus: &Focus, line: &Line, out: &mut Vec<Request>) {
    row.col(|ui| {
        ui.add_space(INDENT);
        ui.label(&line.signal);
    });
    row.col(|ui| {
        draw::name(ui, focus, &line.net, &line.members, out);
    });
    row.col(|ui| {
        if line.pins.is_empty() {
            draw::text_or_dash(ui, None, "No IC and no connector is on this net.");
        }
        for (part, pin) in &line.pins {
            draw::name(ui, focus, part, &[], out);
            ui.muted_label(pin);
        }
    });
    row.col(|ui| {
        ui.muted_label(match line.from {
            Source::NetName => "net name",
            Source::PinName => "pin name",
            Source::Series => "series part",
        });
    });
}
