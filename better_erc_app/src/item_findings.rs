//! The findings of one item in full, for the inspector and the open item of a review: those about it, and apart from
//! them those that only name it. What a finding leads to stands under it and is not counted.

use crate::draw;
use crate::session::{Focus, Request};
use crate::summary::{count, counts_in_words};
use better_erc::checks::{Confidence, Severity};
use better_erc::workspace::query::{FindingRow, arrange};
use better_erc::workspace::{FindingFilter, GroupBy, Item, ItemRef, Selection};
use egui::{Label, Ui};
use ve_theme::props::{SubPane, notice};
use ve_theme::{Tone, UiExt};

/// The findings that name an item, without what is waived, each list with the worst first
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ItemFindings {
    /// About the item: what lists of items count
    pub about: Vec<Entry>,
    /// About something else
    pub named_in: Vec<Entry>,
}

/// A finding with what it leads to
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    pub row: FindingRow,
    pub leads_to: Vec<FindingRow>,
}

impl ItemFindings {
    /// Those of `item`, a net with its `members` on every board; else why the checks could not run
    pub(crate) fn of(
        on: &Selection,
        item: &ItemRef,
        members: &[ItemRef],
    ) -> Result<ItemFindings, String> {
        let not_checked = on.not_checked();
        if let Some((_, error)) = not_checked.iter().find(|(p, _)| *p == item.project) {
            return Err(error.to_string());
        }
        let naming = FindingFilter {
            item: Some(item.clone()),
            ..FindingFilter::default()
        };
        let groups = on.findings(&naming, GroupBy::Severity);
        let rows: Vec<FindingRow> = groups.into_iter().flat_map(|g| g.findings).collect();
        let is_about = |row: &FindingRow| {
            let mut subjects = row.subjects.iter();
            subjects.any(|s| is_of(&s.item, item) || members.contains(&s.item))
        };
        Ok(ItemFindings::split(&rows, is_about))
    }

    fn split(rows: &[FindingRow], is_about: impl Fn(&FindingRow) -> bool) -> ItemFindings {
        let all: Vec<&FindingRow> = rows.iter().collect();
        let mut found = ItemFindings::default();
        for member in arrange(&all).into_iter().flat_map(|b| b.members) {
            let row = rows[member.row].clone();
            let leads_to = member.consequences.iter().map(|at| rows[*at].clone());
            if is_about(&row) {
                let leads_to = leads_to.collect();
                found.about.push(Entry { row, leads_to });
                continue;
            }
            // Its cause is about something else, and this is about the item: it is not to be missed in the other list
            let (about, leads_to): (Vec<_>, Vec<_>) = leads_to.partition(&is_about);
            found.about.extend(about.into_iter().map(|row| Entry {
                row,
                leads_to: Vec::new(),
            }));
            found.named_in.push(Entry { row, leads_to });
        }
        found.about.sort_by_key(|e| e.row.severity);
        found
    }
}

/// Whether `subject` is `item` or on it: a part has its pins, a board everything on it
fn is_of(subject: &ItemRef, item: &ItemRef) -> bool {
    let is_there = subject.project == item.project && subject.board == item.board;
    let is_on = match &item.item {
        Item::Board => true,
        Item::Part(_) => whole(subject).item == item.item,
        _ => subject.item == item.item,
    };
    is_there && is_on
}

/// The part of a pin, else the item itself: what a list of items counts a finding for
pub(crate) fn whole(subject: &ItemRef) -> ItemRef {
    match &subject.item {
        Item::Pin { part, .. } => ItemRef {
            item: Item::Part(part.clone()),
            ..subject.clone()
        },
        _ => subject.clone(),
    }
}

/// How many entries there are in words, those for a person to judge last: the numbers add up to the entries
fn in_words(entries: &[Entry]) -> String {
    let to_judge = entries.iter().filter(|e| is_to_judge(&e.row)).count();
    let judge = format!("{to_judge} to judge");
    match to_judge {
        0 => counts_in_words(&count(entries.iter().map(|e| &e.row))),
        n if n == entries.len() => judge,
        _ => {
            let words = counts_in_words(&count(entries.iter().map(|e| &e.row)));
            format!("{words}, {judge}")
        }
    }
}

fn is_to_judge(row: &FindingRow) -> bool {
    row.confidence == Confidence::Candidate
}

/// Draws the lists
pub(crate) fn show(
    ui: &mut Ui,
    focus: &Focus,
    found: &Result<ItemFindings, String>,
    out: &mut Vec<Request>,
) {
    let found = match found {
        Ok(found) => found,
        Err(why) => {
            notice(ui, Tone::Warn, format!("The checks could not run: {why}"));
            return;
        }
    };
    let help = "What the checks found about it, without what is waived. What a finding leads to is listed under it \
                and not counted";
    list(ui, focus, ("Findings", help), &found.about, out);
    if !found.named_in.is_empty() {
        let help = "Findings about something else whose message names it";
        list(ui, focus, ("Also named in", help), &found.named_in, out);
    }
}

