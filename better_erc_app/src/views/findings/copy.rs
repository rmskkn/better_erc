//! A finding as plain text, for a message or an issue.

use super::query::{Item, Row};
use std::fmt::Write as _;

/// The whole finding: what a person needs who does not have the app open
pub(super) fn text(row: &Row) -> String {
    let found = &row.found;
    let marks: Vec<&str> = row.marks().into_iter().map(|(word, _)| word).collect();
    let marks = match marks.is_empty() {
        true => String::new(),
        false => format!(" ({})", marks.join(", ")),
    };
    let mut out = format!(
        "{} {} {}{marks}\n{}\n",
        found.severity.name(),
        found.check,
        found.title,
        found.message
    );
    let mut line = |name: &str, value: &str| {
        if !value.is_empty() {
            // Writing to a string cannot fail
            let _ = writeln!(out, "{name}: {value}");
        }
    };
    line("Fix", found.fix.as_deref().unwrap_or_default());
    line("Project", &found.project.to_string());
    line("Board", &found.board);
    line(
        "Power state",
        found.power_state.as_deref().unwrap_or_default(),
    );
    line("Variant", row.variant.as_deref().unwrap_or_default());
    line("About", &names(&row.subjects));
    line("Related", &names(&row.related));
    for fact in &row.facts {
        line(&fact.name, &format!("{} ({})", fact.value, fact.source));
    }
    line("Drawn at", &row.places.join("; "));
    if let Some(waiver) = &row.waiver {
        let said = format!("{}, {}: {}", waiver.who, waiver.date, waiver.reason);
        line("Waiver", &said);
    }
    line("Fingerprint", &found.fingerprint);
    out
}

fn names(items: &[Item]) -> String {
    let names: Vec<String> = items
        .iter()
        .map(|i| format!("{} {}", i.kind, i.named.name))
        .collect();
    names.join(", ")
}
