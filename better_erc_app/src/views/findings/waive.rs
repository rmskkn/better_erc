//! Accepting the open finding in the project file, and taking that back (CFG-3). The form is part of the open finding,
//! so what is accepted stays in sight. What was typed is kept for each finding until the project file has the waiver:
//! a refused write loses nothing.

use super::query::{Row, WaiverState};
use crate::session::Request;
use better_erc::checks::project::today;
use better_erc::checks::project_file::edit::Edit;
use better_erc::checks::project_file::waiver::{Waiver, day};
use better_erc::model::Time;
use egui::{Id, KeyboardShortcut, TextEdit, Ui};
use ve_theme::props::{PropertyRow, SubPane, focus_edge, notice};
use ve_theme::{ActionButton, Tone, UiExt};

/// The names a screen reader and a test find the fields by
const REASON: &str = "Reason of the waiver";
const WHO: &str = "Who accepts the finding";
const LAST_DAY: &str = "Last day of the waiver";

const WRITING: &str = "The project file is being written: wait until the design is checked again";

const REASON_CHARS_MAX: usize = 1000;
const WHO_CHARS_MAX: usize = 100;
/// `2027-06-30`
const DAY_CHARS: usize = 10;

/// What was typed for one finding
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Form {
    reason: String,
    who: String,
    last_day: String,
}

/// Where the form of `row` is kept: there is one while it is open
pub(super) fn id(ui: &Ui, row: &Row) -> Id {
    ui.make_persistent_id(("waive", row.key()))
}

/// Where the generation of the project is kept that the last edit was asked for
fn sent(row: &Row) -> Id {
    Id::new(("waive_sent", &row.found.project))
}

/// Asks for `edits` of the project file, and has the buttons of every finding of the project off until it is read again
fn send(ui: &Ui, row: &Row, edits: Vec<Edit>, out: &mut Vec<Request>) {
    ui.data_mut(|d| d.insert_temp(sent(row), row.generation));
    out.push(Request::Edit(row.found.project.clone(), edits));
}

/// Why nothing more can be written for `row` now
fn why_writing(ui: &Ui, row: &Row) -> Option<&'static str> {
    let sent = ui.data(|d| d.get_temp::<u64>(sent(row)));
    (sent == Some(row.generation)).then_some(WRITING)
}

/// The buttons that open the form `id` and take the waiver of `row` back
pub(super) fn buttons(ui: &mut Ui, id: Id, row: &Row, out: &mut Vec<Request>) {
    let state = row.waiver.as_ref().map(|w| w.state);
    if state != Some(WaiverState::Applied) {
        let (name, help) = match state {
            None => ("Waive…", "Accepts the finding in the project file"),
            Some(_) => (
                "Waive again…",
                "Accepts the finding as it is now in the project file",
            ),
        };
        let is_open = ui.data(|d| d.get_temp::<Form>(id)).is_some();
        let why_not = is_open.then_some("Its form is open below");
        let waive = ActionButton::new(name, help).disabled_because(why_not);
        if ui.add(waive).clicked() {
            ui.data_mut(|d| d.insert_temp(id, Form::of(row)));
        }
    }
    if state.is_some() {
        let help = "Takes the waiver out of the project file, so the finding counts again";
        let why_not = row
            .take_back
            .is_none()
            .then_some("The project file does not have this waiver")
            .or_else(|| why_writing(ui, row));
        let remove = ActionButton::new("Remove waiver", help).disabled_because(why_not);
        if ui.add(remove).clicked()
            && let Some(edit) = &row.take_back
        {
            send(ui, row, vec![edit.clone()], out);
        }
    }
}

/// The form `id` of `row`, while it is open
pub(super) fn form(ui: &mut Ui, id: Id, row: &Row, out: &mut Vec<Request>) {
    let Some(mut form) = ui.data(|d| d.get_temp::<Form>(id)) else {
        return;
    };
    let is_waived = row
        .waiver
        .as_ref()
        .is_some_and(|w| w.state == WaiverState::Applied);
    if is_waived {
        // It is written: there is nothing left to type
        ui.data_mut(|d| d.remove::<Form>(id));
        return;
    }
    let today = today();
    let pane = SubPane::new("Waive this finding").fixed();
    let shown = pane.show(ui, |ui| {
        form.fields(ui, id, today);
        let accepted = form.accept(&row.to_accept, today);
        ui.horizontal(|ui| {
            let help = "Writes the waiver to the project file and checks the design again";
            let is_writing = why_writing(ui, row).map(str::to_owned);
            let why_not = is_writing.or_else(|| accepted.as_ref().err().cloned());
            let waive = ActionButton::new("Waive", help).primary();
            if ui.add(waive.disabled_because(why_not)).clicked()
                && let Ok(waiver) = accepted
            {
                let mut edits: Vec<Edit> = row.outdated.iter().cloned().collect();
                edits.push(Edit::AddWaiver(waiver));
                send(ui, row, edits, out);
            }
            let cancel = ActionButton::new("Cancel", "Closes the form and drops what was typed");
            ui.add(cancel).clicked()
        })
        .inner
    });
    let is_cancelled = shown.body == Some(true);
    ui.data_mut(|d| match is_cancelled {
        true => {
            d.remove::<Form>(id);
        }
        false => {
            d.insert_temp(id, form);
        }
    });
}

