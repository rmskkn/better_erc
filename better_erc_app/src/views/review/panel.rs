//! The panel of the Review page (VIEW-17): the items by their verdict, nets and parts together. The pattern is the
//! panel of the Parts page (`views/parts/panel.rs`).

use super::query::{ReviewRow, standings};
use crate::draw::{Filtered, Group, GroupCount, content};
use crate::session::{GroupFilter, Query, Request, Session};
use better_erc::review::{Standing, Verdict};
use better_erc::workspace::Selection;
use egui::Ui;
use serde::{Deserialize, Serialize};
use ve_theme::icons::ph;

/// What the groups are called in the texts of the empty and loading states
const WHAT: &str = "verdicts";

/// Which items the page shows
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReviewFilter {
    /// Still to review: never judged, or with a comment only
    Open,
    /// Judged, and changed since
    Changed,
    Approved,
    Rejected,
}

impl GroupFilter for ReviewFilter {
    fn label(&self) -> String {
        match self {
            ReviewFilter::Open => "To review",
            ReviewFilter::Changed => "Changed since",
            ReviewFilter::Approved => "Approved",
            ReviewFilter::Rejected => "Rejected",
        }
        .to_owned()
    }
}

impl ReviewFilter {
    /// Whether the page shows `row`. An item whose standing is not known is in no group.
    pub fn shows(&self, row: &ReviewRow) -> bool {
        ReviewFilter::of(&row.standing) == Some(*self)
    }

    /// The group of an item with this standing; `None` when it is not known
    pub(super) fn of(standing: &Standing) -> Option<ReviewFilter> {
        Some(match standing {
            Standing::Unknown(_) => return None,
            Standing::Open => ReviewFilter::Open,
            Standing::Changed(_) => ReviewFilter::Changed,
            Standing::Given(review) => match review.verdict {
                Verdict::Approved => ReviewFilter::Approved,
                Verdict::Rejected => ReviewFilter::Rejected,
                Verdict::Comment => ReviewFilter::Open,
            },
        })
    }
}

/// How many nets and parts each group has
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct GroupsQuery;

/// The groups of a scope
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Groups {
    open: usize,
    changed: usize,
    approved: usize,
    rejected: usize,
}

impl Query for GroupsQuery {
    /// Why the counts are not known, when a review file cannot be used
    type Answer = Result<Groups, String>;

    fn run(&self, on: &Selection) -> Result<Groups, String> {
        Groups::of(&standings(on))
    }
}

impl Groups {
    fn of(standings: &[Standing]) -> Result<Groups, String> {
        let mut groups = Groups::default();
        for standing in standings {
            if let Standing::Unknown(why) = standing {
                return Err(why.clone());
            }
            match ReviewFilter::of(standing) {
                Some(ReviewFilter::Open) => groups.open += 1,
                Some(ReviewFilter::Changed) => groups.changed += 1,
                Some(ReviewFilter::Approved) => groups.approved += 1,
                Some(ReviewFilter::Rejected) => groups.rejected += 1,
                None => {}
            }
        }
        Ok(groups)
    }
}

/// Draws the page's panel
pub(crate) fn panel(ui: &mut Ui, session: &Session, out: &mut Vec<Request>) {
    let scope = session.focus().scope;
    let projects = session.workspace().projects();
    let filter = session.filters(&scope).review;
    let page = Filtered {
        scope: &scope,
        current: filter.as_ref(),
    };
    let groups = session.ask(&scope, &GroupsQuery);
    content(
        ui,
        (&projects, &scope),
        (WHAT, &groups),
        out,
        |ui, groups, out| show(ui, page, groups, out),
    );
}

fn show(
    ui: &mut Ui,
    page: Filtered<'_, ReviewFilter>,
    groups: &Result<Groups, String>,
    out: &mut Vec<Request>,
) {
    let count = |of: fn(&Groups) -> usize| match groups {
        Ok(groups) => GroupCount::Known(of(groups)),
        Err(why) => GroupCount::Unknown(why.clone()),
    };
    let rows = [
        Group {
            icon: ph::CIRCLE_DASHED.into(),
            filter: ReviewFilter::Open,
            count: count(|g| g.open),
            help: "The nets and parts without a verdict, also those with a comment only",
        },
        Group {
            icon: ph::CLOCK_COUNTER_CLOCKWISE.into(),
            filter: ReviewFilter::Changed,
            count: count(|g| g.changed),
            help: "The nets and parts whose connections changed after their verdict: it no longer holds",
        },
        Group {
            icon: ph::SEAL_CHECK.into(),
            filter: ReviewFilter::Approved,
            count: count(|g| g.approved),
            help: "The nets and parts that are approved as they are now",
        },
        Group {
            icon: ph::X_CIRCLE.into(),
            filter: ReviewFilter::Rejected,
            count: count(|g| g.rejected),
            help: "The nets and parts that are rejected as they are now",
        },
    ];
    for group in rows {
        page.row(ui, group, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use better_erc::model::Time;
    use better_erc::review::Review;

    fn review(verdict: Verdict) -> Review {
        Review {
            item: "p:b/U1".parse().unwrap(),
            verdict,
            comment: None,
            audience: None,
            date: Time(0),
            connections: String::new(),
        }
    }

    #[test]
    fn a_comment_leaves_an_item_to_review() {
        let standings = [
            Standing::Open,
            Standing::Given(review(Verdict::Comment)),
            Standing::Given(review(Verdict::Approved)),
            Standing::Given(review(Verdict::Rejected)),
            Standing::Changed(review(Verdict::Approved)),
        ];
        let groups = Groups {
            open: 2,
            changed: 1,
            approved: 1,
            rejected: 1,
        };
        assert_eq!(Groups::of(&standings), Ok(groups));
    }

    #[test]
    fn one_unknown_standing_leaves_every_count_unknown() {
        let standings = [Standing::Open, Standing::Unknown("no file".to_owned())];
        assert_eq!(Groups::of(&standings), Err("no file".to_owned()));
        assert_eq!(Groups::of(&[]), Ok(Groups::default()));
    }
}
