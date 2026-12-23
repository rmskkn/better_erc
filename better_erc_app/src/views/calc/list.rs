//! The list on the left: the calculations, and under each its entries.

use super::query::{Entry, Line, Sections, members};
use crate::draw;
use crate::session::Focus;
use better_erc::calc::unknowns_title;
use egui::{Align, Label, Layout, RichText, Sense, Ui};
use egui_extras::{Column, TableBuilder, TableRow};
use ve_theme::UiExt;

const HEAD_HEIGHT: f32 = 28.0;
const ENTRY_HEIGHT: f32 = 24.0;
const ARROW_SIZE: f32 = 16.0;

/// What a click in the list asks of the view
pub(super) enum Click {
    /// Show or hide the entries of a section
    Fold(usize),
    Calculation(usize),
    Entry(usize, usize),
    /// Show or hide the entries of a section without a known figure
    Unknowns(usize),
}

/// What every line is drawn with
#[derive(Clone, Copy)]
pub(super) struct Shared<'a> {
    pub focus: &'a Focus,
    pub sections: &'a Sections,
    pub lines: &'a [Line],
    /// The section and entry on the right side
    pub open: Option<(usize, Option<usize>)>,
}

/// Draws the lines and gives back what was clicked
pub(super) fn show(ui: &mut Ui, all: Shared<'_>, follow: &mut draw::Follow) -> Option<Click> {
    let place = || {
        all.lines.iter().position(|line| match line {
            Line::Entry(section, at) => {
                let entry = &all.sections[*section].entries[*at];
                all.focus.selects(&members(entry))
            }
            _ => false,
        })
    };
    let mut table = TableBuilder::new(ui)
        .striped(false)
        .auto_shrink(false)
        .sense(Sense::click())
        .cell_layout(Layout::left_to_right(Align::Center))
        .column(Column::remainder().clip(true));
    if let Some(row) = follow.row(all.focus, place) {
        table = table.scroll_to_row(row, None);
    }
    let mut click = None;
    let heights = all.lines.iter().map(|line| match line {
        Line::Calculation(_) => HEAD_HEIGHT,
        _ => ENTRY_HEIGHT,
    });
    table.body(|body| {
        body.heterogeneous_rows(heights, |mut row| {
            let index = row.index();
            let clicked = match all.lines[index] {
                Line::Calculation(at) => head(&mut row, all, (index, at)),
                Line::Note(at) => note(&mut row, all, at),
                Line::Unknowns(at) => unknowns(&mut row, all, (index, at)),
                Line::Missing(at) => {
                    let missing = all.sections[at].missing.as_deref().unwrap_or_default();
                    aside(&mut row, missing).then_some(Click::Calculation(at))
                }
                Line::Entry(section, at) => {
                    let entry = &all.sections[section].entries[at];
                    row.set_selected(all.open == Some((section, Some(at))));
                    line(&mut row, all.focus, entry).then_some(Click::Entry(section, at))
                }
            };
            click = click.take().or(clicked);
        });
    });
    click
}

fn head(row: &mut TableRow<'_, '_>, all: Shared<'_>, (index, at): (usize, usize)) -> Option<Click> {
    let section = &all.sections[at];
    let is_folded = !matches!(
        all.lines.get(index + 1),
        Some(Line::Entry(..) | Line::Note(_) | Line::Unknowns(_))
    );
    row.set_selected(all.open == Some((at, None)));
    let mut folds = false;
    row.col(|ui| {
        let t = ui.tokens();
        if all.open != Some((at, None)) {
            ui.painter()
                .rect_filled(ui.max_rect(), t.radius.s, t.colors.surface_raised);
        }
        ui.add_space(t.space.xs);
        let size = egui::vec2(ARROW_SIZE, ARROW_SIZE);
        if section.entries.is_empty() {
            ui.allocate_exact_size(size, Sense::hover());
        } else {
            let (_, arrow) = ui.allocate_exact_size(size, Sense::click());
            let openness = if is_folded { 0.0 } else { 1.0 };
            egui::collapsing_header::paint_default_icon(ui, openness, &arrow);
            let help = match is_folded {
                true => "Show its entries",
                false => "Fold its entries away",
            };
            folds = arrow.on_hover_text(help).clicked();
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(t.space.s);
            ui.muted_label(section.entries.len().to_string());
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let title = RichText::new(&section.title).color(t.colors.title);
                ui.add(Label::new(title).truncate());
            });
        });
    });
    let response = row.response().on_hover_ui(|ui| {
        ui.label(&section.summary);
        ui.muted_label("Click: show its inputs and notes");
    });
    match (folds, response.clicked()) {
        (true, _) => Some(Click::Fold(at)),
        (_, true) => Some(Click::Calculation(at)),
        _ => None,
    }
}

