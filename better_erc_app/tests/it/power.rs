//! The Power view on test schematics.

use crate::support::{app, copy, options, schematic, settle};
use better_erc_app::BetterErcApp;
use better_erc_app::session::Request;
use better_erc_app::views::PowerView;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_app::Layout;

/// Four sources, two converters, a load switch, a driven transistor and two backfeeds
const DESIGN: &str = "bkf-4_live_output";
const LINKED: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";

fn power_view() -> Layout {
    Layout::tabs_of(vec![Box::<PowerView>::default()])
}

fn power(design: &str) -> Harness<'static, BetterErcApp> {
    app(options(vec![schematic(design)], power_view))
}

/// The power state the only open project is shown in
fn state(h: &Harness<'static, BetterErcApp>) -> Option<String> {
    let projects = h.state().session().workspace().projects();
    projects[0].power_state.clone()
}

fn show_state(h: &mut Harness<'static, BetterErcApp>, state: &str) {
    let session = h.state().session();
    let project = session.workspace().projects()[0].name.clone();
    let state = Some(state.to_owned());
    session.apply(vec![Request::PowerState { project, state }]);
    settle(h);
}

fn selected(h: &Harness<'static, BetterErcApp>) -> Vec<String> {
    let focus = h.state().session().focus();
    focus.selection.iter().map(|i| i.to_string()).collect()
}

/// Clicks what is labelled with the one or with all of `parts`
fn click(h: &mut Harness<'static, BetterErcApp>, parts: &[&str]) {
    let parts: Vec<String> = parts.iter().map(|&p| p.to_owned()).collect();
    h.get_by(move |n| {
        let label = n.label().unwrap_or_default();
        match parts.as_slice() {
            [one] => label == *one,
            many => many.iter().all(|p| label.contains(p)),
        }
    })
    .click();
    settle(h);
}

#[test]
fn the_supplies_show_with_their_backfeeds() {
    let mut h = power(DESIGN);
    h.snapshot("view_power");
}

#[test]
fn what_a_state_switches_off_is_grey() {
    let mut h = power(DESIGN);
    show_state(&mut h, "J3 absent");
    h.snapshot("view_power_state");
}

#[test]
fn a_rail_crosses_linked_boards_at_its_pins() {
    let mut h = power(LINKED);
    h.snapshot("view_power_linked");
}

#[test]
fn forty_rails_stay_readable() {
    let mut h = power("test-4_forty_rails");
    h.snapshot("view_power_forty_rails");
}

#[test]
fn a_line_of_a_large_board_brings_its_rail_up_close() {
    let mut h = power("test-4_forty_rails");
    // The line comes before the node
    let line = h.get_all_by_label("+3V3_CORE").next();
    line.expect("a line of the rail").click();
    settle(&mut h);
    h.snapshot("view_power_close");
}

#[test]
fn unknown_supplies_are_dotted() {
    let mut h = power("bkf-11_vbus_on_rail");
    h.snapshot("view_power_unknown");
}

#[test]
fn a_node_and_a_line_select_the_rail() {
    let mut h = power(DESIGN);
    click(&mut h, &["U1 buck"]);
    assert_eq!(selected(&h).len(), 1);
    assert!(selected(&h)[0].ends_with("/U1"), "{:?}", selected(&h));
    let line = h
        .get_all_by_label("+3V3_SW")
        .next()
        .expect("a line of the rail");
    line.click();
    settle(&mut h);
    assert!(selected(&h)[0].ends_with("+3V3_SW"), "{:?}", selected(&h));
}

#[test]
fn a_line_under_the_pointer_lights_its_node() {
    let mut h = power("bkf-1_switched_domain");
    h.get_by_label("+3V3_C supply").hover();
    settle(&mut h);
    let hover = h.state().session().focus().hover;
    assert!(hover.iter().any(|i| i.to_string().ends_with("+3V3_C")));
    h.snapshot("view_power_hover");
}