fn list(
    ui: &mut Ui,
    focus: &Focus,
    (title, help): (&str, &str),
    entries: &[Entry],
    out: &mut Vec<Request>,
) {
    let mut pane = SubPane::new(format!("{title} ({})", entries.len()))
        .id_salt(title.to_owned())
        .tooltip(help.to_owned());
    if !entries.is_empty() {
        pane = pane.summary(in_words(entries));
    }
    pane.show(ui, |ui| {
        if entries.is_empty() {
            ui.muted_label("The checks that ran found nothing about it.");
        }
        for (at, entry) in entries.iter().enumerate() {
            if at > 0 {
                ui.separator();
            }
            finding(ui, focus, &entry.row, out);
            if !entry.leads_to.is_empty() {
                ui.muted_label("leads to");
                ui.indent(("leads to", at), |ui| {
                    for row in &entry.leads_to {
                        finding(ui, focus, row, out);
                    }
                });
            }
        }
    });
}

fn finding(ui: &mut Ui, focus: &Focus, row: &FindingRow, out: &mut Vec<Request>) {
    let tone = match row.severity {
        Severity::Error => Tone::Crit,
        Severity::Warning => Tone::Warn,
        Severity::Suggestion | Severity::Info => Tone::Neutral,
    };
    ui.horizontal_wrapped(|ui| {
        ui.badge(row.severity.name(), tone, row.title.as_str());
        ui.monospace(&row.check).on_hover_text(&row.title);
        if is_to_judge(row) {
            let help = "The check cannot decide it: a person has to look";
            ui.badge("to judge", Tone::Neutral, help);
        }
    });
    ui.add(Label::new(&row.message).wrap());
    if let Some(fix) = &row.fix {
        ui.muted_label(fix).on_hover_text("What would fix it");
    }
    let subjects = row.subjects.iter();
    draw::names(ui, focus, subjects.map(|s| (s, &[][..])), out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use better_erc::Severity::{Error, Info, Warning};
    use better_erc::workspace::query::Named;

    /// A finding about `net`, by default without a cause
    fn row(net: &str, severity: Severity) -> FindingRow {
        let item: ItemRef = format!("sensor:main/net:{net}").parse().unwrap();
        FindingRow {
            project: item.project.clone(),
            board: "main".to_owned(),
            check: "I2C-1".to_owned(),
            title: String::new(),
            severity,
            own_severity: None,
            cause: None,
            confidence: Confidence::Certain,
            message: format!("{net} is wrong"),
            fix: None,
            power_state: None,
            subjects: vec![Named {
                item,
                name: net.to_owned(),
            }],
            related: Vec::new(),
            fingerprint: net.to_owned(),
            short_id: net.to_owned(),
            waived: false,
            baseline: None,
        }
    }

    fn under(cause: &FindingRow, row: FindingRow) -> FindingRow {
        let cause = better_erc::checks::FindingRef {
            check: cause.check.clone(),
            fingerprint: cause.fingerprint.clone(),
            short_id: String::new(),
        };
        FindingRow {
            cause: Some(cause),
            ..row
        }
    }

    fn names(entries: &[Entry]) -> Vec<String> {
        let name = |row: &FindingRow| row.subjects[0].name.clone();
        let words = entries.iter().map(|e| {
            let under: Vec<String> = e.leads_to.iter().map(name).collect();
            format!("{}<{}>", name(&e.row), under.join(","))
        });
        words.collect()
    }

    /// The findings about nets that start with `A` are about the item
    fn split(rows: &[FindingRow]) -> ItemFindings {
        ItemFindings::split(rows, |row| row.subjects[0].name.starts_with('A'))
    }

    #[test]
    fn a_consequence_stands_under_its_cause_and_is_not_counted() {
        let cause = row("A1", Warning);
        let rows = [
            cause.clone(),
            under(&cause, row("A2", Info)),
            row("A3", Info),
        ];
        let found = split(&rows);
        assert_eq!(names(&found.about), ["A1<A2>", "A3<>"]);
        assert_eq!(in_words(&found.about), "1 warning, 1 info");
    }

    #[test]
    fn what_only_names_the_item_is_apart() {
        let cause = row("B1", Error);
        let rows = [
            cause.clone(),
            under(&cause, row("A1", Warning)),
            under(&cause, row("B2", Warning)),
            row("A2", Error),
        ];
        let found = split(&rows);
        assert_eq!(names(&found.about), ["A2<>", "A1<>"], "worst first");
        assert_eq!(names(&found.named_in), ["B1<B2>"]);
    }

    #[test]
    fn what_a_person_judges_is_in_the_words() {
        let mut judged = row("A1", Warning);
        judged.confidence = Confidence::Candidate;
        let found = split(&[judged.clone(), row("A2", Error)]);
        assert_eq!(in_words(&found.about), "1 error, 1 to judge");
        assert_eq!(in_words(&split(&[judged]).about), "1 to judge");
    }

    #[test]
    fn a_part_has_the_findings_of_its_pins() {
        let item = |text: &str| -> ItemRef { text.parse().unwrap() };
        let pin = item("sensor:main/U1.3");
        assert!(is_of(&pin, &item("sensor:main/U1")));
        assert!(!is_of(&pin, &item("sensor:main/U2")));
        assert!(!is_of(&pin, &item("sensor:other/U1")));
        assert!(!is_of(&pin, &item("sensor:main/U1.4")));
    }
}
