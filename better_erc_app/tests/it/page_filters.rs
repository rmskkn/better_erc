//! The view of each page follows the page's filter, set as a panel sets it.

use crate::support::{app, options, schematic, settle, wrong_icons};
use better_erc::analysis::buses::InterfaceKind;
use better_erc::workspace::query::Named;
use better_erc::workspace::{Item, ItemRef, Selection};
use better_erc_app::BetterErcApp;
use better_erc_app::session::{PageFilter, Request};
use better_erc_app::views::{
    BoardsFilter, BoardsView, BusesFilter, BusesView, FindingsFilter, FindingsView, McuFilter,
    McuView, NetsFilter, NetsView, PowerFilter, PowerView,
};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::collections::BTreeSet;
use ve_app::Layout;

const NETS: &str = "i2c-11_device_off_on_live_bus";
const TWO_SHEETS: &str = "i2c-11_sensors_on_second_sheet/i2c-11_sensors_on_second_sheet";
const RAILS: &str = "test-4_forty_rails";
const TWO_LINKS: &str = "conn-13_mirrored_mezzanine/conn-13_mirrored_mezzanine";
const CHANNELS: &str = "i2c-15_switch_channels";
const INTERFACES: &str = "lvl-11_loaded_shifters";
const CONTROLLERS: &str = "io-9_bootloader_outputs";

type App = Harness<'static, BetterErcApp>;

fn open(design: &str, layout: fn() -> Layout) -> App {
    app(options(vec![schematic(design)], layout))
}

/// The boards the views show
fn selection(h: &App) -> Selection {
    let session = h.state().session();
    session.workspace().select(&session.focus().scope)
}

fn filter(h: &mut App, filter: impl Into<PageFilter>) {
    let session = h.state().session().clone();
    session.apply([Request::Filter(session.focus().scope, filter.into())]);
    settle(h);
    h.get_by_label_contains("Clear the page's filter");
    assert_eq!(wrong_icons(h), BTreeSet::new());
}

fn net(h: &App, name: &str) -> Named {
    let nets = selection(h).nets();
    let row = nets.into_iter().find(|n| n.net.name == name);
    row.expect("a net of the design").net
}

fn is_there(h: &App, label: &str) -> bool {
    h.query_all_by_label(label).count() > 0
}

#[test]
fn nets_follow() {
    let mut h = open(NETS, || Layout::tabs_of(vec![Box::<NetsView>::default()]));
    filter(&mut h, NetsFilter::Rails);
    assert!(is_there(&h, "GND") && !is_there(&h, "/A_SDA"));
    filter(&mut h, NetsFilter::OnePin);
    assert!(is_there(&h, "unconnected-(U2-PA5-Pad8)") && !is_there(&h, "GND"));
    filter(&mut h, NetsFilter::Unnamed);
    assert!(is_there(&h, "unconnected-(U2-PA5-Pad8)") && !is_there(&h, "/A_SDA"));
    filter(&mut h, NetsFilter::Class("no such class".to_owned()));
    h.get_by_label("No net matches the filters");
    h.get_by_label("Clear the filters").click();
    settle(&mut h);
    assert!(is_there(&h, "GND") && is_there(&h, "/A_SDA"));
}

#[test]
fn findings_follow() {
    let mut h = open(TWO_SHEETS, || {
        Layout::tabs_of(vec![Box::<FindingsView>::default()])
    });
    let all = h.query_all_by_label_contains("I2C-11").count();
    assert!(all > 0);
    filter(&mut h, FindingsFilter::Check("BOM-14".to_owned()));
    assert_eq!(h.query_all_by_label_contains("I2C-11").count(), 0);
    filter(&mut h, FindingsFilter::Check("I2C-11".to_owned()));
    assert!(h.query_all_by_label_contains("I2C-11").count() > 0);

    let sheets = sheets(&h);
    assert!(sheets.len() > 1, "{sheets:?}");
    for sheet in sheets {
        filter(&mut h, FindingsFilter::Sheet(sheet));
        let (shown, of) = shown(&h);
        assert!(0 < shown && shown < of, "{shown} of {of}");
    }
}

