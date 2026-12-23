//! Which findings show and in which groups, worked out only when the answer or the choice changes.
//!
//! A cause and its consequences are one entry (RPT-29). The filters judge the cause, and the text may be in any of
//! them; only what is waived is judged for each finding. The counts are of entries.

use super::panel::FindingsFilter;
use super::query::{Findings, Row};
use better_erc::model::natural_cmp;
use better_erc::workspace::query::{FindingBlock, FindingRow, GroupBy, Waived, arrange};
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

    fn passes_waived(&self, row: &Row) -> bool {
        match self.waived {
            Waived::Hide => !row.found.waived,
            Waived::Show => true,
            Waived::Only => row.found.waived,
        }
    }
}

/// The findings that pass the filter of waived ones, each under the one it shows with: its cause when that passes
/// too, else itself
fn entries(rows: &[Row], choice: &Choice) -> BTreeMap<usize, Vec<usize>> {
    let mut entries: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (at, row) in rows.iter().enumerate() {
        if choice.passes_waived(row) {
            let cause = row.cause.filter(|c| choice.passes_waived(&rows[*c]));
            entries.entry(cause.unwrap_or(at)).or_default().push(at);
        }
    }
    entries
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
    /// Worst first, with places in [`Findings::rows`]
    pub blocks: Vec<FindingBlock>,
    /// By [`SEVERITIES`], without the consequences
    pub counts: [usize; 4],
}

impl Group {
    /// Its worst finding
    fn first(&self) -> usize {
        self.blocks[0].members[0].row
    }
}

/// Tells groups apart: how they were made, the project where names repeat, and the name
pub(super) type GroupKey = (u8, String, String);

/// A line of the list
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line {
    /// A place in [`Order::groups`]
    Group(usize),
    /// A finding that no other says the same as: a place in [`Findings::rows`]
    Finding(usize),
    /// What several findings say: places in [`Order::groups`] and [`Group::blocks`]
    Block(usize, usize),
    /// One of them: the places of its block, and its own in [`FindingBlock::members`]
    Member(usize, usize, usize),
    /// What the finding above leads to: a place in [`Findings::rows`]
    Consequence(usize),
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
        let mut rows: Vec<Vec<usize>> = Vec::new();
        for (at, entry) in entries(&findings.rows, choice) {
            let row = &findings.rows[at];
            let has_text = || entry.iter().any(|at| has(&findings.rows[*at], &text));
            if !on_page.is_none_or(|f| f.shows(row))
                || choice.hidden_confidences.contains(&row.found.confidence)
                || !(text.is_empty() || has_text())
            {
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
                    blocks: Vec::new(),
                    counts: [0; 4],
                });
                rows.push(Vec::new());
                self.groups.len() - 1
            });
            rows[group].extend(entry);
            self.groups[group].counts[severity] += 1;
        }
        for (group, rows) in self.groups.iter_mut().zip(rows) {
            group.blocks = blocks(findings, rows);
        }
        let worst = |g: &Group| findings.rows[g.first()].found.severity;
        self.groups.sort_by(|a, b| {
            let by_name = || natural_cmp(&a.name, &b.name).then_with(|| a.key.cmp(&b.key));
            worst(a).cmp(&worst(b)).then_with(by_name)
        });
        self.of = Some((findings.clone(), choice.clone(), on_page.cloned()));
    }

    /// How many findings show, those in folded groups among them and the consequences not
    pub(super) fn len(&self) -> usize {
        self.groups.iter().flat_map(|g| g.counts).sum()
    }

    /// The first finding of the list, folded or not
    pub(super) fn first(&self) -> Option<usize> {
        self.groups.first().map(Group::first)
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

    /// The lines: each group, and its findings with their consequences unless it is folded
    pub(super) fn lines(&self) -> Vec<Line> {
        let mut lines = Vec::with_capacity(self.groups.len() + self.len());
        for (at, group) in self.groups.iter().enumerate() {
            lines.push(Line::Group(at));
            if self.is_folded(group) {
                continue;
            }
            for (nth, block) in group.blocks.iter().enumerate() {
                let is_alone = block.members.len() == 1;
                if !is_alone {
                    lines.push(Line::Block(at, nth));
                }
                for (place, member) in block.members.iter().enumerate() {
                    lines.push(match is_alone {
                        true => Line::Finding(member.row),
                        false => Line::Member(at, nth, place),
                    });
                    lines.extend(member.consequences.iter().map(|r| Line::Consequence(*r)));
                }
            }
        }
        lines
    }

    /// The finding of a line, a place in [`Findings::rows`]; `None` for a line about several
    pub(super) fn finding(&self, line: Line) -> Option<usize> {
        match line {
            Line::Group(_) | Line::Block(..) => None,
            Line::Finding(row) | Line::Consequence(row) => Some(row),
            Line::Member(group, block, member) => {
                Some(self.groups[group].blocks[block].members[member].row)
            }
        }
    }
}

