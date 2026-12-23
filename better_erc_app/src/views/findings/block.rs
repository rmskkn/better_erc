//! The lines of a block: what several findings say, each of them with its own values (RPT-28), and what a finding leads
//! to (RPT-29).

use super::list::{self, Shared, lead, selected_mark, set_state, tail};
use super::query::{Item, Row};
use super::sign::sign;
use crate::session::Request;
use better_erc::workspace::query::FindingBlock;
use egui::{Align, Label, Layout, RichText, Ui};
use egui_extras::TableRow;
use ve_theme::UiExt;

pub(super) const LINE_HEIGHT: f32 = 24.0;
/// Between the values of a finding
const SEPARATOR: &str = "·";
/// With less room than this, the rest of a value is left to the hover text
const ROOM_MIN: f32 = 16.0;

/// The message of a block with its gaps; a click opens its first finding
pub(super) fn head<'a>(
    row: &mut TableRow<'_, '_>,
    all: Shared<'a>,
    block: &FindingBlock,
) -> Option<&'a Row> {
    let first = &all.findings.rows[block.members[0].row];
    row.col(|ui| {
        let t = ui.tokens();
        ui.add_space(t.space.xs);
        ui.horizontal_top(|ui| {
            ui.add_space(t.space.m);
            lead(ui, first);
            ui.vertical(|ui| {
                let message = RichText::new(&block.message).color(t.colors.text);
                let message = Label::new(message).truncate();
                ui.add(message.show_tooltip_when_elided(false));
                ui.muted_label(format!("{} findings", block.members.len()));
            });
        });
    });
    let response = row.response().on_hover_ui(|ui| {
        ui.label(&block.message);
        ui.muted_label("The findings below say this, each with its own names and values");
        ui.muted_label("Click: open the first of them");
    });
    response.clicked().then_some(first)
}

/// A finding of a block, by its place there: its name in the run, and what it has in the gaps
pub(super) fn member<'a>(
    row: &mut TableRow<'_, '_>,
    all: Shared<'a>,
    (block, member): (&FindingBlock, usize),
    out: &mut Vec<Request>,
) -> Option<&'a Row> {
    let values = &block.members[member].values;
    let finding = &all.findings.rows[block.members[member].row];
    line(row, all, finding, |ui| {
        let id = RichText::new(format!("#{}", finding.found.short_id)).monospace();
        ui.muted_label(id);
        let lead = ui.tokens().space.m + list::LEAD_WIDTH;
        ui.add_space((lead - ui.min_rect().width()).max(0.0));
        for (at, value) in values.iter().enumerate() {
            if at > 0 {
                ui.muted_label(SEPARATOR);
            }
            show_value(ui, all, (finding, value), out);
        }
        let unnamed = unnamed(finding, &block.message, values);
        if !unnamed.is_empty() {
            list::items_in_a_line(ui, all.focus, &unnamed, out);
        }
    })
}

/// A finding that follows from the one above it
pub(super) fn consequence<'a>(
    row: &mut TableRow<'_, '_>,
    all: Shared<'a>,
    finding: &'a Row,
) -> Option<&'a Row> {
    line(row, all, finding, |ui| {
        let t = ui.tokens();
        ui.add_space(list::LEAD_WIDTH);
        ui.muted_label("leads to");
        sign(ui, finding.found.severity);
        ui.label(finding.found.severity.name());
        ui.muted_label(RichText::new(&finding.found.check).monospace());
        let message = RichText::new(&finding.found.message).color(t.colors.text);
        let message = Label::new(message).truncate();
        ui.add(message.show_tooltip_when_elided(false));
    })
}

