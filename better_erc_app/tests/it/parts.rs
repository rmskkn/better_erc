//! The Parts view on test schematics.

use crate::support::{app, options, schematic, settle};
use better_erc::model::PartClass;
use better_erc_app::BetterErcApp;
use better_erc_app::session::Request;
use better_erc_app::views::{PartsFilter, PartsView};
use egui::accesskit::Role;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::Layout;

/// Two sheets, order codes, a part left out, a switched rail and findings of every severity
const DESIGN: &str = "i2c-11_sensors_on_second_sheet/i2c-11_sensors_on_second_sheet";
const ALL: [&str; 12] = [
    "J1", "R1", "R2", "R3", "R4", "U1", "U2", "U3", "U4", "U5", "U6", "U7",
];
/// A host with a sensor board linked to it
const LINKED: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";

fn parts_view() -> Layout {
    Layout::tabs_of(vec![Box::<PartsView>::default()])
}

fn parts(design: &str) -> Harness<'static, BetterErcApp> {
    app(options(vec![schematic(design)], parts_view))
}

#[test]
fn parts_show_with_what_they_are() {
    parts(DESIGN).snapshot("parts");
}

#[test]
fn nothing_open_is_no_empty_table() {
    let h = app(options(Vec::new(), parts_view));
    h.get_by_label("No project is open");
}

#[test]
fn a_click_selects_the_part() {
    let mut h = parts(DESIGN);
    h.get_by_label("R2").click();
    settle(&mut h);
    let focus = h.state().session().focus();
    let selected: Vec<String> = focus.selection.iter().map(|i| i.to_string()).collect();
    assert_eq!(selected.len(), 1, "{selected:?}");
    assert!(selected[0].ends_with("/R2"), "{selected:?}");
}

/// The Parts page with its panel, the pages' panels shown
fn with_panel(design: &str) -> Harness<'static, BetterErcApp> {
    let mut options = options(vec![schematic(design)], parts_view);
    options.shell = options.shell.slot_panels(true, false);
    let mut h = app(options);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num2);
    settle(&mut h);
    h
}

/// The designators that show, from the top
fn shown(h: &Harness<'static, BetterErcApp>) -> Vec<String> {
    let mut rows: Vec<(f32, String)> = Vec::new();
    for name in ALL {
        if let Some(node) = h.query_by_label(name) {
            rows.push((node.rect().top(), name.to_owned()));
        }
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, name)| name).collect()
}

#[test]
fn a_column_title_orders_the_rows() {
    let mut h = parts(DESIGN);
    assert_eq!(shown(&h), ALL);
    h.get_by_label("Order by Part").click();
    settle(&mut h);
    assert_eq!(shown(&h)[0], "U7");
    h.get_by_label("Order by Order code").click();
    settle(&mut h);
    let rows = shown(&h);
    assert_eq!(rows[0], "R1");
    // It names no order code
    assert_eq!(rows[ALL.len() - 1], "R4");
    h.get_by_label("Order by Order code").click();
    settle(&mut h);
    assert_eq!(shown(&h)[ALL.len() - 1], "R4");
}

#[test]
fn with_findings_hides_the_parts_without() {
    let mut h = with_panel(DESIGN);
    h.get_by_label_contains("With findings").click();
    settle(&mut h);
    let rows = shown(&h);
    assert!(rows.contains(&"U5".to_owned()), "{rows:?}");
    assert!(h.query_by_label("none").is_none());
}

#[test]
fn not_fitted_shows_what_is_left_out() {
    let mut h = with_panel(DESIGN);
    h.get_by_label_contains("Not fitted").click();
    settle(&mut h);
    assert_eq!(shown(&h), ["U6"]);
    h.snapshot("parts_panel");
}

#[test]
fn a_second_click_on_a_group_shows_everything() {
    let mut h = with_panel(DESIGN);
    for left in [vec!["U6"], ALL.to_vec()] {
        h.get_all_by_label_contains("Not fitted")
            .next()
            .unwrap()
            .click();
        settle(&mut h);
        assert_eq!(shown(&h), left);
    }
}

#[test]
fn the_chip_of_the_view_clears_the_filter_of_the_page() {
    let mut h = with_panel(DESIGN);
    let session = h.state().session().clone();
    let scope = session.focus().scope;
    session.apply([Request::Filter(
        scope.clone(),
        PartsFilter::Type(PartClass::Resistor).into(),
    )]);
    settle(&mut h);
    assert_eq!(shown(&h), ["R1", "R2", "R3", "R4"]);
    h.get_by_label_contains("Clear the page's filter").click();
    settle(&mut h);
    assert_eq!(shown(&h), ALL);
    assert_eq!(session.filters(&scope).parts, None);
}

#[test]
fn a_filter_that_leaves_nothing_can_be_cleared() {
    let mut h = parts(DESIGN);
    h.get_by_role(Role::TextInput).click();
    h.run();
    h.get_by_role(Role::TextInput).type_text("TCA9535PWR");
    settle(&mut h);
    assert_eq!(shown(&h), ["U7"]);
    h.get_by_role(Role::TextInput).type_text("?");
    settle(&mut h);
    h.get_by_label("Clear the filters").click();
    settle(&mut h);
    assert_eq!(shown(&h), ALL);
}

#[test]
fn linked_boards_show_their_parts_beside() {
    parts(LINKED).snapshot("parts_linked");
}
