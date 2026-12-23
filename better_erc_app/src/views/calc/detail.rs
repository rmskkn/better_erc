//! The right side: an entry with its figures, tables, curves and notes, or a calculation with its inputs.

use super::curve;
use super::query::Entry;
use crate::draw;
use crate::session::{Focus, Request};
use better_erc::calc::{Cell, Figure, Input, Section, Table, Value, unknowns_title};
use better_erc::workspace::query::CalcItem;
use egui::{Grid, Label, RichText, ScrollArea, Ui};
use ve_theme::props::notice;
use ve_theme::{Tone, UiExt};

/// The columns of the figures: the name, then the value; the ends of the tolerance have the rest
const NAME_WIDTH: f32 = 190.0;
const VALUE_WIDTH: f32 = 130.0;
/// Two columns of a table stand at least so far apart
const CELL_GAP: f32 = 16.0;

/// Draws a calculation: what it works out, its inputs through `inputs`, and its notes
pub(super) fn calculation(ui: &mut Ui, section: &Section<CalcItem>, inputs: impl FnOnce(&mut Ui)) {
    pane(ui, ("calculation", &section.name), |ui| {
        title(ui, &section.title);
        ui.add(Label::new(&section.summary).wrap());
        if let Some(error) = &section.error {
            notice(ui, Tone::Crit, error.as_str());
        }
        inputs(ui);
        if let Some(missing) = &section.missing {
            ui.section_header(
                unknowns_title(section.split().1.len()),
                "The data that most of them lack",
            );
            ve_basics::copyable(ui, |ui| ui.add(Label::new(missing).wrap()));
        }
        notes(ui, &section.notes);
    });
}

/// Draws an entry
pub(super) fn entry(ui: &mut Ui, focus: &Focus, placed: &Entry, out: &mut Vec<Request>) {
    let of = &placed.entry;
    // Another entry starts at its top
    pane(ui, ("entry", &of.title, &placed.on), |ui| {
        ui.horizontal_wrapped(|ui| {
            title(ui, &of.title);
            if let Some(on) = &placed.on {
                ui.badge(on, Tone::Neutral, "The board or project");
            }
        });
        let subjects = of.subjects.iter();
        let subjects = subjects.map(|s| (&s.named, s.members.as_slice()));
        draw::names(ui, focus, subjects, out);
        if !of.figures.is_empty() {
            ui.section_header(
                "Figures",
                "Each value with the lowest and highest over the tolerances. The pointer on one shows what it rests on",
            );
            for figure in &of.figures {
                self::figure(ui, figure);
            }
        }
        for curve in &of.curves {
            ui.section_header(&curve.name, curve::HELP);
            curve::show(ui, curve);
        }
        for (at, of) in of.tables.iter().enumerate() {
            ui.section_header(
                &of.name,
                "The pointer on a column's head shows what it means",
            );
            table(ui, focus, (at, of), out);
        }
        notes(ui, &of.notes);
        rests_on(ui, &of.figures);
    });
}

fn pane(ui: &mut Ui, key: impl std::hash::Hash + std::fmt::Debug, add: impl FnOnce(&mut Ui)) {
    let area = ScrollArea::vertical().id_salt(key).auto_shrink(false);
    area.show(ui, |ui| {
        let t = ui.tokens();
        ui.spacing_mut().item_spacing.y = t.space.s;
        egui::Frame::new().inner_margin(t.space.m).show(ui, add);
    });
}

fn title(ui: &mut Ui, text: &str) {
    let t = ui.tokens();
    let text = RichText::new(text)
        .size(t.type_scale.title.size)
        .color(t.colors.text);
    ve_basics::copyable(ui, |ui| ui.add(Label::new(text).wrap()));
}

fn notes(ui: &mut Ui, notes: &[String]) {
    if notes.is_empty() {
        return;
    }
    ui.section_header("Notes", "What holds beside the figures");
    ve_basics::copyable(ui, |ui| {
        for note in notes {
            ui.add(Label::new(note).wrap());
        }
    });
}

