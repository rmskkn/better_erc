//! The panel of the MCU pins page (VIEW-49): the controllers with the number of their conflicts.

use super::query::{Controller, McuQuery, Mcus};
use crate::draw::{Filtered, Group, GroupCount, content};
use crate::session::{GroupFilter, Request, Session};
use better_erc::workspace::ProjectName;
use better_erc::workspace::query::Named;
use egui::Ui;
use serde::{Deserialize, Serialize};
use ve_theme::UiExt;
use ve_theme::icons::ph;

/// What the groups are called in the texts of the empty and loading states
const WHAT: &str = "controllers";
const NOT_CHECKED: &str = "the checks did not run";
const GONE: &str = "it is not on the boards in scope";

/// The controller whose pins the page shows
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct McuFilter(pub Named);

impl GroupFilter for McuFilter {
    fn label(&self) -> String {
        self.0.name.clone()
    }
}

/// A controller in the panel
#[derive(Clone, Debug, PartialEq)]
struct Entry {
    part: Named,
    /// Unknown when the checks did not run
    conflicts: GroupCount,
    help: String,
}

impl Entry {
    fn of(controller: &Controller, mcus: &Mcus) -> Entry {
        let conflicts = match controller.is_checked {
            true => GroupCount::Inside(controller.conflicts.len()),
            false => GroupCount::Unknown(why_not_checked(mcus, &controller.part.item.project)),
        };
        let value = controller.value.as_deref().unwrap_or("No value");
        Entry {
            part: controller.part.clone(),
            conflicts,
            help: format!(
                "{value}, {}. The number is that of its conflicts: findings that stop a pin from doing its job.",
                controller.part.item.project
            ),
        }
    }
}

fn why_not_checked(mcus: &Mcus, project: &ProjectName) -> String {
    let mut failed = mcus.not_checked.iter();
    let why = failed.find(|(p, _)| p == project);
    why.map_or_else(|| NOT_CHECKED.to_owned(), |(_, why)| why.clone())
}

/// The controllers in the order of the view, and the one the page is filtered by also when it is gone
fn entries(mcus: &Mcus, current: Option<&McuFilter>) -> Vec<Entry> {
    let controllers = mcus.controllers.iter();
    let mut entries: Vec<Entry> = controllers.map(|c| Entry::of(c, mcus)).collect();
    if let Some(McuFilter(part)) = current
        && entries.iter().all(|e| e.part.item != part.item)
    {
        entries.push(Entry {
            part: part.clone(),
            conflicts: GroupCount::Unknown(GONE.to_owned()),
            help: "The controller the page is filtered by".to_owned(),
        });
    }
    entries
}

/// Draws the page's panel
pub(crate) fn panel(ui: &mut Ui, session: &Session, out: &mut Vec<Request>) {
    let scope = session.focus().scope;
    let projects = session.workspace().projects();
    let filter = session.filters(&scope).mcu;
    let page = Filtered {
        scope: &scope,
        current: filter.as_ref(),
    };
    // The view asks the same, so the answer is worked out once
    let mcus = session.ask(&scope, &McuQuery);
    content(
        ui,
        (&projects, &scope),
        (WHAT, &mcus),
        out,
        |ui, mcus, out| show(ui, page, mcus, out),
    );
}

fn show(ui: &mut Ui, page: Filtered<'_, McuFilter>, mcus: &Mcus, out: &mut Vec<Request>) {
    let entries = entries(mcus, page.current);
    ui.muted_label("Controllers and their conflicts");
    if entries.is_empty() {
        ui.muted_label("The boards in scope have no fitted MCU, SoC or FPGA.");
        return;
    }
    let first = &entries[0].part.item.project;
    let has_several = entries.iter().any(|e| e.part.item.project != *first);
    let mut project = None;
    for entry in &entries {
        let of = &entry.part.item.project;
        // Two projects can both have a U1
        if has_several && project != Some(of) {
            let gap = ui.tokens().space.m;
            ui.add_space(gap);
            ui.muted_label(of.as_str());
            project = Some(of);
        }
        let group = Group {
            icon: ph::CPU.into(),
            // The filter as it is stored, so that its row shows as the current one whatever the name is now
            filter: match page.current {
                Some(current) if current.0.item == entry.part.item => current.clone(),
                _ => McuFilter(entry.part.clone()),
            },
            count: entry.conflicts.clone(),
            help: &entry.help,
        };
        page.row(ui, group, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Query;
    use better_erc::workspace::{OpenSpec, Scope, Workspace, WorkspaceOptions};
    use std::path::Path;
    use std::time::Duration;

    const PATIENCE: Duration = Duration::from_secs(60);
    const DESIGN: &str = "io-9_bootloader_outputs";

    fn mcus(design: &str) -> Mcus {
        let (workspace, _events) = Workspace::new(WorkspaceOptions {
            watch: false,
            ..WorkspaceOptions::default()
        });
        let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
        workspace.open(OpenSpec::new(
            sources.join(design).with_extension("kicad_sch"),
        ));
        assert!(workspace.wait_idle(PATIENCE));
        McuQuery.run(&workspace.select(&Scope::Workspace))
    }

    fn listed(entries: &[Entry]) -> Vec<(&str, &GroupCount)> {
        let entries = entries.iter();
        entries
            .map(|e| (e.part.name.as_str(), &e.conflicts))
            .collect()
    }

    #[test]
    fn each_controller_has_the_number_of_its_conflicts() {
        // The bootloader drives PA9 and PD1 of U1 and PA9 of U20 against their pulls
        let mcus = mcus(DESIGN);
        let counted = [
            ("U1", &GroupCount::Inside(2)),
            ("U8", &GroupCount::Inside(0)),
            ("U20", &GroupCount::Inside(1)),
        ];
        assert_eq!(listed(&entries(&mcus, None)), counted);
    }

    #[test]
    fn conflicts_are_not_known_without_the_checks() {
        let mut mcus = mcus(DESIGN);
        let project = mcus.controllers[0].part.item.project.clone();
        mcus.controllers.truncate(1);
        mcus.controllers[0].is_checked = false;
        let unknown = |why: &str| GroupCount::Unknown(why.to_owned());
        assert_eq!(entries(&mcus, None)[0].conflicts, unknown(NOT_CHECKED));
        mcus.not_checked = vec![(project, "a broken file".to_owned())];
        assert_eq!(entries(&mcus, None)[0].conflicts, unknown("a broken file"));
    }

    #[test]
    fn the_filters_controller_stays_when_it_is_gone() {
        let mut mcus = mcus(DESIGN);
        let gone = McuFilter(mcus.controllers.remove(1).part);
        let entries = entries(&mcus, Some(&gone));
        let last = listed(&entries)[2];
        assert_eq!(last, ("U8", &GroupCount::Unknown(GONE.to_owned())));
    }

    #[test]
    fn a_design_without_a_controller_lists_none() {
        assert!(entries(&mcus("draw-1_ground_direction"), None).is_empty());
    }
}
