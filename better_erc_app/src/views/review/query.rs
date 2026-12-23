//! What the view asks: the nets or parts with their verdicts, and one of them in full.

use super::interface::{self, InterfaceDetail, Marks, OnInterface};
use crate::session::Query;
use crate::summary::count;
use better_erc::checks::Confidence;
use better_erc::review::Standing;
use better_erc::workspace::query::{
    FindingCounts, FindingRow, Named, NetDetail, NetRow, PartDetail,
};
use better_erc::workspace::{
    FindingFilter, GroupBy, Item, ItemRef, ProjectName, Selection, Snapshot,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The nets or the parts of the selected boards with their verdicts
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ReviewQuery {
    pub what: Reviewed,
}

/// What is reviewed one by one
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Reviewed {
    #[default]
    Nets,
    Parts,
}

/// A net or a part to review
#[derive(Clone, Debug, PartialEq)]
pub struct ReviewRow {
    /// Which load of the project it is of
    pub generation: u64,
    /// The item to give a verdict on, with the name to show
    pub item: Named,
    /// What a click selects: a net on every board it runs over
    pub members: Vec<ItemRef>,
    pub standing: Standing,
    /// The interfaces it is on; empty when none was recognised
    pub interfaces: Vec<OnInterface>,
    /// The findings about it, a part's also those about its pins; `None` when the checks could not run
    pub findings: Option<FindingCounts>,
}

impl Reviewed {
    /// `net` or `part`
    pub(super) fn one(self) -> &'static str {
        match self {
            Reviewed::Nets => "net",
            Reviewed::Parts => "part",
        }
    }

    /// `nets` or `parts`
    pub(super) fn many(self) -> &'static str {
        match self {
            Reviewed::Nets => "nets",
            Reviewed::Parts => "parts",
        }
    }

    pub(super) fn other(self) -> Reviewed {
        match self {
            Reviewed::Nets => Reviewed::Parts,
            Reviewed::Parts => Reviewed::Nets,
        }
    }
}

impl Query for ReviewQuery {
    type Answer = Vec<ReviewRow>;

    /// In the order of the Nets and Parts pages. Only what is on a project's own boards: a linked board has a review
    /// of its own.
    fn run(&self, on: &Selection) -> Vec<ReviewRow> {
        let marks = Marks::of(on);
        match self.what {
            Reviewed::Nets => nets(on, &marks),
            Reviewed::Parts => {
                let own_parts = on.parts().into_iter().filter_map(|part| {
                    let snapshot = own(on, &part.part.item)?;
                    Some(ReviewRow {
                        generation: snapshot.generation,
                        members: vec![part.part.item.clone()],
                        standing: snapshot.standing(&part.part.item),
                        interfaces: marks.on(snapshot, &part.part.item),
                        findings: part.findings,
                        item: part.part,
                    })
                });
                own_parts.collect()
            }
        }
    }
}

fn nets(on: &Selection, marks: &Marks) -> Vec<ReviewRow> {
    let findings = NetFindings::of(on);
    let own_nets = on.nets().into_iter().filter_map(|net| {
        let (snapshot, item) = own_member(on, &net)?;
        Some(ReviewRow {
            generation: snapshot.generation,
            standing: snapshot.standing(&item),
            interfaces: marks.on(snapshot, &item),
            findings: findings.about(&net.members, &item.project),
            item: Named {
                item,
                name: net.net.name,
            },
            members: net.members,
        })
    });
    own_nets.collect()
}

/// The standing of every net and part of the selected projects' own boards, for the groups of the panel
pub(super) fn standings(on: &Selection) -> Vec<Standing> {
    let nets = on.nets().into_iter().filter_map(|net| {
        let (snapshot, item) = own_member(on, &net)?;
        Some(snapshot.standing(&item))
    });
    let parts = on.parts().into_iter().filter_map(|part| {
        let snapshot = own(on, &part.part.item)?;
        Some(snapshot.standing(&part.part.item))
    });
    nets.chain(parts).collect()
}

