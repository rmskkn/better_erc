//! The top bar's picker of the power state each project is shown in.

use crate::session::{Query, Reply, Request, Session};
use better_erc::workspace::query::PowerStateRow;
use better_erc::workspace::{ProjectInfo, ProjectName, Scope, Selection};
use egui::{ComboBox, Ui};
use std::sync::Arc;
use ve_theme::UiExt;

/// What the picker is called where the top bar folds it
pub(crate) const PICKER: &str = "Power state";
pub(crate) const PICKER_WIDTH: f32 = 180.0;

const EVERYTHING_ON: &str = "Everything on";
const NONE_KNOWN: &str =
    "Every rail is always on: no switch, no second source and no plug that could be out";

/// Each project with its power states, everything on first
type ProjectStates = Vec<(ProjectName, Vec<PowerStateRow>)>;

/// Asks for [`ProjectStates`]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct StatesQuery;

impl Query for StatesQuery {
    type Answer = ProjectStates;

    fn run(&self, on: &Selection) -> Self::Answer {
        let mut out: Self::Answer = Vec::new();
        for graph in on.power() {
            if out
                .last()
                .is_none_or(|(project, _)| *project != graph.project)
            {
                out.push((graph.project.clone(), Vec::new()));
            }
            let Some((_, states)) = out.last_mut() else {
                continue;
            };
            for state in graph.states {
                if !states.iter().any(|s| s.name == state.name) {
                    states.push(state);
                }
            }
        }
        out
    }
}

/// The picker
#[derive(Debug, Default)]
pub(crate) struct PowerStates {
    last: Option<Arc<ProjectStates>>,
}

impl PowerStates {
    pub(crate) fn show(&mut self, ui: &mut Ui, session: &Session) {
        let projects = session.workspace().projects();
        let states: Reply<_> = session
            .ask(&Scope::Workspace, &StatesQuery)
            .or_last(&mut self.last);
        let mut out = Vec::new();
        let known = states.value.as_deref().map_or(&[][..], Vec::as_slice);
        picker(ui, &projects, known, &mut out);
        session.apply(out);
    }
}

fn picker(
    ui: &mut Ui,
    projects: &[ProjectInfo],
    known: &[(ProjectName, Vec<PowerStateRow>)],
    out: &mut Vec<Request>,
) {
    let is_loaded = projects.iter().any(|p| p.generation.is_some());
    ui.add_enabled_ui(is_loaded, |ui| {
        let combo = ComboBox::from_id_salt("power state")
            .width(PICKER_WIDTH - 2.0 * ui.spacing().item_spacing.x)
            .truncate()
            .selected_text(chosen(projects));
        let shown = combo.show_ui(ui, |ui| {
            for project in projects {
                let states = known.iter().find(|(name, _)| *name == project.name);
                let states = states.map_or(&[][..], |(_, s)| s.as_slice());
                ui.push_id(&project.name, |ui| choices(ui, project, states, out));
            }
        });
        shown
            .response
            .on_hover_text("The power state every view shows: what is on, off or unknown in it")
            .on_disabled_hover_text("No project is loaded");
    });
}

/// The picker's text: the state of the one project that is not all on, or how many there are
fn chosen(projects: &[ProjectInfo]) -> String {
    let mut switched = projects.iter().filter_map(|p| p.power_state.as_deref());
    match (switched.next(), switched.count()) {
        (None, _) => EVERYTHING_ON.to_owned(),
        (Some(state), 0) => state.to_owned(),
        (Some(_), more) => format!("{} projects switched", more + 1),
    }
}

fn choices(ui: &mut Ui, project: &ProjectInfo, states: &[PowerStateRow], out: &mut Vec<Request>) {
    ui.muted_label(project.name.as_str())
        .on_hover_text(project.path.display().to_string());
    let mut pick = |state: Option<&str>| {
        out.push(Request::PowerState {
            project: project.name.clone(),
            state: state.map(str::to_owned),
        });
    };
    let all_on = ui
        .selectable_label(project.power_state.is_none(), EVERYTHING_ON)
        .on_hover_text("Every source plugged in, every switch on");
    if all_on.clicked() {
        pick(None);
    }
    let others = states.get(1..).unwrap_or_default();
    for state in others {
        let is_chosen = project.power_state.as_deref() == Some(&state.name);
        let row = ui
            .selectable_label(is_chosen, &state.name)
            .on_hover_text(about(state));
        if row.clicked() {
            pick(Some(&state.name));
        }
    }
    if others.is_empty() && project.generation.is_some() {
        ui.muted_label("No other state").on_hover_text(NONE_KNOWN);
    }
}

/// What sets a state apart from everything on
fn about(state: &PowerStateRow) -> String {
    let parts = [
        ("Switched off", &state.switched_off),
        ("Absent", &state.absent),
        ("May be off", &state.unclear),
    ];
    let lines = parts.iter().filter(|(_, items)| !items.is_empty());
    let lines = lines.map(|(what, items)| {
        let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
        format!("{what}: {}", names.join(", "))
    });
    lines.collect::<Vec<_>>().join("\n")
}
