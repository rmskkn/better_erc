//! The calculations as a terminal shows them.

use super::{
    CalcReport, Calculation, Cell, Entry, Input, InputKind, InputSpec, ItemName, Placed, Unknowns,
    unknowns_title,
};
use crate::lookup::text::{BOLD, Cell as Shown, DIM, WARN, paint, plain, table};
use erc_calc::{Table, Value};
use std::fmt::Write as _;

/// How far the figures of an entry are indented
const INDENT: &str = "    ";

/// A value with its reason when it is unknown: `unknown: no source gives it`
pub(super) fn in_words(value: &Value) -> String {
    match value.reason() {
        Some(reason) => format!("unknown: {reason}"),
        None => value.show(),
    }
}

/// The field of a table in words
pub(super) fn cell(cell: &Cell<ItemName>) -> String {
    match cell {
        Cell::Item { item } => item.to_string(),
        Cell::Value { value } => match value.show_ends() {
            Some(ends) => format!("{} ({ends})", value.show()),
            None => in_words(value),
        },
    }
}

/// Everything the figures of an entry rest on, each once
pub(super) fn inputs<S>(entry: &Entry<S>) -> Vec<&Input> {
    let mut out: Vec<&Input> = Vec::new();
    for input in entry.figures.iter().flat_map(|f| &f.inputs) {
        if !out.contains(&input) {
            out.push(input);
        }
    }
    out
}

/// The title of an entry with its board
pub(super) fn title(placed: &Placed<ItemName>) -> String {
    match &placed.on {
        Some(on) => format!("{} on {on}", placed.entry.title),
        None => placed.entry.title.clone(),
    }
}

impl CalcReport {
    /// The report as text, coloured when `colour`
    pub fn render(&self, unknowns: Unknowns, colour: bool) -> String {
        let mut out = String::new();
        if let Some(state) = &self.state {
            let _ = writeln!(out, "Power state: {state}");
        }
        for section in &self.sections {
            let _ = writeln!(out, "\n{}", paint(colour, BOLD, &section.title));
            for note in &section.notes {
                let _ = writeln!(out, "  {}", paint(colour, DIM, note));
            }
            let (known, unknown) = section.split();
            for placed in known {
                entry(&mut out, placed, colour);
            }
            if unknown.is_empty() {
                continue;
            }
            let title = paint(colour, BOLD, &unknowns_title(unknown.len()));
            let more = match unknowns {
                Unknowns::Folded => paint(colour, DIM, " (--all shows them)"),
                Unknowns::Shown => String::new(),
            };
            let _ = writeln!(out, "\n  {title}{more}");
            if let Some(missing) = &section.missing {
                let _ = writeln!(out, "{INDENT}{missing}");
            }
            if unknowns == Unknowns::Shown {
                for placed in unknown {
                    entry(&mut out, placed, colour);
                }
            }
        }
        out
    }
}

fn entry(out: &mut String, placed: &Placed<ItemName>, colour: bool) {
    let of = &placed.entry;
    let _ = writeln!(out, "\n  {}", paint(colour, BOLD, &title(placed)));
    let rows: Vec<Vec<Shown>> = of
        .figures
        .iter()
        .map(|figure| {
            let value = figure.value.show();
            // The reason of an unknown value is a sentence and goes last, where it widens no column
            let (value, more) = match figure.value.reason() {
                Some(reason) => (Shown(value, WARN), reason.to_owned()),
                None => (plain(value), figure.value.show_ends().unwrap_or_default()),
            };
            vec![plain(figure.name.as_str()), value, Shown(more, DIM)]
        })
        .collect();
    table(out, INDENT, &rows, colour);
    for of in &of.tables {
        rows_of(out, of, colour);
    }
    for note in &of.notes {
        let _ = writeln!(out, "{INDENT}{note}");
    }
    let rests: Vec<Vec<Shown>> = inputs(of)
        .into_iter()
        .map(|input| {
            let style = if input.source.is_estimate() {
                WARN
            } else {
                DIM
            };
            vec![
                plain(input.name.as_str()),
                plain(input.value.show()),
                Shown(input.source.to_string(), style),
            ]
        })
        .collect();
    if !rests.is_empty() {
        let _ = writeln!(out, "{INDENT}{}", paint(colour, DIM, "It rests on"));
        table(out, "      ", &rests, colour);
    }
}

fn rows_of(out: &mut String, of: &Table<ItemName>, colour: bool) {
    let _ = writeln!(out, "{INDENT}{}", paint(colour, DIM, &of.name));
    let head = of.columns.iter().map(|c| Shown(c.title.clone(), DIM));
    let mut rows = vec![head.collect::<Vec<_>>()];
    rows.extend(
        of.rows
            .iter()
            .map(|row| row.iter().map(|c| plain(cell(c))).collect()),
    );
    table(out, "      ", &rows, colour);
}

/// The list of calculations as text, each with its inputs
pub fn render_list(calcs: &[&Calculation], colour: bool) -> String {
    let mut out = String::new();
    let rows: Vec<Vec<Shown>> = calcs
        .iter()
        .map(|c| vec![Shown(c.name.to_owned(), BOLD), plain(c.summary)])
        .collect();
    table(&mut out, "", &rows, colour);
    for calc in calcs.iter().filter(|c| !c.inputs.is_empty()) {
        let name = paint(colour, BOLD, calc.name);
        let _ = writeln!(out, "\nInputs of {name}, given as --set KEY=VALUE:");
        let rows: Vec<Vec<Shown>> = calc
            .inputs
            .iter()
            .map(|i| {
                vec![
                    Shown(i.key.to_owned(), BOLD),
                    plain(takes(i)),
                    plain(i.help),
                ]
            })
            .collect();
        table(&mut out, "  ", &rows, colour);
    }
    out
}

/// What an input takes, in words
fn takes(input: &InputSpec) -> String {
    match input.kind {
        InputKind::Net => "a net".to_owned(),
        InputKind::Part => "a part".to_owned(),
        InputKind::Number { unit, default, .. } => match default {
            Some(default) => format!("a number, else {}", unit.show(default)),
            None => format!("a number in {}", unit.symbol()),
        },
        InputKind::Choice { options, default } => {
            let keys: Vec<&str> = options.iter().map(|o| o.key).collect();
            format!("{}, else {default}", keys.join(" or "))
        }
    }
}
