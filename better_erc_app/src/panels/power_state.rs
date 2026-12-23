//! The top bar's picker of the power state each project is shown in, with the states a person names in the project
//! file.

mod edit;

use crate::session::{Query, Reply, Request, Session};
use better_erc::checks::project_file::power_states::PowerStateDef;
use better_erc::model::system::primary_name;
use better_erc::model::{NetId, natural_cmp};
use better_erc::workspace::query::PowerStateRow;
use better_erc::workspace::{ProjectInfo, ProjectName, Scope, Selection, Snapshot};
use edit::Draft;
use egui::{ComboBox, Ui};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ve_theme::{ActionButton, UiExt};

/// What the picker is called where the top bar folds it
pub(crate) const PICKER: &str = "Power state";
pub(crate) const PICKER_WIDTH: f32 = 180.0;

const EVERYTHING_ON: &str = "Everything on";
const NONE_KNOWN: &str =
    "Every rail is always on: no switch, no second source and no plug that could be out";

/// What the picker knows of a project
#[derive(Debug)]
struct ProjectStates {
    project: ProjectName,
    /// Everything on first
    states: Vec<PowerStateRow>,
    /// The states the project file gives
    given: BTreeMap<String, PowerStateDef>,
    /// The rails, by the names the project file knows them by
    rails: Vec<String>,
    /// The rails that a linked board names, with that board: the project file cannot state them
    foreign: BTreeMap<String, String>,
    /// Every net the project file can state
    nets: BTreeSet<String>,
}

/// Asks for the [`ProjectStates`] of each project
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct StatesQuery;

impl Query for StatesQuery {
    type Answer = Vec<ProjectStates>;

    fn run(&self, on: &Selection) -> Self::Answer {
        let snapshots = on.projects.iter().map(|s| &*s.snapshot);
        let mut out: Self::Answer = snapshots.map(ProjectStates::new).collect();
        for graph in on.power() {
            let Some(known) = out.iter_mut().find(|p| p.project == graph.project) else {
                continue;
            };
            for state in graph.states {
                if !known.states.iter().any(|s| s.name == state.name) {
                    known.states.push(state);
                }
            }
            for rail in graph.rails {
                let name = primary_name(&rail.net.name).to_owned();
                if !known.nets.contains(&name) {
                    let board = rail.net.item.board.name.clone();
                    known.foreign.insert(name.clone(), board);
                }
                if !known.rails.contains(&name) {
                    known.rails.push(name);
                }
            }
        }
        for known in &mut out {
            known.rails.sort_by(|a, b| natural_cmp(a, b));
        }
        out
    }
}

impl ProjectStates {
    /// Without its states and rails
    fn new(snapshot: &Snapshot) -> ProjectStates {
        let mut nets = BTreeSet::new();
        for circuit in &snapshot.circuits {
            for (i, net) in circuit.on().nets.iter().enumerate() {
                let first = circuit.members(NetId::from_index(i)).first();
                if first.is_some_and(|(board, _)| snapshot.is_own(*board)) {
                    nets.insert(primary_name(&net.name).to_owned());
                }
            }
        }
        let file = snapshot.project_file.as_ref();
        ProjectStates {
            project: snapshot.project.clone(),
            states: Vec::new(),
            given: file.map_or_else(BTreeMap::new, |f| f.config.power_states.clone()),
            rails: Vec::new(),
            foreign: BTreeMap::new(),
            nets,
        }
    }
}

/// The picker
#[derive(Debug, Default)]
pub(crate) struct PowerStates {
    last: Option<Arc<Vec<ProjectStates>>>,
    /// The state being written; `None` while its dialog is closed
    draft: Option<Draft>,
    /// How many times the dialog was opened
    openings: u64,
}

impl PowerStates {
    pub(crate) fn show(&mut self, ui: &mut Ui, session: &Session) {
        let projects = session.workspace().projects();
        let states: Reply<_> = session
            .ask(&Scope::Workspace, &StatesQuery)
            .or_last(&mut self.last);
        let mut out = Vec::new();
        let known = states.value.as_deref().map_or(&[][..], Vec::as_slice);
        if let Some(draft) = picker(ui, &projects, known, &mut out) {
            self.openings += 1;
            self.draft = Some(draft.opened(self.openings));
        }
        if let Some(draft) = self.draft.take() {
            // A project closed meanwhile takes the dialog with it
            let of = known.iter().find(|p| p.project == *draft.project());
            self.draft = of.and_then(|of| draft.show(ui.ctx(), (of, states.pending), &mut out));
        }
        session.apply(out);
    }
}

/// Draws the picker; the state a person wants to write, when they ask to
fn picker(
    ui: &mut Ui,
    projects: &[ProjectInfo],
    known: &[ProjectStates],
    out: &mut Vec<Request>,
) -> Option<Draft> {
    let mut draft = None;
    let is_loaded = projects.iter().any(|p| p.generation.is_some());
    ui.add_enabled_ui(is_loaded, |ui| {
        let combo = ComboBox::from_id_salt("power state")
            .width(PICKER_WIDTH - 2.0 * ui.spacing().item_spacing.x)
            .truncate()
            .selected_text(chosen(projects));
        let shown = combo.show_ui(ui, |ui| {
            for project in projects {
                let known = known.iter().find(|p| p.project == project.name);
                let asked = ui.push_id(&project.name, |ui| choices(ui, project, known, out));
                draft = draft.take().or(asked.inner);
            }
        });
        shown
            .response
            .on_hover_text("The power state every view shows: what is on, off or unknown in it")
            .on_disabled_hover_text("No project is loaded");
    });
    draft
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

fn choices(
    ui: &mut Ui,
    project: &ProjectInfo,
    known: Option<&ProjectStates>,
    out: &mut Vec<Request>,
) -> Option<Draft> {
    let mut draft = None;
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
    let others = known.and_then(|k| k.states.get(1..)).unwrap_or_default();
    for state in others {
        let is_chosen = project.power_state.as_deref() == Some(&state.name);
        let given = known.and_then(|k| Some((k, k.given.get(&state.name)?)));
        ui.horizontal(|ui| {
            let row = ui.selectable_label(is_chosen, &state.name);
            let row = row.on_hover_text(match given {
                Some((_, def)) => about_given(def),
                None => about(state),
            });
            if row.clicked() {
                pick(Some(&state.name));
            }
            let Some((known, def)) = given else {
                return;
            };
            let edit = ActionButton::new(
                format!("Edit {}…", state.name),
                "Changes or removes the state in the project file",
            );
            if ui.add(edit).clicked() {
                draft = Some(Draft::of(known, &state.name, def));
            }
        });
    }
    if others.is_empty() && project.generation.is_some() {
        ui.muted_label("No other state").on_hover_text(NONE_KNOWN);
    }
    let new = ActionButton::new(
        "New state…",
        "Names a state the schematic does not tell, such as sleep, in the project file",
    )
    .disabled_because(known.is_none().then_some("The project is not read yet"));
    if ui.add(new).clicked() {
        draft = known.map(Draft::new);
    }
    draft
}

/// What the project file says of a state
fn about_given(def: &PowerStateDef) -> String {
    let mut lines = vec!["Given by the project file".to_owned()];
    if !def.off.is_empty() {
        let off: Vec<&str> = def.off.iter().map(String::as_str).collect();
        lines.push(format!("Off: {}", off.join(", ")));
    }
    lines.extend(def.voltages.iter().map(|(net, v)| format!("{net} at {v}")));
    lines.push(edit::OTHERS_UNKNOWN.to_owned());
    lines.join("\n")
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
