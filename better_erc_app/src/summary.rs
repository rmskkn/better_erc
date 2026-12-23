//! Findings counted, for the places that show no list of them.

use better_erc::checks::{Confidence, Severity};
use better_erc::workspace::query::{FindingCounts, FindingRow};
use std::collections::BTreeSet;
use ve_theme::Tone;

/// Counts findings by severity, without the candidates that are for a person to judge and without the consequences
/// that stand under their cause among the same rows
pub(crate) fn count<'a>(rows: impl IntoIterator<Item = &'a FindingRow>) -> FindingCounts {
    let rows: Vec<&FindingRow> = rows.into_iter().collect();
    // As `arrange` tells findings apart: another project, board or power state can have the same fingerprint
    let key = |row: &'a FindingRow, fingerprint: &'a str| {
        (&row.project, &row.board, &row.power_state, fingerprint)
    };
    let causes = rows.iter().filter(|r| r.cause.is_none());
    let causes: BTreeSet<_> = causes.map(|r| key(r, &r.fingerprint)).collect();
    let mut counts = FindingCounts::default();
    for row in rows {
        let under_its_cause =
            (row.cause.as_ref()).is_some_and(|c| causes.contains(&key(row, &c.fingerprint)));
        if row.confidence == Confidence::Candidate || under_its_cause {
            continue;
        }
        *match row.severity {
            Severity::Error => &mut counts.errors,
            Severity::Warning => &mut counts.warnings,
            Severity::Suggestion => &mut counts.suggestions,
            Severity::Info => &mut counts.infos,
        } += 1;
    }
    counts
}

/// Counts in words, worst first: `2 errors, 1 warning`
pub(crate) fn counts_in_words(counts: &FindingCounts) -> String {
    let kinds = [
        (counts.errors, "error"),
        (counts.warnings, "warning"),
        (counts.suggestions, "suggestion"),
        (counts.infos, "info"),
    ];
    let words: Vec<String> = kinds
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, kind)| format!("{n} {kind}{}", if *n == 1 { "" } else { "s" }))
        .collect();
    match words.is_empty() {
        true => "no findings".to_owned(),
        false => words.join(", "),
    }
}

/// The tone of the worst finding
pub(crate) fn worst(counts: &FindingCounts) -> Tone {
    match counts {
        FindingCounts { errors: 1.., .. } => Tone::Crit,
        FindingCounts { warnings: 1.., .. } => Tone::Warn,
        _ => Tone::Good,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_read_worst_first() {
        let counts = FindingCounts {
            errors: 1,
            warnings: 2,
            ..FindingCounts::default()
        };
        assert_eq!(counts_in_words(&counts), "1 error, 2 warnings");
        assert_eq!(worst(&counts), Tone::Crit);
        assert_eq!(counts_in_words(&FindingCounts::default()), "no findings");
        assert_eq!(worst(&FindingCounts::default()), Tone::Good);
    }
}
