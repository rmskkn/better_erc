//! The drawing of the changes: groups that fold, and in each its rows. It returns what the person asked for as
//! requests.

use super::panel::CompareFilter;
use super::query::CompareQuery;
use super::rows::{Change, Changes, Row};
use crate::draw::{self, Filtered, Shown, Side};
use crate::session::{Focus, Query, Request};
use better_erc::workspace::ItemRef;
use egui::{Align, Button, Label, Layout, Ui, WidgetInfo, WidgetType};
use egui_extras::{Column, TableBuilder, TableRow};
use std::sync::Arc;
use ve_theme::icons::ph;
use ve_theme::props::filter_field;
use ve_theme::{EmptyAction, EmptyState, Tone, UiExt};

const ROW_HEIGHT: f32 = 22.0;
const FILTER_WIDTH: f32 = 220.0;
const CLEAR: &str = "clear";

/// The columns with their help and first width, in order
const COLUMNS: [(&str, &str, f32); 4] = [
    (
        "Name",
        "The net, the designator, or what the BOM line orders: the order code, else the value with the footprint",
        230.0,
    ),
    ("Change", "How it changed, and what of it", 260.0),
    (
        "Before",
        "What only the older revision has: the pins or parts that are gone, the old name or fields",
        350.0,
    ),
    (
        "Now",
        "What only the open design has: the pins or parts that are new, the new name or fields",
        350.0,
    ),
];

type Answer = <CompareQuery as Query>::Answer;

/// What the table keeps between frames, none of it saved
#[derive(Default)]
pub(super) struct Table {
    shown: Shown<Answer, (String, Option<CompareFilter>)>,
    follow: draw::Follow,
    folded: Vec<CompareFilter>,
}

enum Line {
    /// A kind, and how many of its rows show
    Head(CompareFilter, usize),
    Row(usize),
}

impl Table {
    /// Stays where it is after a click of its own ([`draw::Follow::own`])
    pub(super) fn own(&mut self, requests: &[Request]) {
        self.follow.own(requests);
    }

    /// The filter and how many rows of `total` show; `total` is `None` while the changes are not known
    pub(super) fn filter(&self, ui: &mut Ui, text: &mut String, total: Option<usize>) {
        ui.allocate_ui(
            egui::vec2(FILTER_WIDTH, ui.spacing().interact_size.y),
            |ui| {
                filter_field(ui, text, "Filter by any text of a change");
            },
        );
        if let Some(total) = total {
            ui.muted_label(format!("{} of {total}", self.shown.len()))
                .on_hover_text("The changes that show, of all between the two revisions");
        }
    }

    /// The rows, or that no filter leaves one. `changes` are those of `answer`, with at least one row.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        (focus, page): (&Focus, Filtered<'_, CompareFilter>),
        (answer, changes): (&Arc<Answer>, &Changes),
        text: &mut String,
        out: &mut Vec<Request>,
    ) {
        let key = (text.clone(), page.current.copied());
        let shown = (self.shown).rows(answer, &key, |answer, (text, kind)| match answer {
            Some(Ok(changes)) => changes.shown(text, *kind),
            _ => Vec::new(),
        });
        if shown.is_empty() {
            let clear = EmptyAction::new(CLEAR, "Clear the filters", "Show every change again");
            let empty = EmptyState::new("No change matches the filters").action(clear);
            if empty.show(ui).clicked.is_some() {
                text.clear();
                page.clear(out);
            }
            return;
        }
        let lines = lines(changes, shown, &self.folded, page.current.is_none());
        let place = || {
            lines.iter().position(|line| match line {
                Line::Head(..) => false,
                Line::Row(at) => is(&changes.rows[*at], |items| focus.selects(items)),
            })
        };
        let scroll_to = self.follow.row(focus, place);
        let mut fold = None;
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
                    for (title, help, _) in COLUMNS {
                        header.col(|ui| {
                            ui.muted_label(title).on_hover_text(help);
                        });
                    }
                })
                .body(|body| {
                    body.rows(ROW_HEIGHT, lines.len(), |mut row| {
                        match lines[row.index()] {
                            Line::Head(kind, count) => {
                                let is_folded = self.folded.contains(&kind);
                                if head(&mut row, (kind, count), is_folded) {
                                    fold = Some(kind);
                                }
                            }
                            Line::Row(at) => change_row(&mut row, focus, &changes.rows[at], out),
                        }
                    });
                });
        });
        if let Some(kind) = fold {
            match self.folded.iter().position(|k| *k == kind) {
                Some(at) => {
                    self.folded.remove(at);
                }
                None => self.folded.push(kind),
            }
        }
    }
}

