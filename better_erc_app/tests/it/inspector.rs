//! The inspector on test schematics: each kind of item, linked boards and several items at once.

use crate::support::{app, copy, options, painted, schematic, settle, settle_until};
use better_erc::workspace::{Item, ItemRef, Nth};
use better_erc_app::BetterErcApp;
use better_erc_app::session::Request;
use better_erc_app::views::PartsView;
use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::path::PathBuf;
use ve_app::Layout;

const DESIGN: &str = "i2c-11_sensors_on_second_sheet/i2c-11_sensors_on_second_sheet";
const LINKED: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";

fn parts_view() -> Layout {
    Layout::tabs_of(vec![Box::<PartsView>::default()])
}

fn open(design: &str) -> Harness<'static, BetterErcApp> {
    open_path(schematic(design))
}

fn open_path(path: PathBuf) -> Harness<'static, BetterErcApp> {
    let mut options = options(vec![path], parts_view);
    options.shell = options.shell.slot_panels(false, true);
    app(options)
}

/// An item of the first project, on the board called `board` or else its first one
fn item(h: &Harness<'static, BetterErcApp>, board: Option<&str>, item: Item) -> ItemRef {
    let workspace = h.state().session().workspace();
    let project = workspace.projects()[0].name.clone();
    let snapshot = workspace.snapshot(&project).unwrap();
    let board = board.unwrap_or(&snapshot.design.boards[0].name);
    ItemRef {
        project,
        board: Nth::first(board),
        item,
    }
}

fn part(name: &str) -> Item {
    Item::Part(Nth::first(name))
}

fn select(h: &mut Harness<'static, BetterErcApp>, items: Vec<ItemRef>) {
    h.state().session().apply([Request::Select(items)]);
    settle(h);
}

#[test]
fn a_part_shows_its_facts_pins_and_findings() {
    let mut h = open(DESIGN);
    h.get_by_label("U5").click();
    settle(&mut h);
    h.get_by_label("Pins (6)");
    h.snapshot("inspector_part");
}

#[test]
fn a_rail_shows_its_voltage_and_what_states_it() {
    let mut h = open(DESIGN);
    let rail = item(&h, None, Item::Net(Nth::first("+3V3_SENS")));
    select(&mut h, vec![rail]);
    h.get_by_label("net · rail");
    h.snapshot("inspector_net");
}

#[test]
fn a_pin_shows_its_net() {
    let mut h = open(DESIGN);
    let pin = Item::Pin {
        part: Nth::first("U4"),
        pin: Nth::first("1"),
    };
    let pin = item(&h, None, pin);
    select(&mut h, vec![pin]);
    h.get_by_label("U4.1");
    h.snapshot("inspector_pin");
}

#[test]
fn a_board_shows_what_it_was_read_from() {
    let mut h = open(DESIGN);
    let board = item(&h, None, Item::Board);
    select(&mut h, vec![board]);
    h.get_by_label("Revision");
    h.snapshot("inspector_board");
}

#[test]
fn of_several_items_one_can_be_picked() {
    let mut h = open(DESIGN);
    let items = vec![item(&h, None, part("U5")), item(&h, None, part("U7"))];
    let picked = items[1].clone();
    select(&mut h, items);
    h.get_by_label("2 items selected");
    h.snapshot("inspector_several");
    let in_list = h.get_all_by_label("U7").max_by(|a, b| {
        let left = |n: &egui_kittest::Node<'_>| n.rect().left();
        left(a).total_cmp(&left(b))
    });
    in_list.unwrap().click();
    settle(&mut h);
    let selection = h.state().session().focus().selection;
    assert_eq!(selection.iter().collect::<Vec<_>>(), [&picked]);
}

#[test]
fn a_net_over_linked_boards_shows_once_with_its_members() {
    let mut h = open(LINKED);
    let workspace = h.state().session().workspace();
    let snapshot = workspace.snapshot(&workspace.projects()[0].name).unwrap();
    let host = &snapshot.design.boards[0];
    let net = host.nets.iter().find(|n| n.name.ends_with("SDA")).unwrap();
    let net = item(&h, None, Item::Net(Nth::first(&net.name)));
    select(&mut h, vec![net]);
    h.get_by_label("Runs over");
    h.snapshot("inspector_linked");
}

#[test]
fn an_item_the_design_lost_says_so() {
    let mut h = open(DESIGN);
    let gone = item(&h, None, part("U99"));
    select(&mut h, vec![gone]);
    h.get_by_label("The design has this item no more.");
}

