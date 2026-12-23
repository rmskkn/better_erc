//! The programmer report (RPT-13): what a firmware programmer needs of a controller's pins, as Markdown that is read
//! without the app.

use super::query::{Controller, Group, PinRow, Told};
use std::fmt::Write as _;
use std::path::Path;

const DASH: &str = "—";

/// The report on a controller
pub(super) fn markdown(c: &Controller) -> String {
    let mut out = String::new();
    let value = c.value.as_deref().unwrap_or("controller");
    line(&mut out, &format!("# {}: pins of the {value}", c.part.name));
    line(
        &mut out,
        &format!(
            "Design: {}. Made by better_erc from the schematic. {DASH} means that the design and the part data do not \
             tell. A \"?\" marks what is read from a name and not stated.",
            c.part.item.project
        ),
    );
    conflicts(&mut out, c);
    used(&mut out, c);
    free(&mut out, c);
    i2c(&mut out, c);
    limits(&mut out, c);
    alternates(&mut out, c);
    out
}

/// Writes the report to a file
///
/// # Errors
///
/// The path and why it cannot be written, for the person.
pub(super) fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("{} was not saved: {e}", path.display()))
}

/// The name the save dialog suggests
pub(super) fn file_name(c: &Controller) -> String {
    let safe = |c: char| if c.is_alphanumeric() { c } else { '-' };
    let part: String = c.part.name.chars().map(safe).collect();
    format!("{part}-pins.md")
}

fn line(out: &mut String, text: &str) {
    out.push_str(text);
    out.push_str("\n\n");
}

fn conflicts(out: &mut String, c: &Controller) {
    line(out, "## Conflicts");
    if let Some(why) = &c.not_known {
        let what = match c.conflicts.is_empty() {
            true => "Conflicts are not known",
            false => "There may be more conflicts",
        };
        line(out, &format!("{what}: {}.", one_line(why)));
        if c.conflicts.is_empty() {
            return;
        }
    }
    if c.conflicts.is_empty() {
        return line(out, "None found.");
    }
    for conflict in &c.conflicts {
        let f = &conflict.finding;
        let fix = f.fix.as_ref().map(|fix| format!(". Fix: {fix}"));
        let text = format!(
            "{}{}",
            f.message.trim_end_matches('.'),
            fix.unwrap_or_default()
        );
        push(out, &format!("- {}: {}", f.check, one_line(&text)));
    }
    out.push('\n');
}

fn used(out: &mut String, c: &Controller) {
    line(out, "## Pins in use");
    let rows = c
        .pins
        .iter()
        .filter(|p| !p.is_free && p.group != Group::Supply)
        .map(|p| {
            let af = p.function.value.as_ref().and_then(|f| f.af);
            vec![
                p.number.clone(),
                p.port.clone(),
                p.net
                    .as_ref()
                    .map_or_else(|| "not connected".to_owned(), |n| n.net.name.clone()),
                told(&p.function, |f| f.name.clone()),
                af.map_or_else(|| DASH.to_owned(), |af| format!("AF{af}")),
                told(&p.direction, |d| d.name().to_owned()),
                at_reset(p),
                told(&p.rom, Clone::clone),
                told(&p.pull_inside, Clone::clone),
                outside(p),
                told(&p.volts, |v| format!("{v} V")),
                far(p),
            ]
        });
    table(
        out,
        &[
            "Pin",
            "Port",
            "Net",
            "Function",
            "AF",
            "Direction",
            "At reset",
            "ROM bootloader",
            "Pull inside at reset",
            "Pull outside",
            "Supply",
            "Connected to",
        ],
        rows,
    );
}

fn free(out: &mut String, c: &Controller) {
    line(out, "## Free pins");
    let rows = c.pins.iter().filter(|p| p.is_free).map(|p| {
        vec![
            p.number.clone(),
            p.port.clone(),
            told(&p.function, |f| f.name.clone()),
            at_reset(p),
            told(&p.rom, Clone::clone),
        ]
    });
    table(
        out,
        &["Pin", "Port", "Function", "At reset", "ROM bootloader"],
        rows,
    );
}

