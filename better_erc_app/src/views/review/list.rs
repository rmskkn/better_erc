//! The list of the items to review, each with its verdict.

use super::form::review;
use super::interface::OnInterface;
use super::query::{ReviewRow, Reviewed};
use crate::draw::{self, Side};
use crate::session::{Focus, Request};
use crate::summary::counts_in_words;
use better_erc::checks::project_file::waiver::day;
use better_erc::review::{Standing, Verdict};
use better_erc::workspace::query::FindingCounts;
use egui::{Align, Label, Layout, Sense, Ui, WidgetInfo, WidgetType};
use egui_extras::{Column, TableBuilder, TableRow};
use ve_theme::UiExt;
use ve_theme::icons::ph;

const ROW_HEIGHT: f32 = 22.0;

/// The columns after the name, with their help and first width
const COLUMNS: [(&str, &str, f32); 4] = [
    (
        "Verdict",
        "What the review says of it now; it is to review again after its connections change",
        110.0,
    ),
    (
        "Interface",
        "The buses it is on, and what it is there",
        150.0,
    ),
    (
        "Findings",
        "What the checks found about it, by severity, without waived findings",
        90.0,
    ),
    (
        "Comment",
        "The text of the verdict, with whom it is for before it",
        220.0,
    ),
];
const NAME_WIDTH: f32 = 130.0;

/// The rows of the list
#[derive(Clone, Copy)]
pub(super) struct List<'a> {
    pub(super) what: Reviewed,
    pub(super) rows: &'a [ReviewRow],
    /// Which of `rows` show
    pub(super) shown: &'a [usize],
    /// The place of the open item in `shown`
    pub(super) open: Option<usize>,
    pub(super) scroll_to: Option<usize>,
}

impl List<'_> {
    /// Draws the rows and gives back the place of the one that was clicked
    pub(super) fn show(&self, ui: &mut Ui, focus: &Focus, out: &mut Vec<Request>) -> Option<usize> {
        let mut clicked = None;
        // A click on a text opens its row
        ui.style_mut().interaction.selectable_labels = false;
        egui::ScrollArea::horizontal().show(ui, |ui| {
            let mut table = TableBuilder::new(ui)
                .striped(true)
                .auto_shrink(false)
                .sense(Sense::click())
                .cell_layout(Layout::left_to_right(Align::Center));
            let widths = COLUMNS.iter().map(|(_, _, width)| *width);
            for width in std::iter::once(NAME_WIDTH).chain(widths) {
                let column = Column::initial(width).at_least(50.0).clip(true);
                table = table.column(column.resizable(true));
            }
            if let Some(row) = self.scroll_to {
                table = table.scroll_to_row(row, None);
            }
            let name = match self.what {
                Reviewed::Nets => ("Net", "The net's name, over every board it runs on"),
                Reviewed::Parts => ("Part", "The designator"),
            };
            table
                .header(ROW_HEIGHT, |mut header| {
                    let columns = COLUMNS.iter().map(|(title, help, _)| (*title, *help));
                    for (title, help) in std::iter::once(name).chain(columns) {
                        header.col(|ui| {
                            ui.muted_label(title).on_hover_text(help);
                        });
                    }
                })
                .body(|body| {
                    body.rows(ROW_HEIGHT, self.shown.len(), |mut row| {
                        let at = row.index();
                        row.set_selected(self.open == Some(at));
                        if draw_row(&mut row, focus, &self.rows[self.shown[at]], out) {
                            clicked = Some(at);
                        }
                    });
                });
        });
        clicked
    }
}

/// Draws a row and gives back whether it is to open
fn draw_row(
    row: &mut TableRow<'_, '_>,
    focus: &Focus,
    item: &ReviewRow,
    out: &mut Vec<Request>,
) -> bool {
    row.set_hovered(focus.hovers(&item.members));
    // With Ctrl the name adds to the selection and opens nothing
    let mut is_name_clicked = false;
    row.col(|ui| {
        let name = draw::name(ui, focus, &item.item, &item.members, out);
        is_name_clicked = name.clicked() && !ui.input(|i| i.modifiers.command);
    });
    row.col(|ui| standing(ui, &item.standing));
    row.col(|ui| interfaces(ui, &item.interfaces));
    row.col(|ui| findings(ui, item.findings.as_ref()));
    row.col(|ui| comment(ui, &item.standing));
    is_name_clicked || row.response().clicked()
}