#[test]
fn a_rail_that_is_off_says_why() {
    let mut h = open(DESIGN);
    let rail = item(&h, None, Item::Net(Nth::first("+3V3_SENS")));
    let project = rail.project.clone();
    h.state().session().apply([Request::PowerState {
        project,
        state: Some("+3V3_SENS off".to_owned()),
    }]);
    select(&mut h, vec![rail]);
    h.get_by_label("U2.3");
    h.snapshot("inspector_off");
}

#[test]
fn every_statement_of_a_voltage_shows() {
    let mut h = open("rail-18_bluepill_regulator");
    let rail = item(&h, None, Item::Net(Nth::first("+3V3")));
    select(&mut h, vec![rail]);
    h.get_by_label("Stated voltages (2)");
    h.snapshot("inspector_stated");
}

const VOLTS_FIELD: &str = "Voltage of +3V3_SENS in the project file";

/// The app on a copy of the design with this project file, the rail selected
fn rail_of_copy(scratch: &str, project_file: &str) -> (Harness<'static, BetterErcApp>, PathBuf) {
    let path = copy(DESIGN, scratch, project_file);
    let file = path.with_extension("berc.toml");
    let mut h = open_path(path);
    let rail = item(&h, None, Item::Net(Nth::first("+3V3_SENS")));
    select(&mut h, vec![rail]);
    (h, file)
}

/// Types a voltage in place of the one in the field
fn set_volts(h: &mut Harness<'static, BetterErcApp>, text: &str) {
    h.get_by_label(VOLTS_FIELD).focus();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.key_press(Key::Backspace);
    h.run();
    if !text.is_empty() {
        h.get_by_label(VOLTS_FIELD).type_text(text);
    }
    h.run();
    h.key_press(Key::Enter);
    // Not `run`: the write and the reload it starts ask for frames until they end
    h.run_steps(2);
}

fn stated(h: &Harness<'static, BetterErcApp>) -> Option<String> {
    let workspace = h.state().session().workspace();
    let snapshot = workspace.snapshot(&workspace.projects()[0].name)?;
    let file = snapshot.project_file.as_ref()?;
    let facts = file.config.nets.get("+3V3_SENS")?;
    facts.voltage.map(|v| v.to_string())
}

#[test]
fn the_voltage_of_a_net_is_set_in_the_project_file_and_taken_back() {
    let (mut h, file) = rail_of_copy("inspector-set", "");
    set_volts(&mut h, "3.0");
    settle_until(&mut h, "the reload", |h| stated(h).is_some());
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "[nets.\"+3V3_SENS\"]\nvoltage = 3.0\n"
    );
    assert!(h.query_all_by_label("3 V").count() > 0);
    h.snapshot("inspector_net_stated");
    set_volts(&mut h, "");
    settle_until(&mut h, "the reload", |h| stated(h).is_none());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "");
}

#[test]
fn an_edit_of_a_file_that_changed_is_refused_with_the_reason() {
    let (mut h, file) = rail_of_copy("inspector-changed", "# old\n");
    std::fs::write(&file, "# new\n").unwrap();
    set_volts(&mut h, "3.0");
    settle_until(&mut h, "the message", |h| {
        h.query_by_label_contains("changed since it was read")
            .is_some()
    });
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "# new\n");
}

#[test]
fn a_text_that_is_no_voltage_stays_in_the_field() {
    let (mut h, file) = rail_of_copy("inspector-wrong", "");
    set_volts(&mut h, "three");
    settle(&mut h);
    h.get_by_label_contains("\"three\" is not a number of volts");
    assert_eq!(
        h.get_by_label(VOLTS_FIELD).value().as_deref(),
        Some("three")
    );
    assert!(!file.exists());
}

#[test]
fn what_a_finding_leads_to_is_under_it_and_not_counted() {
    let mut h = open("i2c-11_device_off_on_live_bus");
    let net = item(&h, None, Item::Net(Nth::first("/A_SCL")));
    select(&mut h, vec![net]);
    // 1 + 2: TEST-5 is under DBG-18 and not in the numbers
    h.get_by_label_contains("Findings (3)");
    let texts = painted(&h);
    assert!(texts.iter().any(|t| t.text() == "1 error, 2 suggestions"));
    h.get_by_label("leads to");
    h.get_by_label("TEST-5");
    // I2C-5 is about the devices of the bus
    h.get_by_label_contains("Also named in (1)");
    h.get_by_label("I2C-5");
}