/// How many findings show, of how many
fn shown(h: &App) -> (usize, usize) {
    let labels = h.query_all_by_label_contains(" of ");
    let labels = labels.filter_map(|n| n.accesskit_node().value());
    let mut counts = labels.filter_map(|l| {
        let (shown, of) = l.split_once(" of ")?;
        Some((shown.parse().ok()?, of.parse().ok()?))
    });
    counts.next().expect("the count in the toolbar")
}

/// The sheets the parts of the design are on
fn sheets(h: &App) -> Vec<Named> {
    let mut names: Vec<Named> = Vec::new();
    for part in selection(h).parts() {
        let name = part.sheet;
        let item = ItemRef {
            item: Item::Sheet(better_erc::workspace::Nth::first(name.clone())),
            ..part.part.item
        };
        if names.iter().all(|n| n.item != item) {
            names.push(Named { item, name });
        }
    }
    names
}

#[test]
fn power_goes_to_the_rail() {
    let mut h = open(RAILS, || Layout::tabs_of(vec![Box::<PowerView>::default()]));
    let rail = net(&h, "+3V3_CORE");
    filter(&mut h, PowerFilter(rail.clone()));
    let session = h.state().session().clone();
    assert!(session.focus().selection.contains(&rail.item));
    // It goes there once: another selection stays
    session.apply([Request::Select(Vec::new())]);
    settle(&mut h);
    assert!(session.focus().selection.is_empty());
}

#[test]
fn boards_follow() {
    let mut h = open(TWO_LINKS, || {
        Layout::tabs_of(vec![Box::<BoardsView>::default()])
    });
    h.get_by_label("3 boards, 2 links");
    let parts = selection(&h).parts();
    let mut boards: Vec<ItemRef> = parts.into_iter().map(|p| p.part.item).collect();
    boards.iter_mut().for_each(|b| b.item = Item::Board);
    boards.sort();
    boards.dedup();
    assert_eq!(boards.len(), 3);
    let mut shown = Vec::new();
    for item in boards {
        let name = item.to_string();
        filter(&mut h, BoardsFilter(Named { item, name }));
        shown.push(h.query_all_by_label("2 boards, 1 link").count());
    }
    shown.sort_unstable();
    assert_eq!(shown, [0, 1, 1], "the host has both links");
}

#[test]
fn buses_follow() {
    let mut h = open(CHANNELS, || {
        Layout::tabs_of(vec![Box::<BusesView>::default()])
    });
    let nets = selection(&h).nets();
    let scl = nets.iter().filter(|n| n.net.name.contains("SCL"));
    let scl: Vec<Named> = scl.map(|n| n.net.clone()).collect();
    assert!(scl.len() > 1, "{scl:?}");
    let rows = |h: &App| h.query_all_by_label_contains("0x").count();
    let all = rows(&h);
    filter(&mut h, BusesFilter::Bus(scl[0].clone()));
    assert!(rows(&h) < all, "{} of {all}", rows(&h));
}

#[test]
fn interfaces_follow() {
    let mut h = open(INTERFACES, || {
        Layout::tabs_of(vec![Box::<BusesView>::default()])
    });
    // The filter brings the page that shows them
    filter(&mut h, BusesFilter::Interface(InterfaceKind::Spi));
    assert!(is_there(&h, "/SPI1_SCK"));
    filter(&mut h, BusesFilter::Interface(InterfaceKind::Can));
    h.get_by_label("Nothing matches the filters");
}

#[test]
fn mcu_follows() {
    let mut h = open(CONTROLLERS, || {
        Layout::tabs_of(vec![Box::<McuView>::default()])
    });
    assert!(is_there(&h, "/USB_SEL"));
    let part = selection(&h).parts().into_iter();
    let part = part.map(|p| p.part).find(|p| p.name == "U8");
    filter(&mut h, McuFilter(part.expect("the second controller")));
    assert!(!is_there(&h, "/USB_SEL"));
}