fn figure(ui: &mut Ui, figure: &Figure) {
    let t = ui.tokens();
    let muted = |text: String| RichText::new(text).color(t.colors.text_muted);
    let row = ui.horizontal_top(|ui| {
        let height = ui.spacing().interact_size.y;
        let fixed = |ui: &mut Ui, width: f32, text: RichText| {
            let layout = egui::Layout::top_down(egui::Align::Min);
            ui.allocate_ui_with_layout(egui::vec2(width, height), layout, |ui| {
                ui.set_min_width(width);
                ui.add(Label::new(text).wrap());
            });
        };
        fixed(ui, NAME_WIDTH, muted(figure.name.clone()));
        let (value, more) = match &figure.value {
            Value::Unknown { reason } => (muted("unknown".to_owned()), Some(reason.clone())),
            value => (
                RichText::new(value.show()).color(t.colors.text).strong(),
                value.show_ends(),
            ),
        };
        match (&figure.value, more) {
            (Value::Number { .. } | Value::Unknown { .. }, more) => {
                fixed(ui, VALUE_WIDTH, value);
                if let Some(more) = more {
                    ve_basics::copyable(ui, |ui| ui.add(Label::new(muted(more)).wrap()));
                }
            }
            // A range or words take the room of both
            (Value::Range { .. } | Value::Text { .. }, _) => {
                ui.add(Label::new(value).wrap());
            }
        }
    });
    row.response.on_hover_ui(|ui| {
        ui.label(&figure.help);
        for input in &figure.inputs {
            ui.muted_label(format!(
                "{} = {}, {}",
                input.name,
                input.value.show(),
                draw::source(&input.source)
            ));
        }
    });
}

/// What the figures were computed from, each once; a guess in the colour of a warning
fn rests_on(ui: &mut Ui, figures: &[Figure]) {
    let mut inputs: Vec<&Input> = Vec::new();
    for input in figures.iter().flat_map(|f| &f.inputs) {
        if !inputs.contains(&input) {
            inputs.push(input);
        }
    }
    if inputs.is_empty() {
        return;
    }
    ui.section_header(
        "Where from",
        "The values that the figures were computed from, each with its source",
    );
    ve_basics::copyable(ui, |ui| {
        for input in inputs {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add(Label::new(format!("{} = {}", input.name, input.value.show())).wrap());
                let t = ui.tokens();
                let ink = match input.source.is_estimate() {
                    true => t.legible(t.colors.warn, ui.visuals().panel_fill),
                    false => t.colors.text_muted,
                };
                let source = RichText::new(draw::source(&input.source)).color(ink);
                ui.add(Label::new(source).wrap());
            });
        }
    });
}

fn table(
    ui: &mut Ui,
    focus: &Focus,
    (at, table): (usize, &Table<CalcItem>),
    out: &mut Vec<Request>,
) {
    let area = ScrollArea::horizontal().id_salt(("table", at));
    area.show(ui, |ui| {
        let grid = Grid::new(("rows", at)).spacing(egui::vec2(CELL_GAP, ui.tokens().space.xs));
        grid.show(ui, |ui| {
            for column in &table.columns {
                ui.muted_label(&column.title).on_hover_text(&column.help);
            }
            ui.end_row();
            for row in &table.rows {
                for cell in row {
                    match cell {
                        Cell::Item { item } => {
                            draw::name(ui, focus, &item.named, &item.members, out);
                        }
                        Cell::Value { value } => self::value(ui, value),
                    }
                }
                ui.end_row();
            }
        });
    });
}

/// A value of a table; what does not fit in the field shows on hover
fn value(ui: &mut Ui, value: &Value) {
    match (value.reason(), value.show_ends()) {
        (Some(reason), _) => {
            ui.muted_label("unknown").on_hover_text(reason);
        }
        (None, Some(ends)) => {
            ui.label(value.show())
                .on_hover_text(format!("{ends} over the tolerances"));
        }
        (None, None) => {
            ui.label(value.show());
        }
    }
}