/// The rows that show under the heads of their kinds. Without heads, on a page filtered by one kind, nothing is folded.
fn lines(
    changes: &Changes,
    shown: &[usize],
    folded: &[CompareFilter],
    has_heads: bool,
) -> Vec<Line> {
    if !has_heads {
        return shown.iter().map(|at| Line::Row(*at)).collect();
    }
    let mut lines = Vec::new();
    for kind in CompareFilter::ALL {
        let of_kind = shown.iter().filter(|at| changes.rows[**at].kind == kind);
        let rows: Vec<usize> = of_kind.copied().collect();
        if rows.is_empty() {
            continue;
        }
        lines.push(Line::Head(kind, rows.len()));
        if !folded.contains(&kind) {
            lines.extend(rows.into_iter().map(Line::Row));
        }
    }
    lines
}

/// Whether `test` holds for the items of the open design a row is about
fn is(row: &Row, test: impl FnOnce(&[ItemRef]) -> bool) -> bool {
    match &row.found {
        Some(found) if found.members.is_empty() => test(std::slice::from_ref(&found.named.item)),
        Some(found) => test(&found.members),
        None => false,
    }
}

/// The head of a kind; whether it was clicked, to fold its rows away or show them
fn head(
    row: &mut TableRow<'_, '_>,
    (kind, count): (CompareFilter, usize),
    is_folded: bool,
) -> bool {
    let mut is_clicked = false;
    row.col(|ui| {
        let ink = ui.tokens().colors.title;
        let (sign, action) = match is_folded {
            true => (ph::CARET_RIGHT, "Show"),
            false => (ph::CARET_DOWN, "Fold"),
        };
        let title = format!("{}  {count}", kind.title());
        let text = draw::with_icon(ui, (Side::Before, sign), &title, ink);
        let button = ui.add(Button::new(text).frame(false)).on_hover_ui(|ui| {
            ui.label(kind.help());
            ui.muted_label(match is_folded {
                true => "Click: show its rows",
                false => "Click: fold its rows away",
            });
        });
        let said = format!("{action} {}: {count}", kind.title());
        button.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &said));
        is_clicked = button.clicked();
    });
    for _ in 1..COLUMNS.len() {
        row.col(|_| {});
    }
    is_clicked
}

fn change_row(row: &mut TableRow<'_, '_>, focus: &Focus, change: &Row, out: &mut Vec<Request>) {
    row.set_selected(is(change, |items| focus.selects(items)));
    row.set_hovered(is(change, |items| focus.hovers(items)));
    row.col(|ui| name(ui, focus, change, out));
    row.col(|ui| {
        let (tone, help) = match change.change {
            Change::Added => (Tone::Accent, "Only the open design has it"),
            Change::Removed => (Tone::Off, "Only the older revision has it"),
            Change::Renamed => (Tone::Neutral, "The same pins under another name"),
            Change::Changed => (Tone::Neutral, "Both have it, and it is not the same"),
        };
        ui.badge(change.change.word(), tone, help);
        if !change.what.is_empty() {
            list(ui, &change.what);
        }
    });
    row.col(|ui| side(ui, &change.before, why_nothing_before(change)));
    row.col(|ui| side(ui, &change.now, why_nothing_now(change)));
}

fn name(ui: &mut Ui, focus: &Focus, change: &Row, out: &mut Vec<Request>) {
    if let Some(found) = &change.found {
        draw::name(ui, focus, &found.named, &found.members, out);
        return;
    }
    let label = Label::new(&change.name)
        .truncate()
        .show_tooltip_when_elided(false);
    ui.add(label).on_hover_ui(|ui| {
        ui.label(&change.name);
        if let Some(why) = change.why_not_found() {
            ui.muted_label(why);
        }
    });
}

/// The texts in a line, cut to the room there is, all of them on hover
fn list(ui: &mut Ui, texts: &[String]) {
    let text = texts.join(", ");
    let label = Label::new(&text).truncate().show_tooltip_when_elided(false);
    ui.add(label).on_hover_text(text);
}

fn side(ui: &mut Ui, texts: &[String], why_none: &str) {
    if texts.is_empty() {
        draw::text_or_dash(ui, None, why_none);
        return;
    }
    list(ui, texts);
}

fn why_nothing_before(change: &Row) -> &'static str {
    match change.change {
        Change::Added => "The older revision does not have it",
        Change::Removed => "The comparison does not tell what the part was",
        Change::Renamed | Change::Changed => "Nothing is gone",
    }
}

fn why_nothing_now(change: &Row) -> &'static str {
    match change.change {
        Change::Added if change.found.is_none() => {
            "Several parts have this designator: which one is new is not known"
        }
        Change::Added => "The schematic gives no value",
        Change::Removed => "The open design does not have it",
        Change::Renamed | Change::Changed => "Nothing is new",
    }
}
