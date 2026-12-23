//! The panel of the Compare page (VIEW-50): the changes by kind. The pattern is the panel of the Parts page
//! (`views/parts/panel.rs`); the counts are those of the view's own query.

use super::query::changes;
use super::{WHAT, open_project, without_project};
use crate::draw::{Filtered, Group, GroupCount, content};
use crate::session::{GroupFilter, Request, Session};
use egui::Ui;
use serde::{Deserialize, Serialize};
use ve_theme::UiExt;
use ve_theme::icons::{Icon, ph};

const NO_REVISION: &str = "no revision to compare with is chosen";

/// Which changes the page shows
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompareFilter {
    Nets,
    Parts,
    /// The BOM lines
    Bom,
}

impl CompareFilter {
    /// Every kind in the order of the page
    pub(super) const ALL: [CompareFilter; 3] = [
        CompareFilter::Nets,
        CompareFilter::Parts,
        CompareFilter::Bom,
    ];

    pub(super) fn title(self) -> &'static str {
        match self {
            CompareFilter::Nets => "Nets",
            CompareFilter::Parts => "Parts",
            CompareFilter::Bom => "BOM lines",
        }
    }

    pub(super) fn help(self) -> &'static str {
        match self {
            CompareFilter::Nets => "The nets with other pins, another name or another net class",
            CompareFilter::Parts => "The parts that came, went, or have another field or flag",
            CompareFilter::Bom => "What is ordered in another number than before",
        }
    }

    fn icon(self) -> Icon {
        match self {
            CompareFilter::Nets => ph::GRAPH.into(),
            CompareFilter::Parts => ph::PUZZLE_PIECE.into(),
            CompareFilter::Bom => ph::LIST_BULLETS.into(),
        }
    }
}

impl GroupFilter for CompareFilter {
    fn label(&self) -> String {
        self.title().to_owned()
    }
}

/// Draws the page's panel
pub(crate) fn panel(ui: &mut Ui, session: &Session, out: &mut Vec<Request>) {
    let scope = session.focus().scope;
    let projects = session.workspace().projects();
    let filter = session.filters(&scope).compare;
    let page = Filtered {
        scope: &scope,
        current: filter.as_ref(),
    };
    let Some(project) = open_project(&scope, &projects) else {
        return without_project(ui, (&projects, &scope), out);
    };
    let Some(old) = session.compared_with(&scope) else {
        ui.muted_label("Choose on the page what the design is compared with.");
        return show(ui, page, |_| unknown(NO_REVISION), out);
    };
    let changes = changes(session, project, old);
    content(
        ui,
        (&projects, &scope),
        (WHAT, &changes),
        out,
        |ui, changes, out| {
            let count = |kind| match &**changes {
                Some(Ok(changes)) => GroupCount::Known(changes.count(kind)),
                Some(Err(why)) => unknown(why),
                None => unknown("no project is selected"),
            };
            show(ui, page, count, out);
        },
    );
}

fn unknown(why: impl ToString) -> GroupCount {
    GroupCount::Unknown(why.to_string())
}

fn show(
    ui: &mut Ui,
    page: Filtered<'_, CompareFilter>,
    count: impl Fn(CompareFilter) -> GroupCount,
    out: &mut Vec<Request>,
) {
    for kind in CompareFilter::ALL {
        let group = Group {
            icon: kind.icon(),
            filter: kind,
            count: count(kind),
            help: kind.help(),
        };
        page.row(ui, group, out);
    }
}
