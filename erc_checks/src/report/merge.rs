//! Merging repeats in the text and Markdown reports: of each run of findings with the same check and severity,
//! the first [`MERGE_SHOWN`] are shown in full and the rest as one line that counts them and names their subjects.
//! JSON and SARIF always keep every finding.

use crate::finding::{BaselineState, Finding};
use crate::meta::Severity;
use std::collections::BTreeSet;

/// How many findings of one check and severity a merged list shows in full
pub const MERGE_SHOWN: usize = 3;

/// The longest the subject list of a merged line grows, in characters, before the rest are only counted
pub(crate) const MERGE_NAMES_CHARS_MAX: usize = 60;

/// One line of a merged list: a finding in full, or the rest of a run of findings of one check and severity
pub(crate) enum Item<'a> {
    Full(&'a Finding),
    Rest(Rest),
}

impl Item<'_> {
    pub fn check(&self) -> &str {
        match self {
            Item::Full(f) => &f.check,
            Item::Rest(r) => &r.check,
        }
    }

    /// How many findings the line stands for
    fn count(&self) -> usize {
        match self {
            Item::Full(_) => 1,
            Item::Rest(r) => r.count,
        }
    }
}

/// The lines of the style checks ([`crate::STYLE`]), which a report shows in a group of their own
pub(crate) struct StyleGroup<'a> {
    pub items: Vec<Item<'a>>,
    /// The findings in the group, merged ones included
    pub count: usize,
}

/// `items` without the style checks' lines, and those lines as a group; both keep their order
pub(crate) fn split_style(items: Vec<Item<'_>>) -> (Vec<Item<'_>>, StyleGroup<'_>) {
    let (style, rest): (Vec<_>, Vec<_>) =
        items.into_iter().partition(|i| crate::is_style(i.check()));
    let count = style.iter().map(Item::count).sum();
    (
        rest,
        StyleGroup {
            items: style,
            count,
        },
    )
}

/// The findings of one check and severity past the first [`MERGE_SHOWN`]
pub(crate) struct Rest {
    pub check: String,
    pub severity: Severity,
    /// The findings merged into this line
    pub count: usize,
    /// Of them, the ones new against the baseline
    pub new: usize,
    /// Their distinct subject names in order, as many as fit [`MERGE_NAMES_CHARS_MAX`] (at least one): of each
    /// finding its parts, else its pins, else all its subjects
    pub names: Vec<String>,
    /// The distinct subject names left out of `names`
    pub names_left: usize,
    /// All distinct subject names of the merged findings
    pub names_total: usize,
    /// What the names are: `parts`, `pins` or `subjects` where they mix or are neither
    pub kind: &'static str,
}

impl Rest {
    fn of(findings: &[Finding]) -> Rest {
        let first = findings
            .first()
            .expect("a merged run holds at least two findings");
        let mut seen = BTreeSet::new();
        let mut kinds = BTreeSet::new();
        let mut all: Vec<&str> = Vec::new();
        for f in findings {
            let (kind, named) = ["part", "pin"]
                .iter()
                .map(|kind| {
                    let named: Vec<_> = f.subjects.iter().filter(|s| s.kind == *kind).collect();
                    (*kind, named)
                })
                .find(|(_, named)| !named.is_empty())
                .unwrap_or_else(|| ("", f.subjects.iter().collect()));
            kinds.insert(kind);
            all.extend(
                named
                    .into_iter()
                    .map(|s| s.name.as_str())
                    .filter(|n| seen.insert(*n)),
            );
        }
        let kind = match kinds.into_iter().collect::<Vec<_>>()[..] {
            ["part"] => "parts",
            ["pin"] => "pins",
            _ => "subjects",
        };
        let mut names = Vec::new();
        let mut chars = 0;
        for n in &all {
            let len = n.chars().count() + 2;
            if !names.is_empty() && chars + len > MERGE_NAMES_CHARS_MAX {
                break;
            }
            chars += len;
            names.push((*n).to_owned());
        }
        Rest {
            check: first.check.clone(),
            severity: first.severity,
            count: findings.len(),
            new: findings
                .iter()
                .filter(|f| f.baseline == Some(BaselineState::New))
                .count(),
            names_left: all.len() - names.len(),
            names_total: all.len(),
            kind,
            names,
        }
    }

    /// ` (17 parts)` where the merged findings name more subjects than there are findings, else nothing, so a
    /// count of findings never reads as a count of names
    pub fn names_count(&self) -> String {
        if self.names_total > self.count {
            format!(" ({} {})", self.names_total, self.kind)
        } else {
            String::new()
        }
    }

    /// `R4, R5, R6 and 12 others`
    pub fn subjects(&self) -> String {
        let mut s = self.names.join(", ");
        if self.names_left > 0 {
            s += &format!(
                " and {} other{}",
                self.names_left,
                if self.names_left == 1 { "" } else { "s" }
            );
        }
        s
    }
}

/// `findings` as a list shows them: each in full without `merge`, else each run of one check and severity cut to
/// its first [`MERGE_SHOWN`] and a [`Rest`] of at least two. The findings come sorted (worst first, then by check),
/// so a check's findings of one severity are one run.
pub(crate) fn items(findings: &[Finding], merge: bool) -> Vec<Item<'_>> {
    if !merge {
        return findings.iter().map(Item::Full).collect();
    }
    let mut out = Vec::new();
    for run in findings.chunk_by(|a, b| a.check == b.check && a.severity == b.severity) {
        if run.len() < MERGE_SHOWN + 2 {
            out.extend(run.iter().map(Item::Full));
        } else {
            out.extend(run[..MERGE_SHOWN].iter().map(Item::Full));
            out.push(Item::Rest(Rest::of(&run[MERGE_SHOWN..])));
        }
    }
    out
}

/// How many findings `items` merges away
pub(crate) fn merged(findings: &[Finding], merge: bool) -> usize {
    if !merge {
        return 0;
    }
    findings
        .chunk_by(|a, b| a.check == b.check && a.severity == b.severity)
        .filter(|run| run.len() >= MERGE_SHOWN + 2)
        .map(|run| run.len() - MERGE_SHOWN)
        .sum()
}
