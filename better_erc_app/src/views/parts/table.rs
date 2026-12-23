//! The drawing: it reads the rows and the focus, and returns what the person asked for as requests.

use super::panel::PartsFilter;
use super::query::{By, PartChoice};
use crate::draw::{self, Filtered, Shown, Side};
use crate::session::{Focus, Request};
use better_erc::workspace::query::{FindingCounts, PartRow};
use egui::{Align, Button, Layout, RichText, Ui, WidgetInfo, WidgetText, WidgetType};
use egui_extras::{Column, TableBuilder, TableRow};
use std::sync::Arc;
use ve_theme::icons::ph;
use ve_theme::props::filter_field;
use ve_theme::{EmptyAction, EmptyState, Tone, UiExt};

const ROW_HEIGHT: f32 = 22.0;
const FILTER_WIDTH: f32 = 220.0;
/// The path KiCad gives the first sheet
const ROOT_SHEET: &str = "/";
const CLEAR: &str = "clear";

/// The columns with their help and first width, in order
const COLUMNS: [(By, &str, &str, f32); 9] = [
    (
        By::Part,
        "Part",
        "The designator; a part of a linked board has the link's name before it",
        112.0,
    ),
    (
        By::Findings,
        "Findings",
        "What the checks found about the part or its pins, by severity, without waived findings",
        110.0,
    ),
    (
        By::Class,
        "Class",
        "What berc takes the part for; the inspector says from what",
        140.0,
    ),
    (
        By::Value,
        "Value",
        "The value as the schematic has it",
        140.0,
    ),
    (
        By::OrderCode,
        "Order code",
        "The first manufacturer part number of the part; the inspector lists the others",
        180.0,
    ),
    (
        By::Footprint,
        "Footprint",
        "The footprint the schematic names, without its library",
        210.0,
    ),
    (By::Sheet, "Sheet", "The sheet the part is drawn on", 120.0),
    (
        By::Supply,
        "Supply",
        "Whether the rails of the part are on in the chosen power state",
        70.0,
    ),
    (
        By::Fitted,
        "Fitted",
        "Whether the part is on the board in the checked variant",
        80.0,
    ),
];

/// What the table keeps between frames, none of it saved
#[derive(Default)]
pub(super) struct Table {
    shown: Shown<Vec<PartRow>, (PartChoice, Option<PartsFilter>)>,
    follow: draw::Follow,
}

impl Table {
    /// The filter, the count and, from `scope`, the scope picker; `total` is `None` before the first answer
    pub(super) fn toolbar(
        &mut self,
        ui: &mut Ui,
        choice: &mut PartChoice,
        total: Option<usize>,
        scope: impl FnOnce(&mut Ui),
    ) {
        ui.horizontal_wrapped(|ui| {
            ui.allocate_ui(
                egui::vec2(FILTER_WIDTH, ui.spacing().interact_size.y),
                |ui| {
                    filter_field(ui, &mut choice.text, "Filter by any text of a part");
                },
            );
            scope(ui);
            if let Some(total) = total {
                ui.muted_label(format!("{} of {total}", self.shown.len()))
                    .on_hover_text("The parts that show, of those on the boards in scope");
            }
        });
    }

    /// The rows, or that none is left
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        (focus, page): (&Focus, Filtered<'_, PartsFilter>),
        parts: &Arc<Vec<PartRow>>,
        choice: &mut PartChoice,
        out: &mut Vec<Request>,
    ) {
        let key = (choice.clone(), page.current.cloned());
        let shown = (self.shown).rows(parts, &key, |parts, (c, f)| c.rows(parts, f.as_ref()));
        if shown.is_empty() {
            if none_left(ui, parts.is_empty()) {
                choice.clear();
                page.clear(out);
            }
            return;
        }
        let place = || shown.iter().position(|i| selects(focus, &parts[*i]));
        let scroll_to = self.follow.row(focus, place);
        egui::ScrollArea::horizontal().show(ui, |ui| {
            let mut table = TableBuilder::new(ui)
                .striped(true)
                .auto_shrink(false)
                .cell_layout(Layout::left_to_right(Align::Center));
            for (.., width) in COLUMNS {
                let column = Column::initial(width).at_least(50.0).clip(true);
                table = table.column(column.resizable(true));
            }
            if let Some(row) = scroll_to {
                table = table.scroll_to_row(row, None);
            }
            table
                .header(ROW_HEIGHT, |mut header| {
                    for (by, title, help, _) in COLUMNS {
                        header.col(|ui| column_title(ui, choice, (by, title, help)));
                    }
                })
                .body(|body| {
                    body.rows(ROW_HEIGHT, shown.len(), |mut row| {
                        let part = &parts[shown[row.index()]];
                        part_row(&mut row, focus, part, out);
                    });
                });
        });
    }
}

fn selects(focus: &Focus, part: &PartRow) -> bool {
    focus.selects(std::slice::from_ref(&part.part.item))
}

