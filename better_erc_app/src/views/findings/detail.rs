//! The open finding: the whole message, the fix, the items, where each figure comes from, and the check's page.

use super::list::items_wrapped;
use super::page::{self, Pages};
use super::query::{Row, WaiverState};
use super::sign::{self, sign};
use super::{copy, query};
use crate::session::{Focus, Request};
use egui::{Label, RichText, ScrollArea, Ui};
use ve_theme::props::{Facts, SubPane, notice};
use ve_theme::{ActionButton, Tone, UiExt};

const WAIVE_OFF: &str = "The app does not change the project file yet: that comes with editing. Until then \
                         `berc waive` writes a waiver.";

/// Draws the finding in a pane of its own
pub(super) fn show(
    ui: &mut Ui,
    focus: &Focus,
    row: &Row,
    pages: &mut Pages,
    out: &mut Vec<Request>,
) {
    // Another finding starts at its top
    let area = ScrollArea::vertical().id_salt(row.key()).auto_shrink(false);
    area.show(ui, |ui| {
        let t = ui.tokens();
        ui.spacing_mut().item_spacing.y = t.space.s;
        egui::Frame::new().inner_margin(t.space.m).show(ui, |ui| {
            head(ui, row);
            ve_basics::copyable(ui, |ui| {
                let message = RichText::new(&row.found.message)
                    .size(t.type_scale.title.size)
                    .color(t.colors.text);
                ui.add(Label::new(message).wrap());
            });
            actions(ui, row, focus, out);
            waiver(ui, row);
            if let Some(fix) = &row.found.fix {
                ui.section_header("Fix", "What the check proposes");
                ve_basics::copyable(ui, |ui| {
                    let fix = page::inline(ui, fix, None);
                    ui.add(Label::new(fix).wrap())
                });
            }
            if !row.subjects.is_empty() {
                ui.section_header(
                    "About",
                    "The items the finding is about. Click one to select it",
                );
                items_wrapped(ui, focus, &row.subjects, out);
            }
            if !row.related.is_empty() {
                ui.section_header(
                    "Related",
                    "What else plays a part in it. Click one to select it",
                );
                items_wrapped(ui, focus, &row.related, out);
            }
            figures(ui, row);
            place(ui, row);
            check_page(ui, row, pages);
        });
    });
}

fn head(ui: &mut Ui, row: &Row) {
    let found = &row.found;
    ui.horizontal_wrapped(|ui| {
        let t = ui.tokens();
        ui.spacing_mut().item_spacing.x = t.space.s;
        sign(ui, found.severity);
        let ink = t.legible(sign::tone(found.severity).ink(&t), ui.visuals().panel_fill);
        ui.colored_label(ink, found.severity.name())
            .on_hover_text(sign::help(found.severity));
        ui.label(RichText::new(&found.check).monospace())
            .on_hover_text("The check that found it: its page is below");
        let title = page::inline(ui, &found.title, Some(t.colors.text_muted));
        ui.add(Label::new(title));
        for (word, help) in row.marks() {
            ui.badge(word, Tone::Neutral, help);
        }
    });
}

fn actions(ui: &mut Ui, row: &Row, focus: &Focus, out: &mut Vec<Request>) {
    ui.horizontal(|ui| {
        let is_selected = row.members.iter().all(|m| focus.selection.contains(m));
        let why_not = match (row.members.is_empty(), is_selected) {
            (true, _) => Some("It is about no single item"),
            (_, true) => Some("Its items are selected"),
            _ => None,
        };
        let select = ActionButton::new("Select its items", "Selects them in every view");
        if ui.add(select.disabled_because(why_not)).clicked() {
            out.push(Request::Select(row.members.clone()));
        }
        let help = "Copies the finding with its fix, items and figures, for a message or an issue";
        if ui.add(ActionButton::new("Copy as text", help)).clicked() {
            ui.ctx().copy_text(copy::text(row));
        }
        let waive = ActionButton::new("Waive…", "Accepts the finding in the project file");
        ui.add(waive.disabled_because(Some(WAIVE_OFF)));
    });
}

fn waiver(ui: &mut Ui, row: &Row) {
    let Some(waiver) = &row.waiver else {
        return;
    };
    let query::Waiver {
        who, date, reason, ..
    } = waiver;
    let (tone, state) = match waiver.state {
        WaiverState::Applied => (Tone::Neutral, "Waived".to_owned()),
        WaiverState::Stale => (
            Tone::Warn,
            "The waiver no longer applies, what the check judged has changed. Waived".to_owned(),
        ),
        WaiverState::Expired => (Tone::Warn, "The waiver has expired. Waived".to_owned()),
    };
    let until = match &waiver.expires {
        Some(day) => format!(", until {day}"),
        None => String::new(),
    };
    notice(
        ui,
        tone,
        format!("{state} by {who} on {date}{until}: {reason}"),
    );
}

fn figures(ui: &mut Ui, row: &Row) {
    if row.facts.is_empty() {
        return;
    }
    ui.section_header(
        "Figures",
        "What the verdict rests on, each with where it comes from",
    );
    ve_basics::copyable(ui, |ui| {
        for fact in &row.facts {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add(Label::new(format!("{} = {}", fact.name, fact.value)).wrap());
                let t = ui.tokens();
                let ink = match fact.is_estimate {
                    true => t.legible(t.colors.warn, ui.visuals().panel_fill),
                    false => t.colors.text_muted,
                };
                let source = page::inline(ui, &fact.source, Some(ink));
                ui.add(Label::new(source).wrap());
            });
        }
    });
}

fn place(ui: &mut Ui, row: &Row) {
    let found = &row.found;
    ui.section_header("Where", "The board and the state it was found in");
    Facts::new("where").show(ui, |facts| {
        facts.fact("Project", found.project.to_string(), "");
        facts.fact("Board", &found.board, "");
        if let Some(state) = &found.power_state {
            facts.fact("Power state", state, "It shows only in this state");
        }
        if let Some(variant) = &row.variant {
            facts.fact("Variant", variant, "");
        }
        if !row.also.is_empty() {
            let help = "Checks that found the same, folded into this one";
            facts.fact("Also found by", row.also.join(", "), help);
        }
        facts.fact_mono(
            "Fingerprint",
            &found.fingerprint,
            "What waivers and baselines know it by",
        );
    });
    if !row.places.is_empty() {
        let places = SubPane::new("Drawn at")
            .tooltip("The lines of the design files that draw its items")
            .summary(row.places[0].as_str())
            .default_open(false);
        places.show(ui, |ui| {
            ve_basics::copyable(ui, |ui| {
                for place in &row.places {
                    ui.add(Label::new(RichText::new(place).monospace()).wrap());
                }
            });
        });
    }
}

fn check_page(ui: &mut Ui, row: &Row, pages: &mut Pages) {
    let page = pages.of(&row.found.check);
    let pane = SubPane::new(format!("About {}", row.found.check))
        .id_salt("check page")
        .tooltip("The page of the check, as `berc explain` prints it")
        .summary(row.found.title.as_str());
    pane.show(ui, |ui| {
        if page.is_empty() {
            ui.muted_label("The catalogue has no page for this check.");
        }
        ve_basics::copyable(ui, |ui| page.show(ui));
    });
}
