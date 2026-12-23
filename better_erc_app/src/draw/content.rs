//! The states around a view's rows: nothing open, loading, failed, out of date.

use crate::session::{Reply, Request};
use better_erc::workspace::{LoadState, ProjectInfo, Scope};
use egui::Ui;
use std::sync::Arc;
use ve_theme::loading::SkeletonRows;
use ve_theme::props::notice;
use ve_theme::{EmptyAction, EmptyState, Tone};

/// The rows drawn in place of those that load
const SKELETON_ROWS: usize = 8;

const OPEN: &str = "open";
const RELOAD: &str = "reload";

/// Draws the answer of a query with `show`, or what stands in its place: `what` names the rows (`nets`). An answer
/// that is being worked out again stays, and so does the last good one of a project that no longer loads, with a line
/// that says so.
pub fn content<T>(
    ui: &mut Ui,
    (projects, scope): (&[ProjectInfo], &Scope),
    (what, reply): (&str, &Reply<T>),
    out: &mut Vec<Request>,
    show: impl FnOnce(&mut Ui, &Arc<T>, &mut Vec<Request>),
) {
    let about: Vec<&ProjectInfo> = projects
        .iter()
        .filter(|p| scope.project().is_none_or(|name| *name == p.name))
        .collect();
    if about.is_empty() {
        return nothing_open(ui, (scope, what), out);
    }
    // What the workspace has no boards of is shown by nothing below
    let has_boards = about.iter().any(|p| p.generation.is_some());
    if has_boards && let Some(value) = &reply.value {
        for project in &about {
            if project.state == LoadState::Failed {
                notice(ui, Tone::Crit, failed_line(project));
            }
        }
        if let Some(error) = &reply.error {
            notice(
                ui,
                Tone::Crit,
                format!("The {what} are out of date. {error}"),
            );
        }
        return show(ui, value, out);
    }
    if let Some(error) = &reply.error {
        let _nothing_to_click = EmptyState::new(format!("The {what} cannot be shown"))
            .text(error.as_str())
            .show(ui);
        return;
    }
    let failed = about.iter().find(|p| p.state == LoadState::Failed);
    let is_loading = about
        .iter()
        .any(|p| matches!(p.state, LoadState::Loading | LoadState::Checking));
    match failed {
        Some(project) if !is_loading && !has_boards => did_not_load(ui, project, out),
        _ => {
            ui.add(SkeletonRows::new(SKELETON_ROWS).waiting_for(format!("Loading the {what}")));
        }
    }
}

fn nothing_open(ui: &mut Ui, (scope, what): (&Scope, &str), out: &mut Vec<Request>) {
    let title = match scope.project() {
        Some(project) => format!("{project} is not open"),
        None => "No project is open".to_owned(),
    };
    let shown = EmptyState::new(title)
        .text(format!(
            "The {what} of a design show here. Open a KiCad project (.kicad_pro), or a netlist of Altium or OrCAD."
        ))
        .action(EmptyAction::new(
            OPEN,
            "Open…",
            "Open design files, each in a tab of its own",
        ))
        .show(ui);
    if shown.clicked.is_some() {
        out.push(Request::OpenFiles);
    }
}

fn did_not_load(ui: &mut Ui, project: &ProjectInfo, out: &mut Vec<Request>) {
    let shown = EmptyState::new(format!("{} did not load", project.name))
        .text(reason(project))
        .action(EmptyAction::new(
            RELOAD,
            "Reload",
            format!("Read {} again", project.path.display()),
        ))
        .show(ui);
    if shown.clicked.is_some() {
        out.push(Request::Reload(project.name.clone()));
    }
}

fn reason(project: &ProjectInfo) -> String {
    match &project.error {
        Some(error) => error.to_string(),
        None => "No reason is known.".to_owned(),
    }
}

/// The line over rows that do not have a project as it is now
fn failed_line(project: &ProjectInfo) -> String {
    let shown = match project.generation {
        Some(_) => "shown as it last loaded",
        None => "not shown",
    };
    format!(
        "{} did not load, {shown}: {}",
        project.name,
        reason(project)
    )
}
