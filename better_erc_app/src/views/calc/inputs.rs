//! The inputs of a calculation as fields, from what the calculation declares.

use crate::session::Session;
use better_erc::calc::{Calculation, Choice, Given, InputKind, InputSpec};
use better_erc::workspace::{Item, Scope};
use egui::{ComboBox, Ui};
use std::collections::BTreeMap;
use ve_theme::props::{PropertyRow, filter_field};
use ve_theme::{ActionButton, UiExt};

const FIELD_WIDTH: f32 = 220.0;

/// The texts in the fields, by calculation and key, until Enter or a click elsewhere hands them over
pub(super) type Typed = BTreeMap<(&'static str, &'static str), String>;

/// Draws the inputs of `calc`; `given` has what counts, `typed` what is being written
pub(super) fn show(
    ui: &mut Ui,
    calc: &Calculation,
    given: &mut Given,
    typed: &mut Typed,
    (session, scope): (&Session, &Scope),
) {
    if calc.inputs.is_empty() {
        return;
    }
    ui.section_header("Inputs", "What you can give the calculation");
    for input in calc.inputs {
        let row = PropertyRow::new(input.title)
            .tooltip(input.help)
            .hint(input.help);
        row.show(ui, |ui| match input.kind {
            InputKind::Choice { options, default } => choice(ui, input, (options, default), given),
            InputKind::Net | InputKind::Part | InputKind::Number { .. } => {
                ui.horizontal(|ui| {
                    let text = typed
                        .entry((calc.name, input.key))
                        .or_insert_with(|| given.get(input.key).cloned().unwrap_or_default());
                    field(ui, input, text, given);
                    if !matches!(input.kind, InputKind::Number { .. }) {
                        from_selection(ui, input, text, given, (session, scope));
                    }
                });
            }
        });
    }
}

fn field(ui: &mut Ui, input: &InputSpec, text: &mut String, given: &mut Given) {
    let hint = match input.kind {
        InputKind::Net => "A net".to_owned(),
        InputKind::Part => "A part".to_owned(),
        InputKind::Number { unit, default, .. } => match default {
            Some(default) => unit.show(default),
            None => format!("From the board, in {}", unit.symbol()),
        },
        InputKind::Choice { .. } => String::new(),
    };
    let size = egui::vec2(FIELD_WIDTH, ui.spacing().interact_size.y);
    let field = ui
        .allocate_ui(size, |ui| filter_field(ui, text, hint))
        .inner;
    let field = field.on_hover_text("Enter hands it over; an empty field takes the default");
    if field.lost_focus() {
        give(given, input.key, text);
    }
}

fn give(given: &mut Given, key: &str, text: &str) {
    match text.trim() {
        "" => given.remove(key),
        text => given.insert(key.to_owned(), text.to_owned()),
    };
}

/// The button that takes the net or part selected in any view
fn from_selection(
    ui: &mut Ui,
    input: &InputSpec,
    text: &mut String,
    given: &mut Given,
    (session, scope): (&Session, &Scope),
) {
    let is_net = matches!(input.kind, InputKind::Net);
    let focus = session.focus();
    // A net is selected with its members on every board: each has the same name in the circuit
    let selected = focus.selection.iter().find(|i| match &i.item {
        Item::Net(_) => is_net,
        Item::Part(_) => !is_net,
        _ => false,
    });
    let (label, why_not) = match is_net {
        true => ("Use the selected net", "No net is selected"),
        false => ("Use the selected part", "No part is selected"),
    };
    let button = ActionButton::new(label, "Takes what is selected in any view")
        .disabled_because(selected.is_none().then_some(why_not));
    if ui.add(button).clicked()
        && let Some(item) = selected
        && let Some(name) = session.workspace().select(scope).name_in_circuit(item)
    {
        give(given, input.key, &name);
        *text = name;
    }
}

fn choice(
    ui: &mut Ui,
    input: &InputSpec,
    (options, default): (&[Choice], &str),
    given: &mut Given,
) {
    let mut picked = given
        .get(input.key)
        .map_or(default, String::as_str)
        .to_owned();
    let title = |key: &str| {
        let option = options.iter().find(|o| o.key == key);
        option.map_or(key, |o| o.title).to_owned()
    };
    let combo = ComboBox::from_id_salt(input.key)
        .selected_text(title(&picked))
        .width(FIELD_WIDTH);
    let shown = combo.show_ui(ui, |ui| {
        for option in options {
            ui.selectable_value(&mut picked, option.key.to_owned(), option.title);
        }
    });
    shown.response.on_hover_text(input.help);
    match picked == default {
        true => given.remove(input.key),
        false => given.insert(input.key.to_owned(), picked),
    };
}