/// A line about `finding`: what `show` draws, then the board and the marks; the finding when it was clicked
fn line<'a>(
    row: &mut TableRow<'_, '_>,
    all: Shared<'a>,
    finding: &'a Row,
    show: impl FnOnce(&mut Ui),
) -> Option<&'a Row> {
    set_state(row, all, finding);
    row.col(|ui| {
        selected_mark(ui, all, finding);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            tail(ui, all, finding);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let space = ui.tokens().space.m;
                ui.add_space(space);
                show(ui);
            });
        });
    });
    let response = row.response().on_hover_ui(|ui| {
        ui.label(format!("{} {}", finding.found.check, finding.found.title));
        ui.label(&finding.found.message);
        ui.muted_label("Click: open it and select its items in every view");
    });
    response.clicked().then_some(finding)
}

/// A value of a finding: the items it names take a click, as everywhere
fn show_value(
    ui: &mut Ui,
    all: Shared<'_>,
    (finding, value): (&Row, &str),
    out: &mut Vec<Request>,
) {
    let items: Vec<&Item> = finding.subjects.iter().chain(&finding.related).collect();
    let names: Vec<&str> = items.iter().map(|i| name_in_text(i)).collect();
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for piece in pieces(value, &names) {
            if ui.available_width() < ROOM_MIN {
                break;
            }
            match piece {
                Piece::Name(at) => list::name(ui, all.focus, items[at], out),
                Piece::Text(text) => {
                    let label = Label::new(text).truncate();
                    ui.add(label.show_tooltip_when_elided(false));
                }
            }
        }
    });
}

/// The name to look for in a value; none of a sheet or a board, whose name can be a bare `/`
fn name_in_text(item: &Item) -> &str {
    match item.kind.as_str() {
        "sheet" | "board" => "",
        _ => &item.named.name,
    }
}

/// The items a finding is about that neither the message nor its values name; all of them when it has no value and
/// nothing else would tell it from the others
fn unnamed<'a>(finding: &'a Row, message: &str, values: &[String]) -> Vec<&'a Item> {
    let is_named = |item: &&Item| {
        let name = item.named.name.as_str();
        message.contains(name) || values.iter().any(|v| v.contains(name))
    };
    let left: Vec<&Item> = finding.subjects.iter().filter(|i| !is_named(i)).collect();
    match left.is_empty() && values.is_empty() {
        true => finding.subjects.iter().collect(),
        false => left,
    }
}

/// A part of a value
#[derive(Debug, PartialEq, Eq)]
enum Piece<'v> {
    Text(&'v str),
    /// A place among the names
    Name(usize),
}

/// Splits `value` at the `names` that stand in it as whole words, the longest where several do
fn pieces<'v>(value: &'v str, names: &[&str]) -> Vec<Piece<'v>> {
    let joins = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let mut pieces = Vec::new();
    let mut text = 0;
    let mut at = 0;
    while let Some(next) = value[at..].chars().next() {
        let is_here = |name: &str| {
            !name.is_empty()
                && value[at..].starts_with(name)
                && !joins(value[..at].chars().next_back())
                && !joins(value[at + name.len()..].chars().next())
        };
        let here = names.iter().enumerate().filter(|(_, n)| is_here(n));
        let Some((place, name)) = here.max_by_key(|(_, n)| n.len()) else {
            at += next.len_utf8();
            continue;
        };
        if text < at {
            pieces.push(Piece::Text(&value[text..at]));
        }
        pieces.push(Piece::Name(place));
        at += name.len();
        text = at;
    }
    if text < value.len() {
        pieces.push(Piece::Text(&value[text..]));
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;
    use Piece::{Name, Text};

    #[test]
    fn a_value_splits_at_the_names_in_it() {
        let names = ["U1", "U1.3", "/SDA", ""];
        assert_eq!(pieces("U1.3 (EN)", &names), [Name(1), Text(" (EN)")]);
        assert_eq!(
            pieces("U1 and /SDA", &names),
            [Name(0), Text(" and "), Name(2)]
        );
        // Another part, another net
        assert_eq!(
            pieces("U12, /SDA_B, µU1", &names),
            [Text("U12, /SDA_B, µU1")]
        );
        assert_eq!(pieces("", &names), []);
    }
}