impl Form {
    /// The form as it opens: the user git names, and the reason of a waiver that no longer applies
    fn of(row: &Row) -> Form {
        let old = row.waiver.as_ref();
        Form {
            reason: old.map(|w| w.reason.clone()).unwrap_or_default(),
            who: row.to_accept.who.clone(),
            last_day: String::new(),
        }
    }

    fn fields(&mut self, ui: &mut Ui, id: Id, today: Time) {
        PropertyRow::new("Reason")
            .tooltip("Why the finding is right to accept on this design")
            .show(ui, |ui| {
                // Long texts wrap; the project file has the reason in one line, so Enter adds none
                let edit = TextEdit::multiline(&mut self.reason)
                    .id(id.with("reason"))
                    .desired_rows(2)
                    .return_key(None::<KeyboardShortcut>)
                    .char_limit(REASON_CHARS_MAX)
                    .hint_text("Why it holds on this design");
                field(ui, REASON, edit);
            });
        PropertyRow::new("Accepted by")
            .tooltip(
                "The project file names who accepted it. The form starts with `user.name` of git",
            )
            .show(ui, |ui| {
                let edit = TextEdit::singleline(&mut self.who)
                    .id(id.with("who"))
                    .char_limit(WHO_CHARS_MAX)
                    .hint_text("Your name");
                field(ui, WHO, edit);
            });
        let is_typing = PropertyRow::new("Last day (optional)")
            .tooltip(
                "The waiver applies up to the end of this day (UTC). Empty: it does not expire",
            )
            .show(ui, |ui| {
                let edit = TextEdit::singleline(&mut self.last_day)
                    .id(id.with("last day"))
                    .hint_text("YYYY-MM-DD");
                field(ui, LAST_DAY, edit)
            })
            .inner;
        // Half a day is no mistake yet
        if !is_typing && let Err(why) = last_day(&self.last_day, today) {
            notice(ui, Tone::Crit, why);
        }
    }

    /// The waiver to write, made of `finding`'s, or what the form still lacks
    fn accept(&self, finding: &Waiver, today: Time) -> Result<Waiver, String> {
        let (reason, who) = (one_line(&self.reason), one_line(&self.who));
        if reason.is_empty() {
            return Err("Say first why the finding is accepted".to_owned());
        }
        if who.is_empty() {
            return Err("Say first who accepts the finding".to_owned());
        }
        Ok(Waiver {
            reason,
            who,
            date: today,
            expires: last_day(&self.last_day, today)?,
            ..finding.clone()
        })
    }
}

/// A text field over the whole width, called `name`; whether it has the keyboard
fn field(ui: &mut Ui, name: &str, edit: TextEdit<'_>) -> bool {
    let t = ui.tokens();
    let field = ui.add(edit.desired_width(f32::INFINITY));
    focus_edge(ui, &field, t.colors.focus);
    ui.ctx()
        .accesskit_node_builder(field.id, |node| node.set_label(name));
    field.has_focus()
}

/// `text` with one blank for each run of blanks and line ends, none at its ends
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The day typed, `None` for an empty text
fn last_day(typed: &str, today: Time) -> Result<Option<Time>, String> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Ok(None);
    }
    // `Time::parse` takes 31 February for a day in March
    let read = Time::parse(typed).filter(|t| typed.len() == DAY_CHARS && day(*t) == typed);
    match read {
        None => Err(format!(
            "\"{typed}\" is not a day: write it as in 2027-06-30"
        )),
        Some(t) if t < today => Err(format!("{typed} is over: write today or a later day")),
        Some(t) => Ok(Some(t)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(day: &str) -> Time {
        Time::parse(day).unwrap()
    }

    #[test]
    fn a_last_day_is_a_day_not_yet_over() {
        let today = time("2026-12-23");
        assert_eq!(last_day("  ", today), Ok(None));
        assert_eq!(last_day("2026-12-23", today), Ok(Some(today)));
        assert_eq!(
            last_day(" 2027-06-30 ", today),
            Ok(Some(time("2027-06-30")))
        );
        for wrong in ["soon", "2027-02-31", "27-06-30", "2027-6-30", "2026-12-22"] {
            assert!(last_day(wrong, today).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_waiver_needs_a_reason_and_a_name() {
        let today = time("2026-12-23");
        let finding = Waiver {
            fingerprint: "I2C-1:net /SDA".to_owned(),
            board: Some("main".to_owned()),
            input_hash: Some("in1:0".to_owned()),
            who: String::new(),
            date: time("2026-12-01"),
            reason: String::new(),
            expires: None,
        };
        let mut form = Form::default();
        assert!(form.accept(&finding, today).unwrap_err().contains("why"));
        form.reason = " Pulled up\non the host ".to_owned();
        assert!(form.accept(&finding, today).unwrap_err().contains("who"));
        form.who = "Jane Doe".to_owned();
        let expected = Waiver {
            who: "Jane Doe".to_owned(),
            date: today,
            reason: "Pulled up on the host".to_owned(),
            ..finding.clone()
        };
        assert_eq!(form.accept(&finding, today), Ok(expected));
    }
}
