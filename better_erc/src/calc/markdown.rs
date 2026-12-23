//! The calculations as Markdown, for a design document or a pull request.

use super::text::{cell, in_words, inputs, title};
use super::{CalcReport, Calculation, ItemName, Placed, Unknowns, unknowns_title};
use std::fmt::Write as _;

/// A text as the field of a table
fn field(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

fn row(out: &mut String, fields: impl IntoIterator<Item = String>) {
    out.push('|');
    for text in fields {
        let _ = write!(out, " {} |", field(&text));
    }
    out.push('\n');
}

fn head(out: &mut String, titles: &[&str]) {
    row(out, titles.iter().map(|t| (*t).to_owned()));
    let _ = writeln!(out, "|{}", " --- |".repeat(titles.len()));
}

impl CalcReport {
    /// The report as Markdown
    pub fn markdown(&self, unknowns: Unknowns) -> String {
        let mut out = format!("# Calculations of {}\n", self.design);
        if let Some(state) = &self.state {
            let _ = writeln!(out, "\nPower state: {state}");
        }
        for section in &self.sections {
            let _ = writeln!(out, "\n## {}", section.title);
            for note in &section.notes {
                let _ = writeln!(out, "\n{note}");
            }
            let (known, unknown) = section.split();
            for placed in known {
                entry(&mut out, placed);
            }
            if unknown.is_empty() {
                continue;
            }
            let _ = writeln!(out, "\n**{}**", unknowns_title(unknown.len()));
            if let Some(missing) = &section.missing {
                let _ = writeln!(out, "\n{missing}");
            }
            if unknowns == Unknowns::Shown {
                for placed in unknown {
                    entry(&mut out, placed);
                }
            }
        }
        out
    }
}

fn entry(out: &mut String, placed: &Placed<ItemName>) {
    let of = &placed.entry;
    let _ = writeln!(out, "\n### {}\n", title(placed));
    head(out, &["Figure", "Value", "Lowest to highest"]);
    for figure in &of.figures {
        let ends = figure.value.show_ends().unwrap_or_default();
        row(out, [figure.name.clone(), in_words(&figure.value), ends]);
    }
    for table in &of.tables {
        let _ = writeln!(out, "\n{}:\n", table.name);
        let titles: Vec<&str> = table.columns.iter().map(|c| c.title.as_str()).collect();
        head(out, &titles);
        for cells in &table.rows {
            row(out, cells.iter().map(cell));
        }
    }
    for note in &of.notes {
        let _ = writeln!(out, "\n{note}");
    }
    let rests = inputs(of);
    if !rests.is_empty() {
        let _ = writeln!(out, "\nThe figures rest on:\n");
        head(out, &["Input", "Value", "Source"]);
        for input in rests {
            let source = input.source.to_string();
            row(out, [input.name.clone(), input.value.show(), source]);
        }
    }
}

/// The list of calculations as a Markdown table
pub fn markdown_list(calcs: &[&Calculation]) -> String {
    let mut out = String::new();
    head(&mut out, &["Name", "Calculation", "What it gives"]);
    for calc in calcs {
        let name = format!("`{}`", calc.name);
        row(
            &mut out,
            [name, calc.title.to_owned(), calc.summary.to_owned()],
        );
    }
    out
}
