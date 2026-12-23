//! The left panel: the open projects with their boards and links. What is picked here is the scope of every view that
//! has none of its own.

use super::{count, counts_in_words, worst};
use crate::draw;
use crate::session::{Focus, Query, Reply, Request, Session};
use better_erc::model::{BoardId, Subject};
use better_erc::workspace::query::{FindingCounts, Named};
use better_erc::workspace::{
    FindingFilter, GroupBy, ItemRef, LoadState, ProjectInfo, ProjectName, Scope, Selection,
};
use egui::{Response, Sense, Ui, vec2};
use std::sync::Arc;
use ve_dash::{Status, StatusLight, Theme};
use ve_theme::{ActionButton, EmptyAction, EmptyState, UiExt};

const LIGHT: f32 = 8.0;
const LIGHT_ROOM: f32 = 16.0;

/// The boards and links of every project
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct TreeQuery;

/// A loaded project
#[derive(Debug)]
struct TreeProject {
    name: ProjectName,
    boards: Vec<TreeBoard>,
    /// The connectors that are plugged into each other: the host's and the far board's
    links: Vec<(Named, Named)>,
    /// The findings; why there are none when the checks could not run
    findings: Result<FindingCounts, String>,
}

#[derive(Debug)]
struct TreeBoard {
    item: ItemRef,
    name: String,
    /// The project's own, not one linked to it
    is_own: bool,
    parts: usize,
    nets: usize,
}

impl Query for TreeQuery {
    type Answer = Vec<TreeProject>;

    fn run(&self, on: &Selection) -> Vec<TreeProject> {
        let project = |selected: &better_erc::workspace::query::Selected| {
            let alone = Selection {
                scope: Scope::System(selected.snapshot.project.clone()),
                projects: vec![selected.clone()],
            };
            let snapshot = &selected.snapshot;
            let boards = snapshot.design.boards.iter().enumerate();
            let boards = boards.filter_map(|(i, board)| {
                Some(TreeBoard {
                    item: snapshot.item(Subject::Board(BoardId::from_index(i)))?,
                    name: board.name.clone(),
                    is_own: i < snapshot.own_boards,
                    parts: board.parts.len(),
                    nets: board.nets.len(),
                })
            });
            let groups = alone.findings(&FindingFilter::default(), GroupBy::Check);
            TreeProject {
                name: snapshot.project.clone(),
                boards: boards.collect(),
                links: alone
                    .links()
                    .into_iter()
                    .map(|l| (l.host.part, l.far.part))
                    .collect(),
                findings: match &snapshot.run {
                    Ok(_) => Ok(count(groups.iter().flat_map(|g| &g.findings))),
                    Err(e) => Err(e.to_string()),
                },
            }
        };
        on.projects.iter().map(project).collect()
    }
}

/// The left panel
#[derive(Debug, Default)]
pub(crate) struct WorkspacePanel;

impl WorkspacePanel {
    pub(crate) fn show(&self, ui: &mut Ui, session: &Session) {
        let projects = session.workspace().projects();
        let tree = session.ask(&Scope::Workspace, &TreeQuery);
        let mut out = Vec::new();
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                show_tree(ui, &session.focus(), &projects, &tree, &mut out);
            });
        session.apply(out);
    }
}

fn show_tree(
    ui: &mut Ui,
    focus: &Focus,
    projects: &[ProjectInfo],
    tree: &Reply<Vec<TreeProject>>,
    out: &mut Vec<Request>,
) {
    if projects.is_empty() {
        let open = EmptyAction::new("open", "Open…", "Open design files, each as a project");
        let shown = EmptyState::new("No projects")
            .text("Each design you open is a project here.")
            .action(open)
            .show(ui);
        if shown.clicked.is_some() {
            out.push(Request::OpenFiles);
        }
        return;
    }
    scope_row(ui, focus, "All projects", &Scope::Workspace, out)
        .on_hover_text("The views show the boards of every project");
    let loaded: Option<&Arc<Vec<TreeProject>>> = tree.value.as_ref();
    for project in projects {
        let known = loaded.and_then(|t| t.iter().find(|p| p.name == project.name));
        ui.push_id(&project.name, |ui| {
            project_row(ui, focus, project, known, out);
            if let Some(known) = known {
                ui.indent("boards", |ui| boards(ui, focus, known, out));
            }
        });
    }
}

