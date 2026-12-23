//! The pages, the project tabs, the inspector and the power state picker on a test schematic.

use crate::support::{app, nets_view, options, schematic, settle};
use better_erc_app::BetterErcApp;
use better_erc_app::pages::Page;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::path::PathBuf;

const DESIGN: &str = "i2c-11_device_off_on_live_bus";
const OTHER: &str = "i2c-10_non_equal_pull_ups";

fn with_panels() -> Harness<'static, BetterErcApp> {
    with_projects(vec![schematic(DESIGN)])
}

/// The app with its panels, on the Nets page
fn with_projects(paths: Vec<PathBuf>) -> Harness<'static, BetterErcApp> {
    let mut options = options(paths, nets_view);
    options.shell = options.shell.slot_panels(true, true);
    let mut h = app(options);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num3);
    settle(&mut h);
    h
}

fn in_front(h: &Harness<'static, BetterErcApp>) -> String {
    let scope = h.state().session().focus().scope;
    scope.project().map(ToString::to_string).unwrap_or_default()
}

#[test]
fn a_page_shows_its_view() {
    let mut h = app({
        let mut options = options(vec![schematic(DESIGN)], nets_view);
        options.shell = options.shell.slot_panels(true, true);
        options
    });
    assert_eq!(h.state().shell().page(), Page::ALL[0].key());
    for page in Page::ALL {
        h.get_all_by_label(page.title()).next().unwrap().click();
        settle(&mut h);
        assert_eq!(h.state().shell().page(), page.key());
        assert!(!h.state().shell().is_page_empty(page.key()));
    }
}

#[test]
fn the_names_of_the_pages_show_in_place_of_the_panel() {
    let mut h = with_panels();
    let session = h.state().session().clone();
    let named = |h: &Harness<'static, BetterErcApp>| h.query_by_label("Page names").is_none();
    assert!(!named(&h));
    h.get_by_label("Page names").click();
    settle(&mut h);
    assert!(named(&h) && !session.shows_page_panel());
    h.snapshot("page_names");
    h.key_press_modifiers(Modifiers::COMMAND, Key::B);
    settle(&mut h);
    assert!(!named(&h) && session.shows_page_panel());
    // A page without a panel has nothing to stand beside the rail
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num7);
    settle(&mut h);
    assert!(named(&h) && session.shows_page_panel());
}

#[test]
fn the_views_show_the_project_in_front() {
    let mut h = with_projects(vec![schematic(DESIGN), schematic(OTHER)]);
    assert_eq!(in_front(&h), OTHER, "the one opened last");
    h.snapshot("project_tabs");
    // The long names leave room for one tab
    h.get_by_label_contains("1 more projects").click();
    settle(&mut h);
    h.get_by_label(DESIGN).click();
    settle(&mut h);
    assert_eq!(in_front(&h), DESIGN);
    h.get_by_label("/A_SDA");

    let session = h.state().session().clone();
    let name = session.workspace().projects()[0].name.clone();
    session.close(&name);
    settle(&mut h);
    assert_eq!(in_front(&h), OTHER, "the neighbour of a closed one");
}

#[test]
fn without_a_project_a_page_says_what_opens() {
    let h = with_projects(Vec::new());
    h.get_by_label("No project is open");
    h.get_by_label_contains(".kicad_pro");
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
