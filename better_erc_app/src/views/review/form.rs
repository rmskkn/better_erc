//! The verdict on the open item: the one it has, the text, and the buttons that give another.

use super::query::{ReviewRow, Reviewed};
use super::{Act, list};
use better_erc::checks::project_file::waiver::day;
use better_erc::review::{Review, Standing, Verdict};
use egui::{Id, TextEdit, Ui};
use ve_theme::icons::ph;
use ve_theme::props::notice;
use ve_theme::{ActionButton, Tone, UiExt};

const COMMENT_LINES: usize = 3;
/// Longest comment, in characters
const COMMENT_LENGTH_MAX: usize = 4000;
/// Longest name of whom a comment is for, in characters
const AUDIENCE_LENGTH_MAX: usize = 80;
const AUDIENCE_WIDTH: f32 = 220.0;

/// The text of a verdict as it is typed
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Draft {
    pub(super) comment: String,
    pub(super) audience: String,
}

/// The open item and its place in the list
#[derive(Clone, Copy)]
pub(super) struct Form<'a> {
    pub(super) row: &'a ReviewRow,
    pub(super) what: Reviewed,
    /// `None` when the filter does not show it
    pub(super) place: Option<usize>,
    /// How many rows the list has
    pub(super) shown: usize,
    /// A verdict on the project is being written
    pub(super) is_writing: bool,
}

impl Draft {
    /// The text of the verdict an item has, also of one that it lost
    pub(super) fn of(standing: &Standing) -> Draft {
        review(standing).map_or_else(Draft::default, |review| Draft {
            comment: review.comment.clone().unwrap_or_default(),
            audience: review.audience.clone().unwrap_or_default(),
        })
    }

    pub(super) fn trimmed(&self) -> Draft {
        Draft {
            comment: self.comment.trim().to_owned(),
            audience: self.audience.trim().to_owned(),
        }
    }

    pub(super) fn comment(&self) -> Option<String> {
        some_text(&self.comment)
    }

    pub(super) fn audience(&self) -> Option<String> {
        some_text(&self.audience)
    }

    /// Whether the item has this very verdict, with this text
    pub(super) fn is_given(&self, standing: &Standing, verdict: Verdict) -> bool {
        matches!(standing, Standing::Given(r) if r.verdict == verdict)
            && Draft::of(standing).trimmed() == self.trimmed()
    }
}

