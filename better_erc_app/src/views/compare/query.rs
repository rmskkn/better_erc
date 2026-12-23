//! What the view asks.

use crate::session::Query;
use better_erc::diff::revision::{DesignDiff, Revision, RevisionError, compare};
use better_erc::workspace::Selection;

/// What changed from an older revision to the project selected
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CompareQuery {
    pub old: Revision,
}

impl Query for CompareQuery {
    /// `None` when no project is selected; the first one is compared
    type Answer = Option<Result<DesignDiff, RevisionError>>;

    fn run(&self, on: &Selection) -> Self::Answer {
        let snapshot = &on.projects.first()?.snapshot;
        let main = snapshot.dir.join(&snapshot.main);
        Some(compare(&snapshot.design, &main, &self.old))
    }
}