/// A column's title: a click orders by it, a second one turns the order round
fn column_title(ui: &mut Ui, choice: &mut PartChoice, (by, title, help): (By, &str, &str)) {
    let muted = ui.tokens().colors.text_muted;
    let text = match (choice.by == by, choice.reverse) {
        (false, _) => WidgetText::from(RichText::new(title).color(muted)),
        (true, false) => draw::with_icon(ui, (Side::After, ph::CARET_UP), title, muted).into(),
        (true, true) => draw::with_icon(ui, (Side::After, ph::CARET_DOWN), title, muted).into(),
    };
    let button = Button::new(text).frame(false);
    let response = ui.add(button).on_hover_ui(|ui| {
        ui.label(help);
        ui.muted_label("Click: order by it. Click again: turn the order round.");
    });
    response
        .widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, format!("Order by {title}")));
    if response.clicked() {
        choice.order_by(by);
    }
}

fn part_row(row: &mut TableRow<'_, '_>, focus: &Focus, part: &PartRow, out: &mut Vec<Request>) {
    row.set_selected(selects(focus, part));
    row.set_hovered(focus.hovers(std::slice::from_ref(&part.part.item)));
    row.col(|ui| {
        draw::part_type(ui, part.kind);
        draw::name(ui, focus, &part.part, &[], out);
    });
    row.col(|ui| {
        findings(ui, part.findings.as_ref());
    });
    row.col(|ui| {
        draw::text_or_dash(ui, part.class.as_deref(), "berc does not know what it is");
    });
    row.col(|ui| {
        draw::text_or_dash(ui, part.value.as_deref(), "The schematic gives no value");
    });
    row.col(|ui| {
        let why = "No field of the part holds a manufacturer part number";
        draw::text_or_dash(ui, part.mpn.as_deref(), why);
    });
    row.col(|ui| footprint(ui, part.footprint.as_deref()));
    row.col(|ui| sheet(ui, &part.sheet));
    row.col(|ui| supply(ui, part));
    row.col(|ui| {
        match part.fitted {
            true => ui.muted_label("yes"),
            false => ui.badge("no", Tone::Off, "Left out in the checked variant"),
        };
    });
}

/// A sign and a count for each severity that has findings
fn findings(ui: &mut Ui, counts: Option<&FindingCounts>) {
    let Some(counts) = counts else {
        draw::text_or_dash(ui, None, "The checks could not run on this design");
        return;
    };
    let t = ui.tokens();
    let kinds = [
        (counts.errors, "error", ph::X_CIRCLE, t.colors.crit),
        (counts.warnings, "warning", ph::WARNING, t.colors.warn),
        (
            counts.suggestions,
            "suggestion",
            ph::LIGHTBULB,
            t.colors.text_muted,
        ),
        (counts.infos, "info", ph::INFO, t.colors.text_muted),
    ];
    if kinds.iter().all(|(n, ..)| *n == 0) {
        ui.muted_label("none")
            .on_hover_text("The checks that ran found nothing about it");
        return;
    }
    ui.spacing_mut().item_spacing.x = t.space.s;
    for (n, kind, sign, ink) in kinds.into_iter().filter(|(n, ..)| *n > 0) {
        let said = format!("{n} {kind}{}", if n == 1 { "" } else { "s" });
        let text = draw::with_icon(ui, (Side::Before, sign), &n.to_string(), ink);
        let response = ui.label(text);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &said));
        response.on_hover_text(&said);
    }
}

/// The footprint without its library, which shows on hover
fn footprint(ui: &mut Ui, name: Option<&str>) {
    let short = name.map(|n| n.split_once(':').map_or(n, |(_, short)| short));
    let response = draw::text_or_dash(ui, short, "The schematic names no footprint");
    if let Some(name) = name {
        response.on_hover_text(name);
    }
}

/// The first sheet has no name of its own
pub(crate) fn sheet(ui: &mut Ui, path: &str) {
    if path == ROOT_SHEET {
        ui.muted_label("top sheet")
            .on_hover_text("The first sheet of the board, which holds the others");
        return;
    }
    draw::text_or_dash(ui, Some(path), "");
}

fn supply(ui: &mut Ui, part: &PartRow) {
    if part.supply.is_none() {
        draw::text_or_dash(ui, None, "No pin of the part is known to take a supply");
        return;
    }
    let rails: Vec<&str> = part.rails.iter().map(|r| r.name.as_str()).collect();
    draw::supply(ui, part.supply.as_ref())
        .on_hover_text(format!("Supplied from {}", rails.join(", ")));
}

/// Says why no row is there; whether the person wants every part back
fn none_left(ui: &mut Ui, has_none: bool) -> bool {
    if has_none {
        let _nothing_to_click = EmptyState::new("No parts")
            .text("The boards in scope have no parts.")
            .show(ui);
        return false;
    }
    let clear = EmptyAction::new(CLEAR, "Clear the filters", "Show every part again");
    let shown = EmptyState::new("No part matches the filters")
        .action(clear)
        .show(ui);
    shown.clicked.is_some()
}
