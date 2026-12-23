//! Which boards a view is about.

use crate::session::{Session, ViewScope};
use better_erc::model::{BoardId, Subject};
use better_erc::workspace::{ProjectName, Scope};
use egui::{ComboBox, Response, Ui};

/// A scope in words
pub fn scope_name(scope: &Scope) -> String {
    match scope {
        Scope::Workspace => "All projects".to_owned(),
        Scope::Project(project) => format!("{project}, own boards"),
        Scope::System(project) => format!("{project} with linked boards"),
        Scope::Board(item) => format!("{}, board {}", item.project, item.board.name),
    }
}

/// The boards of a project with linked boards, each a scope; one board says nothing that the project does not
fn boards(session: &Session, project: &ProjectName) -> Vec<Scope> {
    let Some(snapshot) = session.workspace().snapshot(project) else {
        return Vec::new();
    };
    let boards = 0..snapshot.design.boards.len();
    let boards = boards.filter(|_| snapshot.design.boards.len() > 1);
    boards
        .filter_map(|i| snapshot.item(Subject::Board(BoardId::from_index(i))))
        .map(Scope::Board)
        .collect()
}

/// Picks a view's scope: one of its own, or the project of the tab in front, which it then follows
pub fn scope_picker(ui: &mut Ui, view: &mut ViewScope, session: &Session) -> Response {
    const FOLLOW: &str = "Project in front";
    let text = view
        .0
        .as_ref()
        .map_or_else(|| FOLLOW.to_owned(), scope_name);
    let combo = ComboBox::from_id_salt("scope").selected_text(text);
    let shown = combo.show_ui(ui, |ui| {
        let projects = session.workspace().projects();
        let mut scopes = vec![Scope::Workspace];
        for project in projects {
            scopes.push(Scope::Project(project.name.clone()));
            scopes.push(Scope::System(project.name.clone()));
            scopes.extend(boards(session, &project.name));
        }
        // A board, or a project that is closed now
        if let Some(own) = &view.0
            && !scopes.contains(own)
        {
            scopes.push(own.clone());
        }
        ui.selectable_value(&mut view.0, None, FOLLOW)
            .on_hover_text("The project whose tab is in front, with the boards linked to it");
        for scope in scopes {
            let name = scope_name(&scope);
            ui.selectable_value(&mut view.0, Some(scope), name);
        }
    });
    shown.response.on_hover_text("The boards this view shows")
}
