//! The workspace panel, the inspector and the power state picker on a test schematic.

use crate::support::{app, nets_view, options, schematic, settle};
use better_erc::workspace::Scope;
use better_erc_app::BetterErcApp;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

const DESIGN: &str = "i2c-11_device_off_on_live_bus";

fn with_panels() -> Harness<'static, BetterErcApp> {
    let mut options = options(vec![schematic(DESIGN)], nets_view);
    options.shell = options.shell.slot_panels(true, true);
    app(options)
}

#[test]
fn a_selected_net_shows_in_the_inspector() {
    let mut h = with_panels();
    h.get_by_label("Nothing is selected");
    h.get_by_label("/A_SDA").click();
    settle(&mut h);
    h.get_by_label("Pins (5)");
    h.snapshot("panels");
}

#[test]
fn a_project_picked_is_the_scope_of_the_views() {
    let mut h = with_panels();
    h.get_by_label(DESIGN).click();
    settle(&mut h);
    let session = h.state().session().clone();
    let project = session.workspace().projects()[0].name.clone();
    assert_eq!(session.focus().scope, Scope::System(project));
}

#[test]
fn a_power_state_applies_to_the_views() {
    let mut h = with_panels();
    let session = h.state().session().clone();
    let project = session.workspace().projects()[0].name.clone();
    let snapshot = session.workspace().snapshot(&project).unwrap();
    let state = snapshot.power_states()[1].to_owned();
    h.get_by_value("Everything on").click();
    settle(&mut h);
    h.get_by_label(&state).click();
    settle(&mut h);
    assert_eq!(session.workspace().power_state(&project), Some(state));
    assert!(h.query_all_by_label("supply off").count() > 0);
    h.snapshot("power_state");
}
