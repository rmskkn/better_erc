//! The findings view: filtered, grouped, each with its items.

use super::{Named, Selected, Selection};
use crate::workspace::{ItemRef, ProjectName};
use erc_checks::{BaselineState, Confidence, Finding, Severity, SubjectRef};
use erc_model::{Subject, natural_cmp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Which waived findings to show
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Waived {
    #[default]
    Hide,
    Show,
    Only,
}

/// Which findings to show; the default shows all but the waived ones
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FindingFilter {
    /// Check ids and categories (`I2C-3`, `I2C`); empty: every check
    pub checks: Vec<String>,
    /// Of these severities; empty: every one
    pub severities: Vec<Severity>,
    /// Of these confidences; empty: every one. The candidates of judgement checks are among the findings.
    pub confidences: Vec<Confidence>,
    pub waived: Waived,
    /// Only those about this item or, for a part, one of its pins; a board: those on it
    pub item: Option<ItemRef>,
    /// Text in the message, the check's id or title or an item's name, whatever the case
    pub text: String,
}

/// What findings are grouped by
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupBy {
    #[default]
    Check,
    Severity,
    /// The first item a finding is about
    Item,
    Board,
}

/// Findings with something in common
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FindingGroup {
    /// `I2C-1 Pull-ups present`, `error`, `U1`, `sensor`
    pub name: String,
    /// The item, when grouped by item
    pub item: Option<ItemRef>,
    /// Never empty, worst first
    pub findings: Vec<FindingRow>,
}

/// A finding with its items
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FindingRow {
    pub project: ProjectName,
    /// The board it is about, or the project's when it is about several
    pub board: String,
    /// The catalogue id (`I2C-1`)
    pub check: String,
    /// The check's title in the catalogue
    pub title: String,
    pub severity: Severity,
    pub confidence: Confidence,
    pub message: String,
    pub fix: Option<String>,
    /// The power state it was found in
    pub power_state: Option<String>,
    /// What it is about
    pub subjects: Vec<Named>,
    /// What the message names besides
    pub related: Vec<Named>,
    /// What waivers and baselines know it by
    pub fingerprint: String,
    /// A few characters that name it in this run (`k3f`)
    pub short_id: String,
    pub waived: bool,
    /// Against the run's baseline, when it had one
    pub baseline: Option<BaselineState>,
}

impl Selection {
    /// The findings on the selected boards that pass `filter`, in groups. Groups by severity come worst first,
    /// others in the order of their names.
    pub fn findings(&self, filter: &FindingFilter, by: GroupBy) -> Vec<FindingGroup> {
        let mut rows: Vec<FindingRow> = Vec::new();
        for selected in &self.projects {
            rows.extend(selected.findings(filter));
        }
        let mut groups: Vec<FindingGroup> = Vec::new();
        let mut places: BTreeMap<(String, Option<ItemRef>), usize> = BTreeMap::new();
        for row in rows {
            let item = match by {
                GroupBy::Item => row.subjects.first().map(|s| s.item.clone()),
                _ => None,
            };
            let name = match by {
                GroupBy::Check => format!("{} {}", row.check, row.title).trim().to_owned(),
                GroupBy::Severity => row.severity.name().to_owned(),
                GroupBy::Item => match row.subjects.first() {
                    Some(subject) => subject.name.clone(),
                    None => row.board.clone(),
                },
                GroupBy::Board => row.board.clone(),
            };
            let place = *places
                .entry((name.clone(), item.clone()))
                .or_insert_with(|| {
                    groups.push(FindingGroup {
                        name,
                        item,
                        findings: Vec::new(),
                    });
                    groups.len() - 1
                });
            groups[place].findings.push(row);
        }
        for group in &mut groups {
            group.findings.sort_by(|a, b| {
                let key = |r: &FindingRow| (r.severity, r.confidence);
                key(a)
                    .cmp(&key(b))
                    .then_with(|| natural_cmp(&a.check, &b.check))
            });
        }
        match by {
            GroupBy::Severity => groups.sort_by_key(|g| g.findings[0].severity),
            _ => groups
                .sort_by(|a, b| natural_cmp(&a.name, &b.name).then_with(|| a.item.cmp(&b.item))),
        }
        groups
    }
}

impl Selected {
    fn findings(&self, filter: &FindingFilter) -> Vec<FindingRow> {
        let Ok(run) = &self.snapshot.run else {
            return Vec::new();
        };
        let report = &run.report;
        let titles: BTreeMap<&str, &str> = report
            .checks
            .iter()
            .map(|c| (c.id.as_str(), c.title.as_str()))
            .collect();
        let about = match &filter.item {
            Some(item) => match self.snapshot.resolve(item) {
                Some(subject) => Some(subject),
                None => return Vec::new(),
            },
            None => None,
        };
        let text = filter.text.to_lowercase();
        let findings = report.findings.iter().chain(&report.candidates);
        findings
            .filter(|f| self.has(f) && filter.passes(f))
            .filter(|f| about.is_none_or(|item| self.is_about(f, item)))
            .map(|f| self.row(f, titles.get(f.check.as_str()).copied().unwrap_or("")))
            .filter(|row| text.is_empty() || row.contains(&text))
            .collect()
    }

    /// Whether a finding is on a selected board
    fn has(&self, f: &Finding) -> bool {
        if f.subjects.is_empty() {
            let boards = &self.snapshot.design.boards;
            return self
                .boards
                .iter()
                .any(|b| boards[b.index()].name == f.board);
        }
        let mut subjects = f.subjects.iter();
        subjects.any(|s| self.boards.contains(&s.subject.board()))
    }

    /// Whether a finding is about `item`: a joined net's findings are about each of its members
    pub(super) fn is_about(&self, f: &Finding, item: Subject) -> bool {
        let snapshot = &self.snapshot;
        let whole_net = |s: Subject| match s {
            Subject::Net(b, n) => snapshot.circuit(b).and_then(|c| c.net(b, n)),
            _ => None,
        };
        let net = whole_net(item);
        f.subjects.iter().chain(&f.related).any(|s| {
            let part_of = match (item, s.subject) {
                (Subject::Board(b), s) => b == s.board(),
                (Subject::Part(b, part), Subject::Pin(on, pin)) => {
                    b == on && snapshot.design.board(b).pin(pin).part == part
                }
                _ => false,
            };
            s.subject == item || part_of || (net.is_some() && whole_net(s.subject) == net)
        })
    }

    fn row(&self, f: &Finding, title: &str) -> FindingRow {
        let named = |s: &SubjectRef| {
            Some(Named {
                item: self.snapshot.item(s.subject)?,
                name: s.name.clone(),
            })
        };
        FindingRow {
            project: self.snapshot.project.clone(),
            board: f.board.clone(),
            check: f.check.clone(),
            title: title.to_owned(),
            severity: f.severity,
            confidence: f.confidence,
            message: f.message.clone(),
            fix: f.fix.clone(),
            power_state: f.state.clone(),
            subjects: f.subjects.iter().filter_map(named).collect(),
            related: f.related.iter().filter_map(named).collect(),
            fingerprint: f.fingerprint.clone(),
            short_id: f.short_id.clone(),
            waived: f.waived(),
            baseline: f.baseline,
        }
    }
}

impl FindingFilter {
    /// Whether a finding passes what needs neither its items nor its title
    fn passes(&self, f: &Finding) -> bool {
        let category = f.check.split('-').next().unwrap_or(&f.check);
        let check =
            self.checks.is_empty() || self.checks.iter().any(|c| *c == f.check || c == category);
        let severity = self.severities.is_empty() || self.severities.contains(&f.severity);
        let confidence = self.confidences.is_empty() || self.confidences.contains(&f.confidence);
        let waived = match self.waived {
            Waived::Hide => !f.waived(),
            Waived::Show => true,
            Waived::Only => f.waived(),
        };
        check && severity && confidence && waived
    }
}

impl FindingRow {
    /// Whether `text`, in lower case, is in what a row shows
    fn contains(&self, text: &str) -> bool {
        let names = self.subjects.iter().chain(&self.related).map(|n| &n.name);
        [&self.check, &self.title, &self.message]
            .into_iter()
            .chain(names)
            .any(|shown| shown.to_lowercase().contains(text))
    }
}
