//! The Nets view on a test schematic.

use crate::support::{app, copy, nets_view, no_views, options, schematic, settle};
use better_erc_app::BetterErcApp;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::path::PathBuf;

const DESIGN: &str = "i2c-11_device_off_on_live_bus";
/// Five nets: three rails and grounds, `+5V` among them with one pin, and two without a name
const FEW: &str = "wire-11_unnamed_nets";
/// The rails in a class that does not set every rule, so KiCad joins `Default` to it
const CLASSES: &str = r#"{"net_settings": {
    "classes": [{"name": "Default"}, {"name": "Power"}],
    "netclass_patterns": [{"netclass": "Power", "pattern": "+*"}]
}}"#;

fn nets() -> Harness<'static, BetterErcApp> {
    app(options(vec![schematic(DESIGN)], nets_view))
}

#[test]
fn nets_show_with_their_supply() {
    let mut h = nets();
    h.snapshot("nets");
}

#[test]
fn a_click_selects_the_net() {
    let mut h = nets();
    h.get_by_label("/A_SDA").click();
    settle(&mut h);
    let focus = h.state().session().focus();
    let selected: Vec<String> = focus.selection.iter().map(|i| i.to_string()).collect();
    assert_eq!(selected.len(), 1, "{selected:?}");
    assert!(selected[0].ends_with("A_SDA"), "{selected:?}");
}

#[test]
fn power_only_hides_the_signals() {
    let mut h = nets();
    h.get_by_label("Power only").click();
    settle(&mut h);
    assert!(h.query_by_label("/A_SDA").is_none());
    h.get_by_label("GND");
}

#[test]
fn nothing_open_is_no_empty_table() {
    let h = app(options(Vec::new(), nets_view));
    h.get_by_label("No project is open");
    let h = app(options(Vec::new(), no_views));
    assert!(h.query_by_label("No project is open").is_none());
}

#[test]
fn a_design_that_does_not_load_says_so() {
    let h = app(options(vec![schematic("no_such_design")], nets_view));
    h.get_by_label("no_such_design did not load");
}

/// The Nets page with its panel, the pages' panels shown
fn with_panel(path: PathBuf) -> Harness<'static, BetterErcApp> {
    let mut options = options(vec![path], nets_view);
    options.shell = options.shell.slot_panels(true, false);
    let mut h = app(options);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num3);
    settle(&mut h);
    h
}

/// Clicks a group of the panel
fn group(h: &mut Harness<'static, BetterErcApp>, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

#[test]
fn a_click_on_a_group_shows_its_nets() {
    for (label, shown) in [
        ("Rails and grounds", "3 of 5"),
        ("One pin", "1 of 5"),
        ("Unnamed", "2 of 5"),
        ("Class Default", "5 of 5"),
    ] {
        let mut h = with_panel(schematic(FEW));
        group(&mut h, label);
        assert!(h.query_by_label(shown).is_some(), "{label}: not {shown}");
    }
}

#[test]
fn the_panel_shows_the_groups_with_their_counts() {
    let mut h = with_panel(schematic(FEW));
    group(&mut h, "Unnamed");
    h.get_by_label("Net-(U1-FB)");
    assert!(h.query_by_label("GND").is_none());
    h.snapshot("nets_panel");
}

#[test]
fn a_second_click_on_a_group_shows_every_net() {
    let mut h = with_panel(schematic(FEW));
    group(&mut h, "One pin");
    h.get_by_label("1 of 5");
    group(&mut h, "One pin");
    h.get_by_label("5 of 5");
}

#[test]
fn the_classes_of_the_project_are_groups() {
    let path = copy(FEW, "nets_classes", "");
    std::fs::write(path.with_extension("kicad_pro"), CLASSES).unwrap();
    let mut h = with_panel(path);
    group(&mut h, "Class Power,Default");
    h.get_by_label("2 of 5");
    h.get_by_label("+3V3");
    group(&mut h, "Class Default");
    h.get_by_label("3 of 5");
}

#[test]
fn the_panel_has_no_groups_without_a_project() {
    let mut options = options(Vec::new(), nets_view);
    options.shell = options.shell.slot_panels(true, false);
    let mut h = app(options);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num3);
    settle(&mut h);
    assert!(h.query_by_label("One pin").is_none());
}