/// The snapshot of the project whose own board `item` is on
fn own<'a>(on: &'a Selection, item: &ItemRef) -> Option<&'a Snapshot> {
    let mut projects = on.projects.iter();
    let selected = projects.find(|p| p.snapshot.project == item.project)?;
    let snapshot: &Snapshot = &selected.snapshot;
    snapshot
        .is_own(snapshot.board_of(item)?)
        .then_some(snapshot)
}

/// The member of a net that has the verdict: the first on a project's own board
fn own_member<'a>(on: &'a Selection, net: &NetRow) -> Option<(&'a Snapshot, ItemRef)> {
    let mut members = net.members.iter();
    members.find_map(|m| Some((own(on, m)?, m.clone())))
}

/// The findings about nets
struct NetFindings {
    rows: Vec<FindingRow>,
    /// Into `rows`, by the net each is about
    by_net: BTreeMap<ItemRef, Vec<usize>>,
    not_checked: BTreeSet<ProjectName>,
}

impl NetFindings {
    fn of(on: &Selection) -> NetFindings {
        let groups = on.findings(&FindingFilter::default(), GroupBy::Severity);
        let rows: Vec<FindingRow> = groups.into_iter().flat_map(|g| g.findings).collect();
        let mut by_net: BTreeMap<ItemRef, Vec<usize>> = BTreeMap::new();
        for (at, row) in rows.iter().enumerate() {
            for subject in &row.subjects {
                if matches!(subject.item.item, Item::Net(_)) {
                    by_net.entry(subject.item.clone()).or_default().push(at);
                }
            }
        }
        let not_checked = on.not_checked().into_iter().map(|(project, _)| project);
        NetFindings {
            rows,
            by_net,
            not_checked: not_checked.collect(),
        }
    }

    /// The findings about a net with these members, each once
    fn about(&self, members: &[ItemRef], project: &ProjectName) -> Option<FindingCounts> {
        if self.not_checked.contains(project) {
            return None;
        }
        let about = members.iter().filter_map(|m| self.by_net.get(m)).flatten();
        let once: BTreeSet<usize> = about.copied().collect();
        Some(count(once.into_iter().map(|at| &self.rows[at])))
    }
}

/// A net or part with all a verdict on it needs
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct ItemQuery(pub(super) ItemRef);

/// The answer to [`ItemQuery`]
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ItemDetail {
    pub(super) what: What,
    pub(super) interfaces: Vec<InterfaceDetail>,
    /// What the checks found about it, also what only names it, the worst first; else why they could not run
    pub(super) findings: Result<Vec<Finding>, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum What {
    Net(Box<NetDetail>),
    Part(Box<PartDetail>),
    /// The design has the item no more
    Gone,
}

/// A finding, and whether it is left to a person
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Finding {
    pub(super) row: FindingRow,
    pub(super) is_to_judge: bool,
}

impl Query for ItemQuery {
    type Answer = ItemDetail;

    fn run(&self, on: &Selection) -> ItemDetail {
        let item = &self.0;
        let what = match item.item {
            Item::Net(_) => on.net(item).map(|net| What::Net(Box::new(net))),
            Item::Part(_) => on.part(item).map(|part| What::Part(Box::new(part))),
            _ => None,
        };
        let mut not_checked = on.not_checked().into_iter();
        let findings = match not_checked.find(|(project, _)| *project == item.project) {
            Some((_, error)) => Err(error.to_string()),
            None => Ok(findings(on, item)),
        };
        ItemDetail {
            what: what.unwrap_or(What::Gone),
            interfaces: own(on, item)
                .map(|snapshot| interface::details(snapshot, item))
                .unwrap_or_default(),
            findings,
        }
    }
}

fn findings(on: &Selection, item: &ItemRef) -> Vec<Finding> {
    let about = FindingFilter {
        item: Some(item.clone()),
        ..FindingFilter::default()
    };
    let groups = on.findings(&about, GroupBy::Severity);
    let rows = groups.into_iter().flat_map(|g| g.findings);
    let judged = rows.map(|row| Finding {
        is_to_judge: row.confidence == Confidence::Candidate,
        row,
    });
    judged.collect()
}
