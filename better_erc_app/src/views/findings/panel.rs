//! The panel of the Findings page (VIEW-45): the findings by severity, check and sheet. Every count is made in
//! [`Groups::of`].

use super::order::SEVERITIES;
use super::query::{Findings, FindingsQuery, Row};
use super::sign;
use super::toolbar::plural;
use crate::draw::{Filtered, Group, GroupCount, content};
use crate::session::{GroupFilter, Query, Request, Session};
use better_erc::Severity;
use better_erc::model::natural_cmp;
use better_erc::workspace::query::Named;
use better_erc::workspace::{Item, ItemRef, Selection};
use egui::Ui;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ve_theme::icons::ph;
use ve_theme::props::notice;
use ve_theme::{Tone, UiExt};

/// What the groups are called in the texts of the empty and loading states
const WHAT: &str = "findings";

/// Which findings the page shows
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FindingsFilter {
    /// By the catalogue id (`I2C-1`)
    Check(String),
    Severity(Severity),
    /// Those about something on the sheet, by its path
    Sheet(Named),
}

impl GroupFilter for FindingsFilter {
    fn label(&self) -> String {
        match self {
            FindingsFilter::Check(id) => id.clone(),
            FindingsFilter::Severity(severity) => plural(*severity).to_owned(),
            FindingsFilter::Sheet(sheet) => format!("Sheet {}", sheet.name),
        }
    }
}

impl FindingsFilter {
    /// Whether the page shows `row`
    pub(super) fn shows(&self, row: &Row) -> bool {
        match self {
            FindingsFilter::Check(id) => row.found.check == *id,
            FindingsFilter::Severity(severity) => row.found.severity == *severity,
            FindingsFilter::Sheet(sheet) => row.sheets.contains(&sheet.item),
        }
    }
}

/// How many findings each group has
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct GroupsQuery;

/// The groups of a scope, without the waived findings, which the page hides at first, and without the consequences
/// that stand under their cause
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Groups {
    /// Only severities a finding has
    severities: BTreeMap<Severity, usize>,
    /// By id, only checks that found something
    checks: Vec<Check>,
    /// By path, only sheets with a finding
    sheets: Vec<(Named, usize)>,
    waived: usize,
    /// Of each project whose checks could not run, why nothing is known of it: no count is complete then
    not_known: Vec<String>,
}

/// The findings of a check
#[derive(Clone, Debug, PartialEq, Eq)]
struct Check {
    id: String,
    /// `None`: it found nothing
    title: Option<String>,
    worst: Severity,
    count: usize,
}

impl Query for GroupsQuery {
    type Answer = Groups;

    fn run(&self, on: &Selection) -> Groups {
        Groups::of(&FindingsQuery.run(on))
    }
}

impl Groups {
    fn of(findings: &Findings) -> Groups {
        let mut groups = Groups::default();
        let mut checks: BTreeMap<&str, Check> = BTreeMap::new();
        let mut sheets: BTreeMap<&ItemRef, usize> = BTreeMap::new();
        for row in &findings.rows {
            let found = &row.found;
            if found.waived {
                groups.waived += 1;
                continue;
            }
            // The page shows it under its cause
            if row.cause.is_some() {
                continue;
            }
            *groups.severities.entry(found.severity).or_default() += 1;
            let check = checks.entry(&found.check).or_insert_with(|| Check {
                id: found.check.clone(),
                title: Some(found.title.replace('`', "")),
                worst: found.severity,
                count: 0,
            });
            check.count += 1;
            check.worst = check.worst.min(found.severity);
            for sheet in &row.sheets {
                *sheets.entry(sheet).or_default() += 1;
            }
        }
        groups.checks = checks.into_values().collect();
        groups.checks.sort_by(|a, b| natural_cmp(&a.id, &b.id));
        let named = |(item, count): (&ItemRef, usize)| ((item.clone(), path(item)), count);
        let (items, counts): (Vec<_>, Vec<_>) = sheets.into_iter().map(named).unzip();
        groups.sheets = told_apart(items).into_iter().zip(counts).collect();
        groups
            .sheets
            .sort_by(|(a, _), (b, _)| natural_cmp(&a.name, &b.name));
        let not_known = findings.not_checked.iter().map(|p| {
            format!(
                "{} was not checked, so its findings are not known: {}",
                p.project, p.reason
            )
        });
        groups.not_known = not_known.collect();
        groups
    }

    /// `count` as a row shows it
    fn count(&self, count: usize) -> GroupCount {
        match self.not_known.is_empty() {
            true => GroupCount::Known(count),
            false => GroupCount::Unknown(self.not_known.join("\n")),
        }
    }

    /// The checks that found something, and the one the page is filtered by also when it has nothing left
    fn checks(&self, current: Option<&FindingsFilter>) -> Vec<Check> {
        let mut checks = self.checks.clone();
        if let Some(FindingsFilter::Check(id)) = current
            && checks.iter().all(|c| c.id != *id)
        {
            checks.push(Check {
                id: id.clone(),
                title: None,
                worst: Severity::Info,
                count: 0,
            });
            checks.sort_by(|a, b| natural_cmp(&a.id, &b.id));
        }
        checks
    }
}