fn i2c(out: &mut String, c: &Controller) {
    if c.i2c.is_empty() {
        return;
    }
    line(out, "## I2C addresses");
    let rows = c.i2c.iter().map(|d| {
        vec![
            d.bus.clone(),
            d.part.clone(),
            told(&d.address, Clone::clone),
        ]
    });
    table(out, &["Bus", "Part", "7-bit address"], rows);
}

fn limits(out: &mut String, c: &Controller) {
    let known = c.pins.iter().filter(|p| p.group != Group::Supply);
    let mut rows = known
        .filter_map(|p| {
            let limits = p.limits.value.clone()?;
            Some(vec![
                p.number.clone(),
                p.port.clone(),
                limits,
                p.limits.why.clone(),
            ])
        })
        .peekable();
    if rows.peek().is_some() {
        line(out, "## Limits");
        table(out, &["Pin", "Port", "Limits", "Source"], rows);
    }
}

fn alternates(out: &mut String, c: &Controller) {
    let mut rows = c
        .pins
        .iter()
        .filter_map(|p| {
            let names = p.alternates.as_ref().filter(|a| !a.is_empty())?;
            Some(vec![p.number.clone(), p.port.clone(), names.join(", ")])
        })
        .peekable();
    if rows.peek().is_some() {
        line(out, "## What each pin can do");
        table(out, &["Pin", "Port", "Functions"], rows);
    }
}

fn told<T>(told: &Told<T>, show: impl Fn(&T) -> String) -> String {
    match &told.value {
        Some(value) if told.is_guess => format!("{}?", show(value)),
        Some(value) => show(value),
        None => DASH.to_owned(),
    }
}

/// The level at reset, with what the hardware does with the pin then
fn at_reset(p: &PinRow) -> String {
    let level = told(&p.reset, Clone::clone);
    match p.roles.is_empty() {
        true => level,
        false => format!("{} ({level})", p.roles.join(", ")),
    }
}

fn outside(p: &PinRow) -> String {
    let pulls: Vec<String> = p
        .pulls_outside
        .iter()
        .map(|pull| {
            let ohms = pull.ohms.as_deref().unwrap_or(DASH);
            format!("{} {ohms} to {} ({})", pull.side, pull.to, pull.part.name)
        })
        .collect();
    match pulls.is_empty() {
        true => "none".to_owned(),
        false => pulls.join("; "),
    }
}

fn far(p: &PinRow) -> String {
    let ends: Vec<String> = p
        .far
        .iter()
        .map(|end| {
            let signal = end.signal.as_ref().map(|s| format!(" {s}"));
            let part = end.part.as_ref().map(|s| format!(" ({s})"));
            let through = match end.through.is_empty() {
                true => String::new(),
                false => format!(" through {}", end.through.join(", ")),
            };
            format!(
                "{}{}{}{through}",
                end.pin.name,
                signal.unwrap_or_default(),
                part.unwrap_or_default()
            )
        })
        .collect();
    match ends.is_empty() {
        true => "none".to_owned(),
        false => ends.join("; "),
    }
}

/// A Markdown table, or that there is nothing to list
fn table(out: &mut String, titles: &[&str], rows: impl Iterator<Item = Vec<String>>) {
    let mut rows = rows.peekable();
    if rows.peek().is_none() {
        return line(out, "None.");
    }
    push(out, &format!("| {} |", titles.join(" | ")));
    push(out, &format!("|{}", "---|".repeat(titles.len())));
    for row in rows {
        let cells: Vec<String> = row.iter().map(|cell| escaped(cell)).collect();
        push(out, &format!("| {} |", cells.join(" | ")));
    }
    out.push('\n');
}

fn push(out: &mut String, text: &str) {
    writeln!(out, "{text}").expect("a string takes every write");
}

/// A text that does not break its table row
fn escaped(text: &str) -> String {
    one_line(text).replace('|', "\\|")
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_stays_in_its_row() {
        let mut out = String::new();
        let row = vec!["a|b".to_owned(), "two\nlines".to_owned()];
        table(&mut out, &["A", "B"], std::iter::once(row));
        assert_eq!(out, "| A | B |\n|---|---|\n| a\\|b | two lines |\n\n");
    }

    #[test]
    fn a_file_that_cannot_be_written_is_named() {
        let error = write(Path::new("/no such directory/pins.md"), "x").unwrap_err();
        assert!(error.starts_with("/no such directory/pins.md was not saved: "));
    }
}
