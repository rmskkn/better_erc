//! Which boards a view is about.

use crate::session::ViewScope;
use better_erc::workspace::{ProjectInfo, Scope};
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

/// Picks a view's scope: one of its own, or `shared`, the workspace panel's, which it then follows
pub fn scope_picker(
    ui: &mut Ui,
    view: &mut ViewScope,
    shared: &Scope,
    projects: &[ProjectInfo],
) -> Response {
    let follows = format!("Follow: {}", scope_name(shared));
    let text = match &view.0 {
        None => follows.clone(),
        Some(scope) => scope_name(scope),
    };
    let mut scopes = vec![Scope::Workspace];
    for project in projects {
        scopes.push(Scope::Project(project.name.clone()));
        scopes.push(Scope::System(project.name.clone()));
    }
    // A board, or a project that is closed now
    if let Some(own) = &view.0
        && !scopes.contains(own)
    {
        scopes.push(own.clone());
    }
    let combo = ComboBox::from_id_salt("scope").selected_text(text);
    let shown = combo.show_ui(ui, |ui| {
        ui.selectable_value(&mut view.0, None, follows)
            .on_hover_text("What the workspace panel has selected");
        for scope in scopes {
            let name = scope_name(&scope);
            ui.selectable_value(&mut view.0, Some(scope), name);
        }
    });
    shown.response.on_hover_text("The boards this view shows")
}