/// The path of a sheet
fn path(sheet: &ItemRef) -> String {
    match &sheet.item {
        Item::Sheet(path) => path.name.clone(),
        _ => sheet.to_string(),
    }
}

/// The items with their names; one whose name another has too gets its board's before it, and its project's when that
/// does not tell them apart
pub(crate) fn told_apart(items: Vec<(ItemRef, String)>) -> Vec<Named> {
    let forms: Vec<[String; 3]> = items
        .iter()
        .map(|(item, name)| {
            let on_board = format!("{} {name}", item.board.name);
            let in_project = format!("{}: {on_board}", item.project);
            [name.clone(), on_board, in_project]
        })
        .collect();
    let is_only =
        |form: usize, name: &String| forms.iter().filter(|f| f[form] == *name).count() == 1;
    let name = |of: &[String; 3]| {
        let mut forms = of.iter().enumerate();
        let only = forms.find(|(form, name)| is_only(*form, name));
        only.map(|(_, name)| name.clone())
    };
    items
        .iter()
        .zip(&forms)
        .map(|((item, _), of)| Named {
            item: item.clone(),
            name: name(of).unwrap_or_else(|| item.to_string()),
        })
        .collect()
}

/// `groups` with the one the page is filtered by: it stays also when it has nothing left, and under the name the
/// filter has, which was made when other items were open
pub(crate) fn with_current(
    groups: &[(Named, usize)],
    current: Option<&Named>,
) -> Vec<(Named, usize)> {
    let mut groups = groups.to_vec();
    if let Some(current) = current {
        match groups.iter_mut().find(|(n, _)| n.item == current.item) {
            Some((named, _)) => *named = current.clone(),
            None => groups.push((current.clone(), 0)),
        }
        groups.sort_by(|(a, _), (b, _)| natural_cmp(&a.name, &b.name));
    }
    groups
}

/// Draws the page's panel
pub(crate) fn panel(ui: &mut Ui, session: &Session, out: &mut Vec<Request>) {
    let scope = session.focus().scope;
    let projects = session.workspace().projects();
    let filter = session.filters(&scope).findings;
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

fn show(ui: &mut Ui, page: Filtered<'_, FindingsFilter>, groups: &Groups, out: &mut Vec<Request>) {
    for why in &groups.not_known {
        notice(ui, Tone::Crit, why.as_str());
    }
    for severity in SEVERITIES {
        let help = sign::help(severity);
        let count = groups.severities.get(&severity).copied();
        let group = Group {
            icon: icon(severity).into(),
            filter: FindingsFilter::Severity(severity),
            count: groups.count(count.unwrap_or_default()),
            // The row's name is the severity
            help: help.split_once(": ").map_or(help, |(_, help)| help),
        };
        page.row(ui, group, out);
    }
    let gap = ui.tokens().space.m;
    let checks = groups.checks(page.current);
    if !checks.is_empty() {
        ui.add_space(gap);
        ui.muted_label("By check");
    }
    for check in checks {
        let group = Group {
            icon: icon(check.worst).into(),
            count: groups.count(check.count),
            filter: FindingsFilter::Check(check.id),
            help: check
                .title
                .as_deref()
                .unwrap_or("The findings of this check"),
        };
        page.row(ui, group, out);
    }
    let current = match page.current {
        Some(FindingsFilter::Sheet(sheet)) => Some(sheet),
        _ => None,
    };
    let sheets = with_current(&groups.sheets, current);
    if !sheets.is_empty() {
        ui.add_space(gap);
        ui.muted_label("By sheet");
    }
    for (sheet, count) in sheets {
        let group = Group {
            icon: ph::FILE.into(),
            filter: FindingsFilter::Sheet(sheet),
            count: groups.count(count),
            help: "The findings about something on this sheet; one about several sheets counts on each",
        };
        page.row(ui, group, out);
    }
    if groups.waived > 0 {
        let note = match groups.waived {
            1 => "1 waived finding is not counted".to_owned(),
            count => format!("{count} waived findings are not counted"),
        };
        ui.add_space(gap);
        ui.muted_label(note)
            .on_hover_text("The project file accepts them. \"All\" over the list shows them.");
    } else if groups.severities.is_empty() && groups.not_known.is_empty() {
        ui.add_space(gap);
        ui.muted_label("The checks that ran found nothing");
    }
}

/// The glyph of a severity
fn icon(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => ph::X_CIRCLE,
        Severity::Warning => ph::WARNING,
        Severity::Suggestion => ph::LIGHTBULB,
        Severity::Info => ph::INFO,
    }
}

/// What `query` answers for a test schematic
#[cfg(test)]
pub(crate) fn answer<Q: Query>(design: &str, query: &Q) -> Q::Answer {
    use better_erc::workspace::{OpenSpec, Scope, Workspace, WorkspaceOptions};
    /// Only a hang takes this long
    const PATIENCE: std::time::Duration = std::time::Duration::from_secs(60);

    let (workspace, _events) = Workspace::new(WorkspaceOptions {
        watch: false,
        ..WorkspaceOptions::default()
    });
    let sources = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let sources = sources.join("../test_schematics/sources");
    workspace.open(OpenSpec::new(sources.join(format!("{design}.kicad_sch"))));
    assert!(workspace.wait_idle(PATIENCE));
    query.run(&workspace.select(&Scope::Workspace))
}

