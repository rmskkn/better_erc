//! The Buses view on test schematics.

use crate::support::{app, no_views, options, schematic, settle};
use better_erc_app::BetterErcApp;
use better_erc_app::views::BusesView;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::Layout;

/// A multiplexer with three buses behind it, two of them with a device at 0x40
const CHANNELS: &str = "i2c-15_switch_channels";
/// Buses in trees of their own: two devices at 0x40, one that may have any of four addresses, a translator
const ADDRESSES: &str = "i2c-5_address_collision";
/// The same address on a board and on the one plugged into it
const LINKED: &str = "i2c-5_same_address_on_linked_board/i2c-5_same_address_on_linked_board";
/// SPI, UART and SWD
const OTHERS: &str = "lvl-11_loaded_shifters";

fn buses_view() -> Layout {
    Layout::tabs_of(vec![Box::<BusesView>::default()])
}

fn buses(design: &str) -> Harness<'static, BetterErcApp> {
    app(options(vec![schematic(design)], buses_view))
}

fn others() -> Harness<'static, BetterErcApp> {
    let mut h = buses(OTHERS);
    h.get_by_label_contains("Other interfaces").click();
    settle(&mut h);
    h
}

/// A box of the diagram, which has its name in common with a line of the table
fn has_box(h: &Harness<'static, BetterErcApp>, name: &str) -> bool {
    h.query_by_role_and_label(Role::Button, name).is_some()
}

fn selection(h: &Harness<'static, BetterErcApp>) -> Vec<String> {
    let focus = h.state().session().focus();
    focus.selection.iter().map(|i| i.to_string()).collect()
}

fn assert_selects(h: &Harness<'static, BetterErcApp>, end: &str) {
    let selected = selection(h);
    assert_eq!(selected.len(), 1, "{selected:?}");
    assert!(selected[0].ends_with(end), "{selected:?}");
}

#[test]
fn buses_show_behind_their_multiplexer() {
    let mut h = buses(CHANNELS);
    h.snapshot("buses");
}

#[test]
fn a_bus_runs_over_linked_boards() {
    let mut h = buses(LINKED);
    assert!(has_box(&h, "U3"));
    assert!(has_box(&h, "sensor/U1"));
    assert_eq!(h.get_all_by_label("same address").count(), 3);
    h.snapshot("buses_linked");
}

#[test]
fn other_interfaces_show_with_their_nets() {
    let mut h = others();
    h.snapshot("buses_others");
}

#[test]
fn a_device_with_open_straps_has_each_possible_address() {
    let h = buses(ADDRESSES);
    assert!(h.query_all_by_label("0x40, 0x41, 0x42 or 0x43").count() > 0);
}

#[test]
fn a_click_on_a_box_selects_the_part() {
    let mut h = buses(CHANNELS);
    h.get_by_role_and_label(Role::Button, "U3").click();
    settle(&mut h);
    assert_selects(&h, "U3");
}

#[test]
fn a_click_on_a_bus_shows_its_tree() {
    let mut h = buses(ADDRESSES);
    assert!(has_box(&h, "U1"));
    assert!(!has_box(&h, "U5"));
    h.get_by_label("/I2C_B").click();
    settle(&mut h);
    assert!(!selection(&h).is_empty());
    assert!(has_box(&h, "U5"));
    assert!(!has_box(&h, "U1"));
}

#[test]
fn a_click_on_a_net_of_an_interface_selects_it() {
    let mut h = others();
    h.get_by_label("/SPI1_SCK").click();
    settle(&mut h);
    assert_selects(&h, "SPI1_SCK");
}

#[test]
fn the_filter_leaves_the_buses_it_names() {
    let mut h = buses(ADDRESSES);
    type_filter(&mut h, "0x20");
    assert!(h.query_all_by_label("TCA9535").count() > 0);
    assert!(h.query_by_label("0x41").is_none());
    type_filter(&mut h, "nothing has this");
    h.get_by_label("Nothing matches the filters");
    h.get_by_label("Clear the filters").click();
    settle(&mut h);
    assert!(h.query_by_label("Nothing matches the filters").is_none());
}

fn type_filter(h: &mut Harness<'static, BetterErcApp>, text: &str) {
    let field = h.get_by_role(Role::TextInput);
    field.focus();
    field.type_text(text);
    settle(h);
}

#[test]
fn a_design_without_i2c_says_so() {
    let h = buses("dbg-11_uart_spi_resistors");
    h.get_by_label("No I2C bus");
}

#[test]
fn nothing_open_is_no_empty_table() {
    let h = app(options(Vec::new(), buses_view));
    h.get_by_label("No project is open");
    let h = app(options(Vec::new(), no_views));
    assert!(h.query_by_label("No project is open").is_none());
}
