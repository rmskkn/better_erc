//! What stands around the views: the workspace on the left, the inspector on the right, the power states in the top
//! bar. Each is drawn from a query's answer and returns requests, as a view does.

mod inspector;
mod power_state;
mod workspace;

pub(crate) use inspector::Inspector;
pub(crate) use power_state::{PICKER, PICKER_WIDTH, PowerStates};
pub(crate) use workspace::WorkspacePanel;

use better_erc::checks::{Confidence, Severity};
use better_erc::workspace::query::{FindingCounts, FindingRow};
use ve_dash::Status;

/// Counts findings by severity, without the candidates that are for a person to judge
fn count<'a>(rows: impl IntoIterator<Item = &'a FindingRow>) -> FindingCounts {
    let mut counts = FindingCounts::default();
    for row in rows {
        if row.confidence == Confidence::Candidate {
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
fn counts_in_words(counts: &FindingCounts) -> String {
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

/// The light of the worst finding
fn worst(counts: &FindingCounts) -> Status {
    match counts {
        FindingCounts { errors: 1.., .. } => Status::Crit,
        FindingCounts { warnings: 1.., .. } => Status::Warn,
        _ => Status::Good,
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
        assert_eq!(worst(&counts), Status::Crit);
        assert_eq!(counts_in_words(&FindingCounts::default()), "no findings");
        assert_eq!(worst(&FindingCounts::default()), Status::Good);
    }
}