#[cfg(test)]
mod tests {
    use super::super::query::NotChecked;
    use super::*;
    use better_erc::workspace::{Nth, ProjectName};

    fn findings(design: &str) -> Findings {
        answer(design, &FindingsQuery)
    }

    fn count(groups: &Groups, check: &str) -> Option<usize> {
        let check = groups.checks.iter().find(|c| c.id == check);
        check.map(|c| c.count)
    }

    #[test]
    fn findings_count_by_severity_check_and_sheet() {
        let groups = Groups::of(&findings("i2c-11_device_off_on_live_bus"));
        let severities = [
            (Severity::Error, 3),
            (Severity::Warning, 10),
            (Severity::Suggestion, 138),
        ];
        assert_eq!(groups.severities, BTreeMap::from(severities));
        for (check, expected) in [
            ("BOM-14", 1),
            ("DBG-18", 2),
            ("DEC-1", 3),
            ("I2C-5", 1),
            ("I2C-11", 1),
            ("IO-3", 1),
            ("TEST-4", 4),
        ] {
            assert_eq!(count(&groups, check), Some(expected), "{check}");
        }
        assert_eq!(groups.checks.iter().map(|c| c.count).sum::<usize>(), 151);
        // All four stand under the two DBG-18
        assert_eq!(count(&groups, "TEST-5"), None);
        let place = |id: &str| groups.checks.iter().position(|c| c.id == id);
        assert!(place("I2C-5") < place("I2C-11"), "numbers in their order");
        assert_eq!(groups.count(3), GroupCount::Known(3));
    }

    #[test]
    fn each_sheet_with_a_finding_is_a_group() {
        let design = "i2c-11_sensors_on_second_sheet/i2c-11_sensors_on_second_sheet";
        let groups = Groups::of(&findings(design));
        let names: Vec<&str> = groups.sheets.iter().map(|(s, _)| s.name.as_str()).collect();
        assert_eq!(names, ["/", "/Sensors/"]);
        assert!(groups.sheets.iter().all(|(_, count)| *count > 0));
        assert_eq!(count(&groups, "LIB-5"), Some(5));
    }

    #[test]
    fn a_waived_finding_is_not_counted() {
        let mut findings = findings("i2c-11_device_off_on_live_bus");
        for row in &mut findings.rows {
            row.found.waived = row.found.check == "I2C-11";
        }
        let groups = Groups::of(&findings);
        assert_eq!(groups.waived, 1);
        assert_eq!(groups.severities[&Severity::Error], 2);
        assert_eq!(count(&groups, "I2C-11"), None);
        let current = FindingsFilter::Check("I2C-11".to_owned());
        let checks = groups.checks(Some(&current));
        let kept = checks.iter().find(|c| c.id == "I2C-11");
        assert_eq!(kept.map(|c| c.count), Some(0));
    }

    #[test]
    fn no_count_is_known_when_a_project_is_not_checked() {
        let groups = Groups::of(&Findings {
            not_checked: vec![NotChecked {
                project: ProjectName::new("sensor").unwrap(),
                reason: "no such file".to_owned(),
            }],
            ..Findings::default()
        });
        let GroupCount::Unknown(why) = groups.count(0) else {
            panic!("a count of what was not checked");
        };
        assert!(why.starts_with("sensor was not checked"), "{why}");
        assert!(why.ends_with("no such file"), "{why}");
    }

    #[test]
    fn sheets_of_one_path_are_told_apart() {
        let sheet = |project: &str, board: &str, path: &str| {
            let item = ItemRef {
                project: ProjectName::new(project).unwrap(),
                board: Nth::first(board),
                item: Item::Sheet(Nth::first(path)),
            };
            (item, path.to_owned())
        };
        let named = told_apart(vec![
            sheet("a", "host", "/"),
            sheet("a", "sensor", "/"),
            sheet("b", "sensor", "/"),
            sheet("b", "sensor", "/ADC/"),
        ]);
        let names: Vec<&str> = named.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["host /", "a: sensor /", "b: sensor /", "/ADC/"]);
    }

    #[test]
    fn the_filter_keeps_its_group_and_name() {
        let named = |name: &str, shown: &str| Named {
            item: ItemRef {
                project: ProjectName::new("a").unwrap(),
                board: Nth::first("a"),
                item: Item::Sheet(Nth::first(name)),
            },
            name: shown.to_owned(),
        };
        let groups = [(named("/", "/"), 4)];
        let renamed = named("/", "host /");
        assert_eq!(with_current(&groups, Some(&renamed)), [(renamed, 4)]);
        let gone = named("/ADC/", "/ADC/");
        let kept = with_current(&groups, Some(&gone));
        assert_eq!(kept, [groups[0].clone(), (gone, 0)]);
    }
}