#[test]
fn a_switch_opens_and_closes_again() {
    let mut h = power("bkf-1_switched_domain");
    click(&mut h, &["Switch in U3", "+3V3_A in"]);
    assert_eq!(state(&h).as_deref(), Some("+3V3_A off"));
    click(&mut h, &["Switch in U3", "+3V3_A in"]);
    assert_eq!(state(&h), None);
}

#[test]
fn a_switch_of_several_states_asks_which() {
    let mut h = power(DESIGN);
    click(&mut h, &["Switch in J3", "+3V3_IN in"]);
    assert_eq!(state(&h), None);
    h.snapshot("view_power_menu");
    click(&mut h, &["J3 absent"]);
    assert_eq!(state(&h).as_deref(), Some("J3 absent"));
    click(&mut h, &["Everything on"]);
    assert_eq!(state(&h), None);
}

#[test]
fn the_switch_of_a_line_asks_for_a_state() {
    let mut h = power("bkf-1_switched_domain");
    click(&mut h, &["+3V3_C supply"]);
    click(&mut h, &["+3V3_C off"]);
    assert_eq!(state(&h).as_deref(), Some("+3V3_C off"));
    click(&mut h, &["+3V3_C supply"]);
    assert_eq!(state(&h), None);
}

#[test]
fn a_rail_that_nothing_switches_says_so() {
    let mut h = power("rail-15_enable_levels");
    click(&mut h, &["Switch in U9", "/OUT9 in"]);
    assert_eq!(state(&h), None);
    let line = h.get_by_label("/OUT9 supply");
    assert!(line.accesskit_node().is_disabled());
}

#[test]
fn a_fold_opens_and_closes_a_node() {
    let mut h = power("bkf-1_switched_domain");
    click(&mut h, &["Fold U1 linear regulator"]);
    click(&mut h, &["Open U1 linear regulator"]);
    h.get_by_label("Fold U1 linear regulator");
}

#[test]
fn no_project_is_no_empty_diagram() {
    let h = app(options(Vec::new(), power_view));
    h.get_by_label("No project is open");
    assert!(h.query_by_label_contains("Power diagram").is_none());
}

#[test]
fn a_board_without_supplies_says_so() {
    let h = power("bom-10_values");
    h.get_by_label("No supplies");
}

/// The Power page with its panel
fn page(design: &str) -> Harness<'static, BetterErcApp> {
    let mut options = options(vec![schematic(design)], power_view);
    options.shell = options.shell.slot_panels(true, false);
    let mut h = app(options);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num4);
    settle(&mut h);
    h
}

/// The rail the page is filtered by
fn filtered(h: &Harness<'static, BetterErcApp>) -> Option<String> {
    let session = h.state().session();
    let filter = session.filters(&session.focus().scope).power;
    filter.map(|f| f.0.name)
}

#[test]
fn the_panel_lists_the_rails_with_voltage_and_state() {
    let mut h = page("bkf-1_switched_domain");
    // A USB socket, a regulator that always runs and two that the controller switches
    h.get_by_label("bkf-1_switched_domain: 4 of 4 on");
    for row in [
        "+3V3: 3.300 V, on",
        "+3V3_A: 3.300 V, on",
        "+3V3_C: 3.300 V, on",
        "+5V_USB: 5.000 V, on",
    ] {
        h.get_by_label(row);
    }
    h.snapshot("power_panel");
}

#[test]
fn a_rail_off_in_the_chosen_state_is_off_in_the_panel() {
    let mut h = page("bkf-1_switched_domain");
    show_state(&mut h, "+3V3_A off");
    h.get_by_label("bkf-1_switched_domain: 3 of 4 on");
    h.get_by_label("+3V3_A: 3.300 V, off");
    h.get_by_label("+3V3_C: 3.300 V, on");
}

