//! What the view asks, which rows of the answer it shows, and in which order.

use crate::session::Query;
use better_erc::model::natural_cmp;
use better_erc::workspace::Selection;
use better_erc::workspace::query::{FindingCounts, PartRow, Supply};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

/// Every part on the selected boards, by designator
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PartsQuery;

impl Query for PartsQuery {
    type Answer = Vec<PartRow>;

    fn run(&self, on: &Selection) -> Vec<PartRow> {
        on.parts()
    }
}

/// A column of the table
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum By {
    #[default]
    Part,
    Findings,
    Class,
    Value,
    OrderCode,
    Footprint,
    Sheet,
    Supply,
    Fitted,
}

/// Which parts show, and in which order. It is no part of the query: a letter typed asks nothing again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct PartChoice {
    /// A part of any text of the row, in any case
    pub(super) text: String,
    pub(super) with_findings: bool,
    pub(super) not_fitted: bool,
    pub(super) by: By,
    /// From the last to the first
    pub(super) reverse: bool,
}

impl PartChoice {
    /// The places in `parts` of those that show, in their order
    pub(super) fn rows(&self, parts: &[PartRow]) -> Vec<usize> {
        let text = self.text.trim().to_lowercase();
        let mut rows: Vec<usize> = (0..parts.len())
            .filter(|i| self.shows(&parts[*i], &text))
            .collect();
        rows.sort_by(|a, b| self.order(&parts[*a], &parts[*b]));
        rows
    }

    /// Shows every part again, in the same order
    pub(super) fn clear(&mut self) {
        *self = PartChoice {
            by: self.by,
            reverse: self.reverse,
            ..PartChoice::default()
        };
    }

    /// Orders by `by`, or turns the order round when it is that already
    pub(super) fn order_by(&mut self, by: By) {
        self.reverse = self.by == by && !self.reverse;
        self.by = by;
    }

    fn shows(&self, part: &PartRow, text: &str) -> bool {
        let texts = [
            Some(&part.part.name),
            part.value.as_ref(),
            part.class.as_ref(),
            part.mpn.as_ref(),
            part.footprint.as_ref(),
            Some(&part.sheet),
        ];
        let has_text = texts
            .into_iter()
            .flatten()
            .any(|t| t.to_lowercase().contains(text));
        let has_findings = part.findings.is_some_and(|f| rank(&f) != [0; 4]);
        has_text && (has_findings || !self.with_findings) && (!part.fitted || !self.not_fitted)
    }

    /// A missing value stands last in both directions; equal parts keep the order of their designators
    fn order(&self, a: &PartRow, b: &PartRow) -> Ordering {
        let texts = |a: Option<&str>, b: Option<&str>| match (a, b) {
            (Some(a), Some(b)) => self.turned(natural_cmp(a, b)),
            (a, b) => b.is_some().cmp(&a.is_some()),
        };
        match self.by {
            By::Part => self.turned(natural_cmp(&a.part.name, &b.part.name)),
            // The worst first
            By::Findings => match (&a.findings, &b.findings) {
                (Some(a), Some(b)) => self.turned(rank(b).cmp(&rank(a))),
                (a, b) => b.is_some().cmp(&a.is_some()),
            },
            By::Class => texts(a.class.as_deref(), b.class.as_deref()),
            By::Value => texts(a.value.as_deref(), b.value.as_deref()),
            By::OrderCode => texts(a.mpn.as_deref(), b.mpn.as_deref()),
            By::Footprint => texts(a.footprint.as_deref(), b.footprint.as_deref()),
            By::Sheet => self.turned(natural_cmp(&a.sheet, &b.sheet)),
            By::Supply => match (level(a), level(b)) {
                (Some(a), Some(b)) => self.turned(a.cmp(&b)),
                (a, b) => b.is_some().cmp(&a.is_some()),
            },
            By::Fitted => self.turned(a.fitted.cmp(&b.fitted)),
        }
    }

    fn turned(&self, order: Ordering) -> Ordering {
        match self.reverse {
            true => order.reverse(),
            false => order,
        }
    }
}

/// How bad the findings are: one error is worse than any number of warnings
fn rank(counts: &FindingCounts) -> [usize; 4] {
    [
        counts.errors,
        counts.warnings,
        counts.suggestions,
        counts.infos,
    ]
}

/// Off first; `None` when it is not known
fn level(part: &PartRow) -> Option<u8> {
    match part.supply {
        Some(Supply::Off { .. }) => Some(0),
        Some(Supply::On) => Some(1),
        Some(Supply::Unknown { .. }) | None => None,
    }
}