/// Why a calculation has no entry, cut to one line: the right side has it whole
fn note(row: &mut TableRow<'_, '_>, all: Shared<'_>, at: usize) -> Option<Click> {
    let section = &all.sections[at];
    let why = match (&section.error, section.notes.first()) {
        (Some(error), _) => error,
        (None, Some(note)) => note,
        (None, None) => "No such circuit",
    };
    aside(row, why).then_some(Click::Calculation(at))
}

/// The head of the group of entries that say nothing; a click opens and closes it
fn unknowns(
    row: &mut TableRow<'_, '_>,
    all: Shared<'_>,
    (index, at): (usize, usize),
) -> Option<Click> {
    let mut after = all.lines[index + 1..].iter();
    let next = after.find(|line| !matches!(line, Line::Missing(_)));
    let is_open = matches!(next, Some(Line::Entry(..)));
    let title = unknowns_title(all.sections[at].split().1.len());
    row.col(|ui| {
        let t = ui.tokens();
        ui.add_space(t.space.xs + ARROW_SIZE + ui.spacing().item_spacing.x);
        let size = egui::vec2(ARROW_SIZE, ARROW_SIZE);
        let (_, arrow) = ui.allocate_exact_size(size, Sense::hover());
        let openness = if is_open { 1.0 } else { 0.0 };
        egui::collapsing_header::paint_default_icon(ui, openness, &arrow);
        let text = RichText::new(title).color(t.colors.text_muted);
        ui.add(Label::new(text).truncate());
    });
    let help = match is_open {
        true => "Click: fold them away",
        false => "Click: show them",
    };
    let response = row.response().on_hover_text(help);
    response.clicked().then_some(Click::Unknowns(at))
}

/// A sentence under a head, cut to one line and whole on hover; whether it was clicked
fn aside(row: &mut TableRow<'_, '_>, why: &str) -> bool {
    row.col(|ui| {
        let t = ui.tokens();
        ui.add_space(t.space.xs + ARROW_SIZE + ui.spacing().item_spacing.x);
        let text = RichText::new(why).color(t.colors.text_muted);
        ui.add(Label::new(text).truncate().show_tooltip_when_elided(false));
    });
    row.response().on_hover_text(why).clicked()
}

fn line(row: &mut TableRow<'_, '_>, focus: &Focus, entry: &Entry) -> bool {
    let items = members(entry);
    row.set_hovered(focus.hovers(&items));
    row.col(|ui| {
        let t = ui.tokens();
        if focus.selects(&items) {
            let mut mark = ui.max_rect();
            mark.set_width(t.stroke.thick);
            ui.painter().rect_filled(mark, 0.0, t.colors.accent);
        }
        ui.add_space(t.space.xs + ARROW_SIZE + ui.spacing().item_spacing.x);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(t.space.s);
            if let Some(on) = &entry.on {
                ui.muted_label(on).on_hover_text("The board or project");
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let title = RichText::new(&entry.entry.title).color(t.colors.text);
                ui.add(Label::new(title).truncate().show_tooltip_when_elided(false));
            });
        });
    });
    let response = row.response().on_hover_ui(|ui| {
        ui.label(&entry.entry.title);
        ui.muted_label("Click: show its figures and select its parts and nets in every view");
    });
    response.clicked()
}
