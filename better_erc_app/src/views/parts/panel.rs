//! The panel of the Parts page: the parts by type, those with findings and those not fitted. This is the pattern of a
//! page's panel (`docs/app-views.md`): the filter, the query that counts its groups, and the drawing.

use super::query::rank;
use crate::draw::{Filtered, Group, GroupCount, content, part_icon};
use crate::session::{GroupFilter, Query, Request, Session};
use better_erc::model::PartClass;
use better_erc::workspace::Selection;
use better_erc::workspace::query::PartRow;
use egui::Ui;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ve_theme::UiExt;
use ve_theme::icons::ph;

/// What the groups are called in the texts of the empty and loading states
const WHAT: &str = "parts";
const NOT_CHECKED: &str = "the checks could not run on every open design";

/// Which parts the page shows
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PartsFilter {
    Type(PartClass),
    WithFindings,
    NotFitted,
}

impl GroupFilter for PartsFilter {
    fn label(&self) -> String {
        match self {
            PartsFilter::Type(class) => class.describe(),
            PartsFilter::WithFindings => "With findings".to_owned(),
            PartsFilter::NotFitted => "Not fitted".to_owned(),
        }
    }
}

impl PartsFilter {
    /// Whether the page shows `part`
    pub(super) fn shows(self, part: &PartRow) -> bool {
        match self {
            PartsFilter::Type(class) => part.kind == class,
            PartsFilter::WithFindings => part.findings.is_some_and(|f| rank(&f) != [0; 4]),
            PartsFilter::NotFitted => !part.fitted,
        }
    }
}

/// How many parts each group has
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct GroupsQuery;

/// The groups of a scope
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Groups {
    /// Only types a part has
    types: BTreeMap<PartClass, usize>,
    /// `None`: the checks of a design could not run
    with_findings: Option<usize>,
    not_fitted: usize,
}

impl Query for GroupsQuery {
    type Answer = Groups;

    fn run(&self, on: &Selection) -> Groups {
        Groups::of(&on.parts())
    }
}

impl Groups {
    fn of(parts: &[PartRow]) -> Groups {
        let mut types = BTreeMap::new();
        for part in parts {
            *types.entry(part.kind).or_default() += 1;
        }
        let count = |filter: PartsFilter| parts.iter().filter(|p| filter.shows(p)).count();
        let is_checked = parts.iter().all(|p| p.findings.is_some());
        Groups {
            types,
            with_findings: is_checked.then(|| count(PartsFilter::WithFindings)),
            not_fitted: count(PartsFilter::NotFitted),
        }
    }
}

/// Draws the page's panel
pub(crate) fn panel(ui: &mut Ui, session: &Session, out: &mut Vec<Request>) {
    let scope = session.focus().scope;
    let projects = session.workspace().projects();
    let filter = session.filters(&scope).parts;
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

fn show(ui: &mut Ui, page: Filtered<'_, PartsFilter>, groups: &Groups, out: &mut Vec<Request>) {
    let with_findings = Group {
        icon: ph::LIST_CHECKS.into(),
        filter: PartsFilter::WithFindings,
        count: match groups.with_findings {
            Some(count) => GroupCount::Known(count),
            None => GroupCount::Unknown(NOT_CHECKED.to_owned()),
        },
        help: "The parts the checks found something about",
    };
    page.row(ui, with_findings, out);
    let not_fitted = Group {
        icon: ph::PROHIBIT.into(),
        filter: PartsFilter::NotFitted,
        count: GroupCount::Known(groups.not_fitted),
        help: "The parts left out in the checked variant",
    };
    page.row(ui, not_fitted, out);
    let gap = ui.tokens().space.m;
    ui.add_space(gap);
    ui.muted_label("By type");
    for (class, count) in types(groups, page.current) {
        let group = Group {
            icon: part_icon(class).into(),
            filter: PartsFilter::Type(class),
            count: GroupCount::Known(count),
            help: "The parts of this type, as their symbols and values tell it",
        };
        page.row(ui, group, out);
    }
}

/// The types with a part, and the one the page is filtered by also when its last part is gone
fn types(groups: &Groups, current: Option<&PartsFilter>) -> BTreeMap<PartClass, usize> {
    let mut types = groups.types.clone();
    if let Some(PartsFilter::Type(class)) = current {
        types.entry(*class).or_default();
    }
    types
}
