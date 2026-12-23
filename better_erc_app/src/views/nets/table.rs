//! The drawing: it reads the rows and the focus, and returns what the person asked for as requests.

use super::panel::NetsFilter;
use super::query::NetFilter;
use crate::draw::{self, Filtered, Shown};
use crate::session::{Focus, Request};
use better_erc::workspace::query::NetRow;
use egui::{Align, Layout, Ui};
use egui_extras::{Column, TableBuilder, TableRow};
use std::sync::Arc;
use ve_theme::props::filter_field;
use ve_theme::{EmptyAction, EmptyState, UiExt};

const ROW_HEIGHT: f32 = 22.0;
/// Before the person drags the column's edge
const NAME_WIDTH: f32 = 260.0;
const FILTER_WIDTH: f32 = 200.0;
const CLEAR: &str = "clear";

const COLUMNS: [(&str, &str); 5] = [
    (
        "Net",
        "The net's name; one that runs over a link names both ends",
    ),
    ("Voltage", "The nominal voltage of a rail or ground"),
    (
        "Supply",
        "Whether the net has its supply in the chosen power state",
    ),
    ("Pins", "How many component pins are on the net"),
    ("Class", "The net class in the board tool"),
];

/// What the table keeps between frames, none of it saved
#[derive(Default)]
pub(super) struct Table {
    shown: Shown<Vec<NetRow>, (NetFilter, Option<NetsFilter>)>,
    follow: draw::Follow,
}

impl Table {
    /// The filter, the count and, from `scope`, the scope picker; `total` is `None` before the first answer
    pub(super) fn toolbar(
        &mut self,
        ui: &mut Ui,
        filter: &mut NetFilter,
        total: Option<usize>,
        scope: impl FnOnce(&mut Ui),
    ) {
        ui.horizontal_wrapped(|ui| {
            ui.allocate_ui(
                egui::vec2(FILTER_WIDTH, ui.spacing().interact_size.y),
                |ui| {
                    filter_field(ui, &mut filter.text, "Filter by name or class");
                },
            );
            ui.check(&mut filter.power_only, "Power only")
                .on_hover_text("Show the rails and grounds, not the signals");
            scope(ui);
            if let Some(total) = total {
                ui.muted_label(format!("{} of {total}", self.shown.len()))
                    .on_hover_text("The nets that show, of those on the boards in scope");
            }
        });
    }

    /// The rows, or that none is left
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        (focus, page): (&Focus, Filtered<'_, NetsFilter>),
        nets: &Arc<Vec<NetRow>>,
        filter: &mut NetFilter,
        out: &mut Vec<Request>,
    ) {
        let key = (filter.clone(), page.current.cloned());
        let shown = (self.shown).rows(nets, &key, |nets, (f, p)| f.rows(nets, p.as_ref()));
        if shown.is_empty() {
            if none_left(ui, nets.is_empty()) {
                *filter = NetFilter::default();
                page.clear(out);
            }
            return;
        }
        let place = || shown.iter().position(|i| focus.selects(&nets[*i].members));
        let name = Column::initial(NAME_WIDTH).at_least(80.0).clip(true);
        let mut table = TableBuilder::new(ui)
            .striped(true)
            .auto_shrink(false)
            .cell_layout(Layout::left_to_right(Align::Center))
            .column(name.resizable(true))
            .column(Column::exact(80.0))
            .column(Column::exact(56.0))
            .column(Column::exact(44.0))
            .column(Column::remainder().at_least(60.0).clip(true));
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
                body.rows(ROW_HEIGHT, shown.len(), |mut row| {
                    let net = &nets[shown[row.index()]];
                    net_row(&mut row, focus, net, out);
                });
            });
    }
}

fn net_row(row: &mut TableRow<'_, '_>, focus: &Focus, net: &NetRow, out: &mut Vec<Request>) {
    row.set_selected(focus.selects(&net.members));
    row.set_hovered(focus.hovers(&net.members));
    row.col(|ui| {
        draw::net_name(ui, focus, net, out);
    });
    row.col(|ui| {
        draw::net_volts(ui, net);
    });
    row.col(|ui| {
        draw::supply(ui, net.supply.as_ref());
    });
    row.col(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.monospace(net.pins.to_string());
        });
    });
    row.col(|ui| {
        draw::text_or_dash(ui, net.class.as_deref(), "The board tool gives it no class");
    });
}

/// Says why no row is there; whether the person wants every net back
fn none_left(ui: &mut Ui, has_none: bool) -> bool {
    if has_none {
        let _nothing_to_click = EmptyState::new("No nets")
            .text("The boards in scope have no nets.")
            .show(ui);
        return false;
    }
    let clear = EmptyAction::new(CLEAR, "Clear the filters", "Show every net again");
    let shown = EmptyState::new("No net matches the filters")
        .action(clear)
        .show(ui);
    shown.clicked.is_some()
}