#[test]
fn a_voltage_or_state_that_is_not_known_is_a_dash() {
    let mut h = page("bkf-11_vbus_on_rail");
    // Nothing brings the 12 V of U3, U6 and U8 in, so what these make is not known either
    h.get_by_label("bkf-11_vbus_on_rail: 13 of 19 on");
    h.get_by_label("/12V_3: 12.000 V, on or off not known");
    h.get_by_label("/VBUS_1: voltage not known, on");
    h.get_by_label("/VBUS_8: voltage not known, on or off not known");
    h.snapshot("power_panel_unknown");
}

#[test]
fn a_rail_of_the_panel_is_selected_and_let_go() {
    let mut h = page("bkf-1_switched_domain");
    click(&mut h, &["+3V3_C: 3.300 V, on"]);
    assert_eq!(filtered(&h).as_deref(), Some("+3V3_C"));
    assert_eq!(selected(&h).len(), 1);
    assert!(selected(&h)[0].ends_with("+3V3_C"), "{:?}", selected(&h));
    // The others stay
    h.get_by_label("+3V3_A: 3.300 V, on");
    h.snapshot("power_panel_rail");
    click(&mut h, &["+3V3_C: 3.300 V, on"]);
    assert_eq!(filtered(&h), None);
    assert!(selected(&h).is_empty(), "{:?}", selected(&h));
}

#[test]
fn a_rail_that_is_let_go_leaves_a_later_selection() {
    let mut h = page("bkf-1_switched_domain");
    click(&mut h, &["+3V3_C: 3.300 V, on"]);
    click(&mut h, &["U1 linear regulator"]);
    let part = selected(&h);
    assert!(part[0].ends_with("/U1"), "{part:?}");
    click(&mut h, &["+3V3_C: 3.300 V, on"]);
    assert_eq!(filtered(&h), None);
    assert_eq!(selected(&h), part);
}

#[test]
fn a_rail_of_linked_boards_is_one_row() {
    let mut h = page(LINKED);
    h.get_by_label("i2c-1_pull_ups_on_linked_board: 2 of 2 on");
    h.get_by_label("+5V: 5.000 V, on");
    click(&mut h, &["+3V3: 3.300 V, on"]);
    assert_eq!(filtered(&h).as_deref(), Some("+3V3 = sensor/+3V3"));
    assert_eq!(selected(&h).len(), 2, "{:?}", selected(&h));
}

#[test]
fn a_filter_whose_rail_is_gone_can_be_let_go() {
    let mut h = page("bkf-1_switched_domain");
    click(&mut h, &["+3V3_C: 3.300 V, on"]);
    let session = h.state().session().clone();
    let scope = session.focus().scope;
    let mut filter = session.filters(&scope).power.expect("the filter");
    let gone = filter.0.item.to_string().replace("+3V3_C", "+1V8");
    filter.0.item = gone.parse().expect("an item");
    filter.0.name = "+1V8".to_owned();
    session.apply(vec![Request::Filter(scope, filter.into())]);
    settle(&mut h);
    click(&mut h, &["+1V8: no such rail now"]);
    assert_eq!(filtered(&h), None);
    assert!(h.query_by_label("+1V8: no such rail now").is_none());
}

#[test]
fn the_panel_of_a_board_without_supplies_says_so() {
    let h = page("bom-10_values");
    h.get_by_label("No rails");
}

#[test]
fn a_state_of_the_project_file_leaves_switches_unknown() {
    let shelf = "[power_states.shelf]\noff = [\"+3V3_A\"]\n";
    let path = copy("bkf-1_switched_domain", "power-given", shelf);
    let mut h = app(options(vec![path], power_view));
    let switches = |h: &Harness<'static, BetterErcApp>| -> Vec<Option<String>> {
        let nodes = h.get_all_by_label_contains("Switch in ");
        nodes.map(|n| n.accesskit_node().value()).collect()
    };
    assert_eq!(switches(&h), vec![Some("closed".to_owned()); 3]);
    // The file does not say whether the plug is in, nor what the rails in front of the regulators carry
    show_state(&mut h, "shelf");
    assert_eq!(switches(&h), vec![Some("not known".to_owned()); 3]);
}
