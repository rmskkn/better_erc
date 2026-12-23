//! The Calculations view on test schematics.

use crate::support::{app, options, schematic, settle};
use better_erc_app::BetterErcApp;
use better_erc_app::views::CalcView;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::Layout;

/// Two resistors in series from a high voltage
const DIVIDER: &str = "pas-23_high_voltage_divider";
/// A shunt with a known drift and capacitors whose leakage nothing states
const NO_DATA: &str = "pas-17_stiff_capacitors";
const HEAD: &str = "Voltage dividers";

fn view() -> Layout {
    Layout::tabs_of(vec![Box::<CalcView>::default()])
}

fn calc() -> Harness<'static, BetterErcApp> {
    app(options(vec![schematic(DIVIDER)], view))
}

fn selection(h: &Harness<'static, BetterErcApp>) -> Vec<String> {
    let focus = h.state().session().focus();
    focus.selection.iter().map(|i| i.to_string()).collect()
}

#[test]
fn the_first_entry_shows_with_its_figures() {
    let mut h = calc();
    h.snapshot("calc");
}

#[test]
fn a_narrow_view_has_the_open_entry_below() {
    let mut h = calc();
    h.set_size(egui::vec2(620.0, 800.0));
    settle(&mut h);
    h.snapshot("calc_narrow");
}

/// Only the entries without a known figure are folded away, under what they lack
#[test]
fn entries_that_say_nothing_open_with_a_click() {
    let mut h = app(options(vec![schematic(NO_DATA)], view));
    h.set_size(egui::vec2(1300.0, 1200.0));
    settle(&mut h);
    let entry = "C2 leakage";
    assert!(h.query_by_label(entry).is_none());
    h.snapshot("calc_unknowns");
    h.get_by_label_contains("without a known figure").click();
    settle(&mut h);
    h.get_by_label(entry);
    h.get_by_label_contains("without a known figure").click();
    settle(&mut h);
    assert!(h.query_by_label(entry).is_none());
}

#[test]
fn a_click_on_a_part_selects_it() {
    let mut h = calc();
    h.get_all_by_label("R1").next().unwrap().click();
    settle(&mut h);
    let selected = selection(&h);
    assert_eq!(selected.len(), 1, "{selected:?}");
    assert!(selected[0].ends_with("/R1"), "{selected:?}");
}

#[test]
fn a_calculation_takes_what_a_person_gives() {
    let mut h = calc();
    h.get_by_label(HEAD).click();
    settle(&mut h);
    let field = h.get_all_by_role(Role::TextInput).last().unwrap();
    field.focus();
    h.run();
    h.get_all_by_role(Role::TextInput)
        .last()
        .unwrap()
        .type_text("high");
    h.run();
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    h.snapshot("calc_inputs");
}

#[test]
fn a_filter_without_a_match_offers_to_clear_it() {
    let mut h = calc();
    h.get_all_by_role(Role::TextInput).next().unwrap().focus();
    h.run();
    h.get_all_by_role(Role::TextInput)
        .next()
        .unwrap()
        .type_text("no such part");
    settle(&mut h);
    h.get_by_label("Clear the filter").click();
    settle(&mut h);
    h.get_by_label(HEAD);
}
