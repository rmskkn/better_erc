//! The filters and the grouping, over the list.

use super::order::{Choice, Order, SEVERITIES};
use super::query::Findings;
use super::sign;
use crate::draw;
use better_erc::workspace::query::{GroupBy, Waived};
use better_erc::{Confidence, Severity};
use egui::Ui;
use ve_basics::Checklist;
use ve_theme::props::{Segmented, ToggleChip, filter_field};
use ve_theme::{ActionButton, UiExt};

const FILTER_WIDTH: f32 = 200.0;

const CONFIDENCES: [(Confidence, &str, &str); 3] = [
    (
        Confidence::Certain,
        "Certain",
        "Every figure comes from the design or a stated source",
    ),
    (
        Confidence::Estimate,
        "Estimates",
        "They rest on an assumed figure, or one read from how a drawing looks",
    ),
    (
        Confidence::Candidate,
        "To judge",
        "No rule decides: the check lists what a person should look at",
    ),
];

/// Two rows: what to look for, then how it is laid out. `findings` is `None` before the first answer; `scope` draws
/// the scope picker
pub(super) fn show(
    ui: &mut Ui,
    choice: &mut Choice,
    order: &mut Order,
    findings: Option<&Findings>,
    scope: impl FnOnce(&mut Ui),
) {
    let unknown = findings.map_or(Some("The checks did not end yet".to_owned()), not_known);
    // A dash for a count that is not known: 0 would say that all is well
    let shown = |count: usize| match unknown {
        Some(_) => "—".to_owned(),
        None => count.to_string(),
    };
    // What a count leaves out, for the hover text
    let missing = findings.map(not_checked_in_words).unwrap_or_default();
    let but = unknown.as_ref().unwrap_or(&missing);
    let but = match but.is_empty() {
        true => String::new(),
        false => format!("\n{but}"),
    };
    ui.horizontal_wrapped(|ui| {
        let room = egui::vec2(FILTER_WIDTH, ui.spacing().interact_size.y);
        ui.allocate_ui(room, |ui| {
            filter_field(ui, &mut choice.text, "Filter by text, check or item");
        });
        for (severity, count) in SEVERITIES.into_iter().zip(order.counts) {
            let mut is_on = !choice.hidden_severities.contains(&severity);
            let chip =
                ToggleChip::new(&mut is_on, format!("{} {}", plural(severity), shown(count)));
            let help = format!("{}{but}\nClick: show or hide them", sign::help(severity));
            if ui.add(chip.tooltip(help)).changed() {
                if is_on {
                    choice.hidden_severities.remove(&severity);
                } else {
                    choice.hidden_severities.insert(severity);
                }
            }
        }
        confidence(ui, choice);
        let waived = findings.map_or(0, |f| f.rows.iter().filter(|r| r.found.waived).count());
        Segmented::new(&mut choice.waived)
            .item(
                Waived::Hide,
                "Not waived",
                "Leaves out what the project file accepts",
            )
            .item(Waived::Show, "All", "Waived findings among the others")
            .item(
                Waived::Only,
                format!("Waived {}", shown(waived)),
                format!("Only what the project file accepts{but}"),
            )
            .id_salt("waived")
            .show(ui);
    });
    ui.horizontal_wrapped(|ui| {
        // The label comes first and is lower than what follows it
        ui.set_row_height(ui.spacing().interact_size.y);
        ui.muted_label("Group by");
        Segmented::new(&mut choice.by)
            .item(GroupBy::Check, "Check", "One group for each check")
            .item(
                GroupBy::Severity,
                "Severity",
                "Errors, warnings, suggestions, infos",
            )
            .item(
                GroupBy::Item,
                "Item",
                "By the first item a finding is about",
            )
            .item(GroupBy::Board, "Board", "One group for each board")
            .id_salt("group by")
            .show(ui);
        let (label, help) = match order.all_folded() {
            true => ("Unfold all", "Shows the findings of every group"),
            false => ("Fold all", "Leaves one line for each group"),
        };
        let why_not = order.groups.is_empty().then_some("No finding shows");
        let fold = ActionButton::new(label, help).disabled_because(why_not);
        if ui.add(fold).clicked() {
            order.fold_all();
        }
        scope(ui);
        if let Some(findings) = findings {
            let total = findings.count();
            if let Some(why) = &unknown {
                draw::text_or_dash(ui, None, why);
                return;
            }
            let ran: Vec<String> = findings.checked.iter().map(super::ran).collect();
            ui.muted_label(format!("{} of {total}", order.len()))
                .on_hover_text(format!(
                    "The findings that show, of those on the boards in scope. What a finding leads to is listed \
                     under it and not counted\n{}{but}",
                    ran.join("\n")
                ));
        }
    });
}

/// Why no count is known: no project in scope could be checked
fn not_known(findings: &Findings) -> Option<String> {
    let is_known = !findings.checked.is_empty() || findings.not_checked.is_empty();
    (!is_known).then(|| not_checked_in_words(findings))
}

/// Which projects the counts leave out, with the reason of each
fn not_checked_in_words(findings: &Findings) -> String {
    let words: Vec<String> = findings
        .not_checked
        .iter()
        .map(super::not_checked)
        .collect();
    words.join("\n")
}

pub(super) fn plural(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "Errors",
        Severity::Warning => "Warnings",
        Severity::Suggestion => "Suggestions",
        Severity::Info => "Infos",
    }
}

fn confidence(ui: &mut Ui, choice: &mut Choice) {
    let shown = CONFIDENCES
        .iter()
        .filter(|(c, ..)| !choice.hidden_confidences.contains(c));
    let names: Vec<&str> = shown.map(|(_, name, _)| *name).collect();
    let text = match names.len() {
        0 => "Confidence: none".to_owned(),
        3 => "Any confidence".to_owned(),
        _ => names.join(", "),
    };
    let list = Checklist::new(text).ui(ui, |ui| {
        for (confidence, name, help) in CONFIDENCES {
            let mut is_on = !choice.hidden_confidences.contains(&confidence);
            if ui.check(&mut is_on, name).on_hover_text(help).changed() {
                if is_on {
                    choice.hidden_confidences.remove(&confidence);
                } else {
                    choice.hidden_confidences.insert(confidence);
                }
            }
        }
    });
    list.response
        .on_hover_text("How sure the findings are that show");
}