fn some_text(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// The verdict of an item, also one that no longer holds
pub(super) fn review(standing: &Standing) -> Option<&Review> {
    match standing {
        Standing::Unknown(_) | Standing::Open => None,
        Standing::Changed(review) | Standing::Given(review) => Some(review),
    }
}

impl Form<'_> {
    /// The buttons to the items before and after it
    pub(super) fn steps(&self, ui: &mut Ui) -> Option<Act> {
        let (one, last) = (self.what.one(), self.shown.saturating_sub(1));
        let hidden = "The filter does not show this one: pick another in the list";
        let (back, on) = match self.place {
            Some(at) => (
                (at == 0).then(|| format!("This is the first {one} in the list")),
                (at >= last).then(|| format!("This is the last {one} in the list")),
            ),
            None => (Some(hidden.to_owned()), Some(hidden.to_owned())),
        };
        let help = format!("Open the {one} before this one in the list");
        let previous = ActionButton::icon(ph::CARET_LEFT, "Previous", help);
        let is_back = ui.add(previous.disabled_because(back)).clicked();
        let help = format!("Open the {one} after this one in the list");
        let next = ActionButton::icon(ph::CARET_RIGHT, "Next", help);
        let is_on = ui.add(next.disabled_because(on)).clicked();
        match (self.place, is_back, is_on) {
            (Some(at), true, _) => at.checked_sub(1).map(Act::Open),
            (Some(at), _, true) => Some(Act::Open(at + 1)),
            _ => None,
        }
    }

    /// The verdict it has, the text and the buttons
    pub(super) fn show(&self, ui: &mut Ui, draft: &mut Draft) -> Option<Act> {
        self.standing(ui);
        self.text(ui, draft);
        self.buttons(ui, draft)
    }

    fn standing(&self, ui: &mut Ui) {
        let one = self.what.one();
        match &self.row.standing {
            Standing::Unknown(why) => {
                let text = format!("Whether this {one} has a verdict is not known: {why}");
                notice(ui, Tone::Crit, text);
            }
            Standing::Open => {
                ui.muted_label("No verdict yet");
            }
            Standing::Changed(review) => {
                let was = match review.verdict {
                    Verdict::Approved => "It was approved",
                    Verdict::Rejected => "It was rejected",
                    Verdict::Comment => "It got a comment",
                };
                let day = day(review.date);
                let text =
                    format!("{was} on {day}. Its connections changed since: review it again.");
                notice(ui, Tone::Warn, text);
            }
            Standing::Given(review) => {
                ui.horizontal(|ui| {
                    list::standing(ui, &self.row.standing);
                    ui.muted_label(format!("on {}", day(review.date)))
                        .on_hover_text("The day the verdict was given");
                });
            }
        }
    }

    fn text(&self, ui: &mut Ui, draft: &mut Draft) {
        let item = &self.row.item.item;
        let is_known = !matches!(self.row.standing, Standing::Unknown(_));
        ui.add_enabled_ui(is_known, |ui| {
            let id = ui.make_persistent_id(("comment", item));
            let edit = TextEdit::multiline(&mut draft.comment)
                .hint_text("Comment: what is wrong, or what to look at")
                .desired_rows(COMMENT_LINES)
                .desired_width(f32::INFINITY)
                .char_limit(COMMENT_LENGTH_MAX);
            let help = "Kept with the verdict. Approve and reject work without one.";
            field(ui, edit.id(id), (id, "Comment"), help);

            let id = ui.make_persistent_id(("audience", item));
            let edit = TextEdit::singleline(&mut draft.audience)
                .hint_text("For whom: layout, firmware")
                .desired_width(AUDIENCE_WIDTH)
                .char_limit(AUDIENCE_LENGTH_MAX);
            let help = "Whom the comment is for: layout, firmware, the reviewer. May stay empty.";
            field(ui, edit.id(id), (id, "For whom"), help);
        });
    }

    fn buttons(&self, ui: &mut Ui, draft: &Draft) -> Option<Act> {
        let one = self.what.one();
        let standing = &self.row.standing;
        let is_unknown = matches!(standing, Standing::Unknown(_));
        let unusable = "The review file cannot be used: the reason is above. Mend the file and reload the project";
        let writing = "The review file is being written: wait until the project is read again";
        // What keeps every button off, whatever it does
        let why_none = match (is_unknown, self.is_writing) {
            (true, _) => Some(unusable),
            (_, true) => Some(writing),
            _ => None,
        };
        let why_off = |verdict: Verdict| {
            if let Some(why) = why_none {
                return Some(why.to_owned());
            }
            if verdict == Verdict::Comment && draft.comment().is_none() {
                return Some("Write a comment first".to_owned());
            }
            let said = match verdict {
                Verdict::Approved => "approved",
                Verdict::Rejected => "rejected",
                Verdict::Comment => "commented",
            };
            let is_same = draft.is_given(standing, verdict);
            is_same.then(|| {
                format!(
                    "This {one} is {said} with this text already: change the text to give it again"
                )
            })
        };
        let approve = format!(
            "Approves the {one} as it is now, with the text above, and opens the next one to review"
        );
        let reject = format!(
            "Rejects the {one} as it is now, with the text above, and opens the next one to review"
        );
        let comment = format!(
            "Keeps the text without a verdict, in place of the one it has: the {one} stays to review"
        );
        let mut act = None;
        ui.horizontal_wrapped(|ui| {
            let gives = [
                ("Approve", approve, Tone::Good, Verdict::Approved),
                ("Reject", reject, Tone::Crit, Verdict::Rejected),
                ("Comment only", comment, Tone::Neutral, Verdict::Comment),
            ];
            for (name, help, tone, verdict) in gives {
                let button = ActionButton::new(name, help).tone(tone);
                let button = button.disabled_because(why_off(verdict));
                let button = ui.add(button);
                // The next item may be open by the second click of a double click: nobody has looked at it
                let is_repeat = button.double_clicked() || button.triple_clicked();
                if button.clicked() && !is_repeat {
                    act = Some(Act::Give(verdict));
                }
            }
            let why = match (why_none, review(standing)) {
                (Some(why), _) => Some(why.to_owned()),
                (None, None) => Some(format!("This {one} has no verdict to take back")),
                (None, Some(_)) => None,
            };
            let help = format!("Takes the verdict and its text out of the review file: the {one} is to review again");
            let back = ActionButton::new("Take back", help).disabled_because(why);
            if ui.add(back).clicked() {
                act = Some(Act::TakeBack);
            }
        });
        act
    }
}

/// A text field with its name for screen readers and tests
fn field(ui: &mut Ui, edit: TextEdit<'_>, (id, name): (Id, &str), help: &str) {
    let response = ui.add(edit);
    ui.ctx()
        .accesskit_node_builder(id, |node| node.set_label(name));
    response
        .on_hover_text(help)
        .on_disabled_hover_text("The review file cannot be used: the reason is above");
}