/// The rows of a group in blocks (RPT-28), with their places in [`Findings::rows`]
fn blocks(findings: &Findings, mut rows: Vec<usize>) -> Vec<FindingBlock> {
    // Worst first, as the answer has them
    rows.sort_unstable();
    let found: Vec<&FindingRow> = rows.iter().map(|r| &findings.rows[*r].found).collect();
    let mut blocks = arrange(&found);
    for member in blocks.iter_mut().flat_map(|b| &mut b.members) {
        member.row = rows[member.row];
        for at in &mut member.consequences {
            *at = rows[*at];
        }
    }
    blocks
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

#[cfg(test)]
mod tests {
    use super::super::panel::answer;
    use super::super::query::FindingsQuery;
    use super::*;

    /// Two buses without test points (DBG-18), each with its two lines (TEST-5)
    const DESIGN: &str = "i2c-11_device_off_on_live_bus";

    fn order(findings: Findings, choice: &Choice) -> (Arc<Findings>, Order) {
        let findings = Arc::new(findings);
        let mut order = Order::default();
        order.update(&findings, choice, None);
        (findings, order)
    }

    /// The lines of a check's group: `#` for a finding, `=` for a block and `>` for a consequence, with the check
    fn told(findings: &Findings, order: &Order, check: &str) -> Vec<String> {
        let name = |at: usize| findings.rows[at].found.check.as_str();
        let lines = order.lines().into_iter();
        let at = |l: &Line| matches!(l, Line::Group(g) if order.groups[*g].key.2 == check);
        let lines = lines.skip_while(|l| !at(l)).skip(1);
        lines
            .take_while(|l| !matches!(l, Line::Group(_)))
            .map(|line| match (line, order.finding(line)) {
                (Line::Consequence(_), Some(at)) => format!("> {}", name(at)),
                (_, Some(at)) => format!("# {}", name(at)),
                (_, None) => "=".to_owned(),
            })
            .collect()
    }

    #[test]
    fn a_block_names_each_finding_with_what_it_leads_to() {
        let (findings, order) = order(answer(DESIGN, &FindingsQuery), &Choice::default());
        assert_eq!(
            told(&findings, &order, "DBG-18"),
            [
                "=", "# DBG-18", "> TEST-5", "> TEST-5", "# DBG-18", "> TEST-5", "> TEST-5"
            ]
        );
        assert!(told(&findings, &order, "TEST-5").is_empty());
        // One that nothing else says stays a line of its own
        assert_eq!(told(&findings, &order, "I2C-11"), ["# I2C-11"]);
        assert_eq!(order.len(), findings.rows.len() - 4);
        assert_eq!(order.len(), findings.count());
        assert_eq!(order.counts.iter().sum::<usize>(), order.len());
    }

    #[test]
    fn every_finding_has_one_line() {
        for by in [
            GroupBy::Check,
            GroupBy::Severity,
            GroupBy::Item,
            GroupBy::Board,
        ] {
            let choice = Choice {
                by,
                ..Choice::default()
            };
            let (findings, order) = order(answer(DESIGN, &FindingsQuery), &choice);
            let lines = order.lines().into_iter();
            let mut rows: Vec<usize> = lines.filter_map(|l| order.finding(l)).collect();
            rows.sort_unstable();
            assert_eq!(rows, (0..findings.rows.len()).collect::<Vec<_>>(), "{by:?}");
            let worst = |g: &Group| findings.rows[g.first()].found.severity;
            assert!(order.groups.is_sorted_by_key(worst), "{by:?}");
        }
    }

    #[test]
    fn a_text_in_a_consequence_shows_it_under_its_cause() {
        let choice = Choice {
            text: "test-5".to_owned(),
            ..Choice::default()
        };
        let (findings, order) = order(answer(DESIGN, &FindingsQuery), &choice);
        assert_eq!(order.len(), 2);
        assert_eq!(told(&findings, &order, "DBG-18").len(), 7);
    }

    #[test]
    fn a_waived_consequence_shows_alone_among_the_waived() {
        let mut findings = answer(DESIGN, &FindingsQuery);
        let row = findings.rows.iter_mut().find(|r| r.found.check == "TEST-5");
        row.unwrap().found.waived = true;
        let hidden = order(findings.clone(), &Choice::default());
        assert_eq!(told(&hidden.0, &hidden.1, "DBG-18").len(), 6);
        let only = Choice {
            waived: Waived::Only,
            ..Choice::default()
        };
        let only = order(findings, &only);
        assert_eq!(told(&only.0, &only.1, "TEST-5"), ["# TEST-5"]);
        assert_eq!(only.1.len(), 1);
    }
}
