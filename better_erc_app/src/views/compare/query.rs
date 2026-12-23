//! What the view and the panel ask.

use super::rows::Changes;
use crate::session::{Query, Reply, Session};
use better_erc::diff::revision::{Revision, RevisionError, compare};
use better_erc::workspace::{ProjectName, Scope, Selection};

/// What changed from an older revision to the project selected
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CompareQuery {
    pub old: Revision,
}

impl Query for CompareQuery {
    /// `None` when no project is selected
    type Answer = Option<Result<Changes, RevisionError>>;

    fn run(&self, on: &Selection) -> Self::Answer {
        let snapshot = &on.projects.first()?.snapshot;
        let main = snapshot.dir.join(&snapshot.main);
        let diff = compare(&snapshot.design, &main, &self.old);
        Some(diff.map(|diff| Changes::new(&diff, on)))
    }
}

/// What changed in `project` since `old`, asked with the boards linked to it: a net's members on them light up too
pub(super) fn changes(
    session: &Session,
    project: &ProjectName,
    old: Revision,
) -> Reply<<CompareQuery as Query>::Answer> {
    session.ask(&Scope::System(project.clone()), &CompareQuery { old })
}
