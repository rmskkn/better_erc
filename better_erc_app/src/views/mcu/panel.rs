//! The panel of the MCU pins page (VIEW-49): the controllers with the number of their conflicts.

use super::query::{Controller, McuQuery, Mcus};
use crate::draw::{Filtered, Group, GroupCount, content};
use crate::session::{GroupFilter, Request, Session};
use better_erc::workspace::query::Named;
use egui::Ui;
use serde::{Deserialize, Serialize};
use ve_theme::UiExt;
use ve_theme::icons::ph;

/// What the groups are called in the texts of the empty and loading states
const WHAT: &str = "controllers";
const GONE: &str = "it is not on the boards in scope";

/// The controller whose pins the page shows
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct McuFilter(pub Named);

impl GroupFilter for McuFilter {
    fn label(&self) -> String {
        self.0.name.clone()
    }
}

/// What the page says when the boards in scope no longer have the filter's controller
pub(super) fn gone(filter: &McuFilter) -> String {
    format!("{} is not on the boards in scope", filter.0.name)
}

/// A controller in the panel
#[derive(Clone, Debug, PartialEq)]
struct Entry {
    part: Named,
    /// Unknown when none was found and not every check could look for them
    conflicts: GroupCount,
    help: String,
}

impl Entry {
    fn of(controller: &Controller) -> Entry {
        let found = controller.conflicts.len();
        let (conflicts, more) = match &controller.not_known {
            None => (GroupCount::Inside(found), String::new()),
            Some(why) if found == 0 => (GroupCount::Unknown(why.clone()), String::new()),
            Some(why) => (
                GroupCount::Inside(found),
                format!(" There may be more: {why}."),
            ),
        };
        let value = controller.value.as_deref().unwrap_or("No value");
        Entry {
            part: controller.part.clone(),
            conflicts,
            help: format!(
                "{value}, {}. The number is that of its conflicts: findings that stop a pin from doing its job.{more}",
                controller.part.item.project
            ),
        }
    }
}

/// The controllers in the order of the view, and the one the page is filtered by also when it is gone
fn entries(mcus: &Mcus, current: Option<&McuFilter>) -> Vec<Entry> {
    let controllers = mcus.controllers.iter();
    let mut entries: Vec<Entry> = controllers.map(Entry::of).collect();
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
        for controller in &mut mcus.controllers {
            controller.not_known = Some("a broken file".to_owned());
        }
        let entries = entries(&mcus, None);
        assert_eq!(
            entries[1].conflicts,
            GroupCount::Unknown("a broken file".to_owned())
        );
        // What was found is not hidden
        assert_eq!(entries[0].conflicts, GroupCount::Inside(2));
        assert!(
            entries[0]
                .help
                .ends_with("There may be more: a broken file.")
        );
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
