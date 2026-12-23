//! The open projects: opened by path, kept for the next session.

use crate::support::{app, no_views, options, schematic, settle};
use better_erc::workspace::LoadState;
use better_erc_app::session::SavedProject;

const FIRST: &str = "i2c-10_non_equal_pull_ups";
const SECOND: &str = "i2c-11_device_off_on_live_bus";

#[test]
fn paths_open_as_projects_and_are_saved() {
    let h = app(options(vec![schematic(FIRST), schematic(SECOND)], no_views));
    let session = h.state().session();
    let projects = session.workspace().projects();
    assert_eq!(projects.len(), 2);
    assert!(projects.iter().all(|p| p.state == LoadState::Ready));

    let saved = session.saved();
    let text = serde_json::to_string(&saved).unwrap();
    assert_eq!(
        serde_json::from_str::<Vec<SavedProject>>(&text).unwrap(),
        saved
    );

    let mut next = app(options(Vec::new(), no_views));
    let session = next.state().session().clone();
    for project in saved.clone() {
        session.reopen(project);
    }
    settle(&mut next);
    assert_eq!(session.saved(), saved);
}

#[test]
fn a_project_that_is_open_opens_once() {
    let h = app(options(vec![schematic(FIRST), schematic(FIRST)], no_views));
    assert_eq!(h.state().session().workspace().projects().len(), 1);
}

#[test]
fn a_settings_file_opens_its_design_once() {
    let dir = std::env::temp_dir().join(format!("berc-app-settings-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let design = dir.join("board.kicad_sch");
    std::fs::copy(schematic(FIRST), &design).unwrap();
    let settings = dir.join("board.berc.toml");
    std::fs::write(&settings, "").unwrap();
    let h = app(options(vec![settings, design.clone()], no_views));
    let projects = h.state().session().workspace().projects();
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].path, design);
    assert_eq!(projects[0].state, LoadState::Ready);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_missing_file_stays_in_the_list() {
    let h = app(options(vec![schematic("no_such_design")], no_views));
    let session = h.state().session();
    assert_eq!(session.workspace().projects()[0].state, LoadState::Failed);
    assert_eq!(session.saved().len(), 1);
}

#[test]
fn a_closed_project_is_not_saved() {
    let h = app(options(vec![schematic(FIRST)], no_views));
    let session = h.state().session();
    let name = session.workspace().projects()[0].name.clone();
    session.close(&name);
    assert!(session.saved().is_empty());
}
