//! Which findings show and in which groups, worked out only when the answer or the choice changes.

use super::panel::FindingsFilter;
use super::query::{Findings, Row};
use better_erc::model::natural_cmp;
use better_erc::workspace::query::{GroupBy, Waived};
use better_erc::{Confidence, Severity};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Every severity, worst first
pub(super) const SEVERITIES: [Severity; 4] = [
    Severity::Error,
    Severity::Warning,
    Severity::Suggestion,
    Severity::Info,
];

/// What the person chose to see; it only hides and orders rows, so it is no part of the query
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Choice {
    pub by: GroupBy,
    pub hidden_severities: BTreeSet<Severity>,
    pub hidden_confidences: BTreeSet<Confidence>,
    pub waived: Waived,
    pub text: String,
}

impl Choice {
    /// Shows every finding again; the grouping stays
    pub(super) fn clear(&mut self) {
        *self = Choice {
            by: self.by,
            waived: Waived::Show,
            ..Choice::default()
        };
    }

    /// Whether a finding passes all but the filter of severities, which has its counts from the rest
    fn passes_but_severity(&self, row: &Row, text: &str) -> bool {
        let waived = match self.waived {
            Waived::Hide => !row.found.waived,
            Waived::Show => true,
            Waived::Only => row.found.waived,
        };
        waived
            && !self.hidden_confidences.contains(&row.found.confidence)
            && (text.is_empty() || has(row, text))
    }
}

/// Whether `text`, in lower case, is in what a finding shows
fn has(row: &Row, text: &str) -> bool {
    let found = &row.found;
    let items = row.subjects.iter().chain(&row.related);
    [&found.check, &found.title, &found.message]
        .into_iter()
        .chain(items.map(|i| &i.named.name))
        .any(|shown| shown.to_lowercase().contains(text))
}

/// Findings with something in common
#[derive(Clone, Debug)]
pub(super) struct Group {
    pub key: GroupKey,
    /// `I2C-1 Pull-ups present`, `error`, `U1`, `sensor`
    pub name: String,
    /// Places in [`Findings::rows`], worst first
    pub rows: Vec<usize>,
    /// By [`SEVERITIES`]
    pub counts: [usize; 4],
}

/// Tells groups apart: how they were made, the project where names repeat, and the name
pub(super) type GroupKey = (u8, String, String);

/// A line of the list
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line {
    /// A place in [`Order::groups`]
    Group(usize),
    /// A place in [`Findings::rows`]
    Finding(usize),
}

/// The list as it shows
#[derive(Default)]
pub(super) struct Order {
    of: Option<(Arc<Findings>, Choice, Option<FindingsFilter>)>,
    pub groups: Vec<Group>,
    /// By [`SEVERITIES`]: what shows, or would were its severity not hidden
    pub counts: [usize; 4],
    pub folded: BTreeSet<GroupKey>,
}

impl Order {
    /// Brings the groups up to `findings`, `choice` and the page's filter
    pub(super) fn update(
        &mut self,
        findings: &Arc<Findings>,
        choice: &Choice,
        on_page: Option<&FindingsFilter>,
    ) {
        let is_same = |(f, c, p): &(Arc<Findings>, Choice, Option<FindingsFilter>)| {
            Arc::ptr_eq(f, findings) && c == choice && p.as_ref() == on_page
        };
        if self.of.as_ref().is_some_and(is_same) {
            return;
        }
        let text = choice.text.trim().to_lowercase();
        self.counts = [0; 4];
        let mut places: BTreeMap<GroupKey, usize> = BTreeMap::new();
        self.groups.clear();
        for (at, row) in findings.rows.iter().enumerate() {
            if !on_page.is_none_or(|f| f.shows(row)) || !choice.passes_but_severity(row, &text) {
                continue;
            }
            let severity = place(row.found.severity);
            self.counts[severity] += 1;
            if choice.hidden_severities.contains(&row.found.severity) {
                continue;
            }
            let (key, name) = group_of(row, choice.by);
            let group = *places.entry(key.clone()).or_insert_with(|| {
                self.groups.push(Group {
                    key,
                    name,
                    rows: Vec::new(),
                    counts: [0; 4],
                });
                self.groups.len() - 1
            });
            self.groups[group].rows.push(at);
            self.groups[group].counts[severity] += 1;
        }
        // A group's first row is its worst
        let worst = |g: &Group| findings.rows[g.rows[0]].found.severity;
        self.groups.sort_by(|a, b| {
            let by_name = || natural_cmp(&a.name, &b.name).then_with(|| a.key.cmp(&b.key));
            worst(a).cmp(&worst(b)).then_with(by_name)
        });
        self.of = Some((findings.clone(), choice.clone(), on_page.cloned()));
    }

    /// How many findings show, those in folded groups among them
    pub(super) fn len(&self) -> usize {
        self.groups.iter().map(|g| g.rows.len()).sum()
    }

    /// The first finding of the list, folded or not
    pub(super) fn first(&self) -> Option<usize> {
        self.groups.first()?.rows.first().copied()
    }

    pub(super) fn is_folded(&self, group: &Group) -> bool {
        self.folded.contains(&group.key)
    }

    pub(super) fn all_folded(&self) -> bool {
        !self.groups.is_empty() && self.groups.iter().all(|g| self.is_folded(g))
    }

    /// Folds every group, or opens them when all are folded
    pub(super) fn fold_all(&mut self) {
        if self.all_folded() {
            self.folded.clear();
        } else {
            self.folded = self.groups.iter().map(|g| g.key.clone()).collect();
        }
    }

    pub(super) fn toggle(&mut self, group: usize) {
        let key = self.groups[group].key.clone();
        if !self.folded.remove(&key) {
            self.folded.insert(key);
        }
    }

    /// The lines: each group, and its findings unless it is folded
    pub(super) fn lines(&self) -> Vec<Line> {
        let mut lines = Vec::with_capacity(self.groups.len() + self.len());
        for (at, group) in self.groups.iter().enumerate() {
            lines.push(Line::Group(at));
            if !self.is_folded(group) {
                lines.extend(group.rows.iter().map(|r| Line::Finding(*r)));
            }
        }
        lines
    }
}

/// The place of a severity in [`SEVERITIES`]
fn place(severity: Severity) -> usize {
    SEVERITIES
        .iter()
        .position(|s| *s == severity)
        .unwrap_or_default()
}

fn group_of(row: &Row, by: GroupBy) -> (GroupKey, String) {
    let found = &row.found;
    let project = found.project.to_string();
    match by {
        GroupBy::Check => {
            let name = format!("{} {}", found.check, found.title);
            ((0, String::new(), found.check.clone()), name)
        }
        GroupBy::Severity => {
            let name = found.severity.name().to_owned();
            ((1, String::new(), name.clone()), name)
        }
        GroupBy::Item => match row.subjects.first() {
            // The kind and the reference tell a part from a net of the same name
            Some(first) => {
                let name = format!("{} {}", first.kind, first.named.name);
                let key = format!("{} {}", first.kind, first.named.item);
                ((2, project, key), name)
            }
            None => {
                let name = format!("board {}", found.board);
                ((2, project, name.clone()), name)
            }
        },
        GroupBy::Board => ((3, project, found.board.clone()), found.board.clone()),
    }
}
