//! Waiving a finding from the Findings page (CFG-3).

use crate::support::{app, options, schematic};
use better_erc_app::views::FindingsView;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_app::Layout;

const DESIGN: &str = "i2c-11_device_off_on_live_bus";

#[test]
fn waive_is_off_and_says_why() {
    let mut h = app(options(vec![schematic(DESIGN)], || {
        Layout::tabs_of(vec![Box::<FindingsView>::default()])
    }));
    let waive = h.get_by_label("Waive…");
    assert!(waive.accesskit_node().is_disabled());
    waive.hover();
    h.run();
    h.get_by_label_contains("The app cannot waive a finding yet");
}
