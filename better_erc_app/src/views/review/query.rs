//! What the view asks.

use crate::session::Query;
use better_erc::review::Standing;
use better_erc::workspace::query::Named;
use better_erc::workspace::{ItemRef, Selection};

/// The nets or the parts of the selected boards with their verdicts
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ReviewQuery {
    pub what: Reviewed,
}

/// What is reviewed one by one
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reviewed {
    Nets,
    Parts,
}

/// A net or a part to review
#[derive(Clone, Debug, PartialEq)]
pub struct ReviewRow {
    /// The item to give a verdict on, with the name to show
    pub item: Named,
    pub standing: Standing,
}

impl Query for ReviewQuery {
    type Answer = Vec<ReviewRow>;

    /// In the order of the Nets and Parts pages. Only what is on a project's own boards: a linked board has a review
    /// of its own.
    fn run(&self, on: &Selection) -> Vec<ReviewRow> {
        let own = |item: &ItemRef| {
            let of_project =
                |p: &&better_erc::workspace::query::Selected| p.snapshot.project == item.project;
            let snapshot = &on.projects.iter().find(of_project)?.snapshot;
            let board = snapshot.board_of(item)?;
            snapshot
                .is_own(board)
                .then(|| (item.clone(), snapshot.standing(item)))
        };
        let row = |name: String, members: &[ItemRef]| {
            let (item, standing) = members.iter().find_map(own)?;
            Some(ReviewRow {
                item: Named { item, name },
                standing,
            })
        };
        match self.what {
            Reviewed::Nets => {
                let nets = on.nets().into_iter();
                nets.filter_map(|n| row(n.net.name, &n.members)).collect()
            }
            Reviewed::Parts => {
                let parts = on.parts().into_iter();
                parts
                    .filter_map(|p| row(p.part.name, &[p.part.item]))
                    .collect()
            }
        }
    }
}