/// The verdict in a word with its sign
pub(super) fn standing(ui: &mut Ui, standing: &Standing) {
    let t = ui.tokens();
    let c = &t.colors;
    let (sign, word, ink) = match standing {
        Standing::Unknown(why) => {
            draw::text_or_dash(ui, None, &format!("Not known: {why}"));
            return;
        }
        Standing::Open => (ph::CIRCLE_DASHED, "to review", c.text_muted),
        Standing::Changed(_) => (ph::CLOCK_COUNTER_CLOCKWISE, "changed", c.warn),
        Standing::Given(review) => match review.verdict {
            Verdict::Approved => (ph::SEAL_CHECK, "approved", c.good),
            Verdict::Rejected => (ph::X_CIRCLE, "rejected", c.crit),
            Verdict::Comment => (ph::CHAT_TEXT, "comment", c.text),
        },
    };
    let text = draw::with_icon(ui, (Side::Before, sign), word, ink);
    let response = ui.add(Label::new(text));
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, word));
    response.on_hover_text(about(standing));
}

/// The verdict in a sentence, for the hover text
fn about(standing: &Standing) -> String {
    match standing {
        Standing::Unknown(why) => format!("Not known: {why}"),
        Standing::Open => "Nobody gave a verdict yet".to_owned(),
        Standing::Changed(review) => format!(
            "Its connections changed after the verdict of {}: it is to review again",
            day(review.date)
        ),
        Standing::Given(review) => {
            let day = day(review.date);
            match review.verdict {
                Verdict::Approved => format!("Approved on {day}, and not changed since"),
                Verdict::Rejected => format!("Rejected on {day}, and not changed since"),
                Verdict::Comment => format!("Commented on {day}; it is still to review"),
            }
        }
    }
}

fn interfaces(ui: &mut Ui, all: &[OnInterface]) {
    let words: Vec<String> = all.iter().map(OnInterface::words).collect();
    let text = (!words.is_empty()).then(|| words.join(", "));
    let response = draw::text_or_dash(ui, text.as_deref(), "No interface was recognised on it");
    if text.is_some() {
        response.on_hover_ui(|ui| {
            for (one, words) in all.iter().zip(&words) {
                match &one.name {
                    Some(name) => ui.label(format!("{words} of {name}")),
                    None => ui.label(words),
                };
            }
        });
    }
}

/// A sign and a count for each severity that has findings
fn findings(ui: &mut Ui, counts: Option<&FindingCounts>) {
    let Some(counts) = counts else {
        draw::text_or_dash(ui, None, "The checks could not run on this design");
        return;
    };
    let t = ui.tokens();
    let c = &t.colors;
    let kinds = [
        (counts.errors, ph::X_CIRCLE, c.crit),
        (counts.warnings, ph::WARNING, c.warn),
        (counts.suggestions, ph::LIGHTBULB, c.text_muted),
        (counts.infos, ph::INFO, c.text_muted),
    ];
    if kinds.iter().all(|(n, ..)| *n == 0) {
        ui.muted_label("none")
            .on_hover_text("The checks that ran found nothing about it");
        return;
    }
    let said = counts_in_words(counts);
    ui.spacing_mut().item_spacing.x = t.space.s;
    for (n, sign, ink) in kinds.into_iter().filter(|(n, ..)| *n > 0) {
        let response = ui.label(draw::with_icon(
            ui,
            (Side::Before, sign),
            &n.to_string(),
            ink,
        ));
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &said));
        response.on_hover_text(&said);
    }
}

fn comment(ui: &mut Ui, standing: &Standing) {
    let review = review(standing);
    let text = review.and_then(|r| {
        let comment = r.comment.as_deref()?;
        Some(match &r.audience {
            Some(audience) => format!("{audience}: {comment}"),
            None => comment.to_owned(),
        })
    });
    // One line in the list; the whole text shows on hover and in the open item
    let line = text.as_deref().map(|t| t.replace('\n', " "));
    let response = draw::text_or_dash(ui, line.as_deref(), "No comment");
    if let Some(text) = text {
        response.on_hover_text(text);
    }
}
