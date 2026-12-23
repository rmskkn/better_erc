//! The Nets view on a test schematic.

use crate::support::{app, nets_view, no_views, options, schematic, settle};
use better_erc_app::BetterErcApp;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

const DESIGN: &str = "i2c-11_device_off_on_live_bus";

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
