//! The signal trace on test schematics.

use crate::support::{app, options, schematic, settle};
use better_erc::workspace::{Item, ItemRef};
use better_erc_app::BetterErcApp;
use better_erc_app::session::Request;
use better_erc_app::views::TraceView;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::Layout;

/// An I2C bus over two MOSFET translators and a ferrite bead to a connector
const DESIGN: &str = "i2c-18_discrete_translator";
/// An I2C bus from a microcontroller to a sensor on another board
const LINKED: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";
/// A mux with one signal on its common pin
const MUX: &str = "mux-5_debug_pins_reused";

fn trace_view() -> Layout {
    Layout::tabs_of(vec![Box::<TraceView>::default()])
}

fn short_view() -> Layout {
    Layout::tabs_of(vec![Box::new(TraceView::stopping_after(1))])
}

fn select(h: &mut Harness<'static, BetterErcApp>, item: &str) {
    let item = item.parse().unwrap();
    h.state().session().apply([Request::Select(vec![item])]);
    settle(h);
}

/// The trace of `item` (`net:/SCL`, `U1.3`) of a design's own board
fn trace(design: &str, item: &str, layout: fn() -> Layout) -> Harness<'static, BetterErcApp> {
    let mut h = app(options(vec![schematic(design)], layout));
    let name = design.rsplit('/').next().unwrap();
    select(&mut h, &format!("{name}:{name}/{item}"));
    h
}

fn selected(h: &Harness<'static, BetterErcApp>) -> Vec<ItemRef> {
    h.state()
        .session()
        .focus()
        .selection
        .iter()
        .cloned()
        .collect()
}

#[test]
fn a_net_is_followed_through_translators_to_its_ends() {
    let mut h = trace(DESIGN, "net:/SCL_1V8", trace_view);
    for title in [
        "/SCL_1V8",
        "Q3",
        "/SCL_3V3",
        "Q1",
        "/SCL_5V",
        "FB1",
        "/SCL_CONN",
    ] {
        h.get_by_label(title);
    }
    h.snapshot("trace");
}

#[test]
fn a_pin_is_followed_to_a_linked_board() {
    let mut h = trace(LINKED, "U1.17", trace_view);
    h.snapshot("trace_linked");
}

#[test]
fn a_click_selects_and_leaves_the_trace() {
    let mut h = trace(DESIGN, "net:/SCL_1V8", trace_view);
    h.get_by_label("Q1").click();
    settle(&mut h);
    assert!(matches!(&selected(&h)[..], [ItemRef { item: Item::Part(p), .. }] if p.name == "Q1"));
    h.get_by_label("/SCL_5V").click();
    settle(&mut h);
    assert!(
        matches!(&selected(&h)[..], [ItemRef { item: Item::Net(n), .. }] if n.name == "/SCL_5V")
    );
    h.get_by_label("/SCL_1V8");
}

#[test]
fn trace_from_here_starts_at_the_clicked_net() {
    let mut h = trace(DESIGN, "net:/SCL_1V8", short_view);
    h.get_by_label("/SCL_3V3").click();
    settle(&mut h);
    assert!(h.query_by_label("/SCL_5V").is_none(), "out of the limit");
    h.get_by_label("Trace from here").click();
    settle(&mut h);
    h.get_by_label("/SCL_5V");
}

#[test]
fn go_on_follows_the_signal_past_the_limit() {
    let mut h = trace(DESIGN, "net:/SCL_1V8", short_view);
    h.get_by_label_contains("Stopped at 1 net");
    h.snapshot("trace_stopped");
    h.get_by_label("Go on through 1 part").click();
    settle(&mut h);
    h.get_by_label("/SCL_5V");
    h.get_by_label("Go on through 1 part").click();
    settle(&mut h);
    h.get_by_label("/SCL_CONN");
    assert!(h.query_by_label_contains("Stopped").is_none());
}

#[test]
fn the_fold_mark_hides_the_side_parts() {
    let mut h = trace(DESIGN, "net:/SCL_5V", trace_view);
    h.get_by_label("Fold /SCL_5V").click();
    settle(&mut h);
    h.get_by_label("/SCL_5V with 1 side part");
    h.get_by_label("Open /SCL_5V with 1 side part").click();
    settle(&mut h);
    h.get_by_label("/SCL_5V");
}

#[test]
fn a_mux_passes_no_signal_from_throw_to_throw() {
    let mut h = trace(MUX, "net:/SWDIO3_A", trace_view);
    h.get_by_label("/SWDIO3");
    assert!(h.query_by_label("/SWDIO3_B").is_none());
    h.snapshot("trace_mux");
}

#[test]
fn a_supply_is_no_signal() {
    let h = trace(DESIGN, "net:+3V3", trace_view);
    h.get_by_label("+3V3 is a supply");
}

#[test]
fn a_part_starts_no_trace() {
    let h = trace(DESIGN, "Q1", trace_view);
    h.get_by_label("No net or pin is selected");
}

#[test]
fn nothing_open_is_no_empty_diagram() {
    let h = app(options(Vec::new(), trace_view));
    h.get_by_label("No project is open");
}

#[test]
fn a_divider_is_one_side_of_its_tap() {
    let mut h = trace("pas-23_high_voltage_divider", "net:/VSENSE1", trace_view);
    h.get_by_label_contains("1 net,");
    h.snapshot("trace_divider");
}