/// The light of a project and what it means
fn state(project: &ProjectInfo, known: Option<&TreeProject>) -> (Status, String) {
    match (project.state, known.map(|k| &k.findings)) {
        (LoadState::Loading, _) => (Status::Info, "loading".to_owned()),
        (LoadState::Checking, _) => (Status::Info, "checking".to_owned()),
        (LoadState::Failed, _) => (Status::Crit, "did not load".to_owned()),
        (LoadState::Ready, None) => (Status::Info, "counting".to_owned()),
        (LoadState::Ready, Some(Ok(counts))) => (worst(counts), counts_in_words(counts)),
        (LoadState::Ready, Some(Err(_))) => (Status::Warn, "not checked".to_owned()),
    }
}

fn project_row(
    ui: &mut Ui,
    focus: &Focus,
    project: &ProjectInfo,
    known: Option<&TreeProject>,
    out: &mut Vec<Request>,
) {
    let (light, words) = state(project, known);
    let why = match (&project.error, known.map(|k| &k.findings)) {
        (Some(error), _) => Some(error.to_string()),
        (None, Some(Err(why))) => Some(why.clone()),
        _ => None,
    };
    let response = ui
        .horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(LIGHT_ROOM, LIGHT_ROOM), Sense::hover());
            let theme = Theme::from_tokens(&ui.tokens());
            StatusLight::dot_only(light)
                .diameter(LIGHT)
                .theme(theme)
                .paint_at(ui.painter(), rect.center());
            let scope = Scope::System(project.name.clone());
            scope_row(ui, focus, project.name.as_str(), &scope, out)
        })
        .inner;
    response.context_menu(|ui| {
        let reload = ActionButton::new("Reload", "Read the project's files again");
        if ui.add(reload).clicked() {
            out.push(Request::Reload(project.name.clone()));
            ui.close();
        }
        let close = ActionButton::new("Close", "Take the project out of the app; its files stay");
        if ui.add(close).clicked() {
            out.push(Request::Close(project.name.clone()));
            ui.close();
        }
    });
    response.on_hover_ui(|ui| {
        ui.label(project.path.display().to_string());
        ui.muted_label(&words);
        if let Some(why) = &why {
            ui.label(why);
        }
        ui.muted_label("Click: the views show this project with the boards linked to it.");
    });
    ui.indent("state", |ui| ui.muted_label(words));
}

fn boards(ui: &mut Ui, focus: &Focus, project: &TreeProject, out: &mut Vec<Request>) {
    // One board says nothing that the project does not
    if project.boards.len() > 1 {
        for board in &project.boards {
            let text = match board.is_own {
                true => board.name.clone(),
                false => format!("{} (linked)", board.name),
            };
            let scope = Scope::Board(board.item.clone());
            let about = format!(
                "{} parts, {} nets. Click: the views show this board.",
                board.parts, board.nets
            );
            scope_row(ui, focus, &text, &scope, out).on_hover_text(about);
        }
    }
    for (i, (host, far)) in project.links.iter().enumerate() {
        ui.push_id(("link", i), |ui| {
            ui.horizontal(|ui| {
                draw::name(ui, focus, host, &[], out);
                ui.muted_label("↔").on_hover_text("Plugged into each other");
                draw::name(ui, focus, far, &[], out);
            });
        });
    }
}

/// A row that sets the scope the views follow
fn scope_row(
    ui: &mut Ui,
    focus: &Focus,
    text: &str,
    scope: &Scope,
    out: &mut Vec<Request>,
) -> Response {
    let response = ui.selectable_label(focus.scope == *scope, text);
    if response.clicked() {
        out.push(Request::Scope(scope.clone()));
    }
    response
}
