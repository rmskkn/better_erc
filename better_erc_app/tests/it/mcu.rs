//! The MCU pins view on test schematics.

use crate::support::{app, copy, options, schematic, settle, settle_until};
use better_erc_app::BetterErcApp;
use better_erc_app::session::Request;
use better_erc_app::views::McuView;
use egui::{Key, Modifiers, OutputCommand};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::path::PathBuf;
use ve_app::Layout;

/// Two controllers whose bootloader drives pins against their pulls
const DESIGN: &str = "io-9_bootloader_outputs";
/// Functions chosen in the schematic, one of them on two pins
const CHOSEN: &str = "mux-7_signal_on_two_pins";
/// A controller whose bus goes on to a second board
const LINKED: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";
const COPY: &str = "Copy as Markdown";
const SAVE: &str = "Save as Markdown…";

fn mcu(paths: Vec<PathBuf>) -> Harness<'static, BetterErcApp> {
    app(options(paths, || {
        Layout::tabs_of(vec![Box::<McuView>::default()])
    }))
}

fn click(h: &mut Harness<'static, BetterErcApp>, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

fn selected(h: &Harness<'static, BetterErcApp>) -> Vec<String> {
    let focus = h.state().session().focus();
    focus.selection.iter().map(|i| i.to_string()).collect()
}

/// The text that a click on `label` puts on the clipboard
fn copied(h: &mut Harness<'static, BetterErcApp>, label: &str) -> String {
    h.get_by_label(label).click();
    for _ in 0..4 {
        h.step();
        for command in &h.output().platform_output.commands {
            if let OutputCommand::CopyText(text) = command {
                return text.clone();
            }
        }
    }
    panic!("{label} copied nothing");
}

#[test]
fn pins_show_with_their_conflicts_first() {
    let mut h = mcu(vec![schematic(DESIGN)]);
    h.snapshot("mcu");
}

#[test]
fn a_bus_shows_its_far_end_on_the_linked_board() {
    let mut h = mcu(vec![schematic(LINKED)]);
    h.get_by_label("sensor/U1.6");
    h.snapshot("mcu_linked");
}

#[test]
fn a_click_selects_the_pin() {
    let mut h = mcu(vec![schematic(DESIGN)]);
    click(&mut h, "29");
    let selected = selected(&h);
    assert_eq!(selected.len(), 1, "{selected:?}");
    assert!(selected[0].ends_with("U1.29"), "{selected:?}");
}

#[test]
fn a_click_selects_the_net() {
    let mut h = mcu(vec![schematic(DESIGN)]);
    click(&mut h, "/USB_SEL");
    let selected = selected(&h);
    assert_eq!(selected.len(), 1, "{selected:?}");
    assert!(selected[0].ends_with("/USB_SEL"), "{selected:?}");
}

#[test]
fn a_click_selects_the_far_pin() {
    let mut h = mcu(vec![schematic(DESIGN)]);
    click(&mut h, "U2.9");
    let selected = selected(&h);
    assert!(selected[0].ends_with("U2.9"), "{selected:?}");
}

#[test]
fn a_click_on_a_controller_shows_its_pins() {
    let mut h = mcu(vec![schematic(DESIGN)]);
    click(&mut h, "U8 STM32G0B1CBT6");
    assert!(h.query_by_label("/USB_SEL").is_none());
    let selected = selected(&h);
    assert!(selected[0].ends_with("U8"), "{selected:?}");
}

#[test]
fn a_controller_selected_elsewhere_shows() {
    let mut h = mcu(vec![schematic(DESIGN)]);
    click(&mut h, "U8 STM32G0B1CBT6");
    let focus = h.state().session().focus();
    let second = focus.selection.iter().cloned().collect();
    click(&mut h, "U1 STM32G0B1CBT6");
    h.get_by_label("/USB_SEL");
    let session = h.state().session().clone();
    session.apply(vec![Request::Select(second)]);
    settle(&mut h);
    assert!(h.query_by_label("/USB_SEL").is_none());
}

#[test]
fn free_pins_leaves_out_the_used_ones() {
    let mut h = mcu(vec![schematic(DESIGN)]);
    click(&mut h, "Free pins");
    assert!(h.query_by_label("/USB_SEL").is_none());
    h.get_by_label("PA3");
}

#[test]
fn an_interface_shows_only_its_pins() {
    let mut h = mcu(vec![schematic(CHOSEN)]);
    h.get_by_label("PA2");
    h.get_by_value("Any interface").click();
    settle(&mut h);
    click(&mut h, "USART1");
    h.get_by_label("/GPS_RXD");
    h.get_by_label("/MODEM_RXD");
    assert!(h.query_by_label("PA2").is_none());
}

#[test]
fn a_filter_without_a_match_can_be_cleared() {
    let mut h = mcu(vec![schematic(DESIGN)]);
    h.get_by_role(egui::accesskit::Role::TextInput).focus();
    h.run();
    h.get_by_role(egui::accesskit::Role::TextInput)
        .type_text("no such pin");
    settle(&mut h);
    h.get_by_label("No pin matches the filter");
    click(&mut h, "Clear the filter");
    h.get_by_label("/USB_SEL");
}

#[test]
fn a_heading_folds_its_group() {
    let mut h = mcu(vec![schematic(CHOSEN)]);
    click(&mut h, "⏷ Free (7)");
    assert!(h.query_by_label("PA2").is_none());
    click(&mut h, "⏵ Free (7)");
    h.get_by_label("PA2");
}

#[test]
fn the_copied_report_reads_without_the_app() {
    let mut h = mcu(vec![schematic(CHOSEN)]);
    // The report has every pin, whatever shows
    click(&mut h, "Free pins");
    let text = copied(&mut h, COPY);
    assert!(
        text.starts_with("# U1: pins of the STM32G0B1CETx\n"),
        "{text}"
    );
    assert!(
        text.contains("- MUX-7: USART1_TX goes to 2 lines"),
        "{text}"
    );
    let row = "| 45 | PB6 | /MODEM_RXD | USART1_TX | AF0 | out |";
    assert!(text.contains(row), "{text}");
    assert!(text.contains("| 13 | PA2 | USART2_TX |"), "{text}");
}

#[test]
fn a_report_can_be_saved_only_for_a_controller() {
    let is_disabled = |h: &Harness<'static, BetterErcApp>, label: &str| {
        h.get_by_label(label).accesskit_node().is_disabled()
    };
    let h = mcu(vec![schematic(DESIGN)]);
    assert!(!is_disabled(&h, SAVE));
    let h = mcu(Vec::new());
    assert!(is_disabled(&h, SAVE));
    assert!(is_disabled(&h, COPY));
}

#[test]
fn nothing_open_is_no_empty_table() {
    let h = mcu(Vec::new());
    h.get_by_label("No project is open");
}

#[test]
fn a_design_without_a_controller_says_so() {
    let h = mcu(vec![schematic("draw-1_ground_direction")]);
    h.get_by_label("No controllers");
}

/// The MCU pins page with its panel, the pages' panels shown
fn with_panel(path: PathBuf) -> Harness<'static, BetterErcApp> {
    let mut options = options(vec![path], || {
        Layout::tabs_of(vec![Box::<McuView>::default()])
    });
    options.shell = options.shell.slot_panels(true, false);
    let mut h = app(options);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num8);
    settle(&mut h);
    h
}

#[test]
fn a_controller_without_conflicts_shows_from_the_panel() {
    let mut h = with_panel(schematic(DESIGN));
    h.get_by_label("/USB_SEL");
    click(&mut h, "U8");
    assert!(h.query_by_label("/USB_SEL").is_none());
    h.get_by_label("No conflicts");
    h.snapshot("mcu_panel");
    // A second click clears the filter, and the page shows the first controller again
    click(&mut h, "U8");
    h.get_by_label("/USB_SEL");
}

#[test]
fn conflicts_that_are_not_known_say_why() {
    let project_file = "[drawing]\nnotes = \"no_such.toml\"\n";
    let mut h = with_panel(copy(DESIGN, "mcu_not_checked", project_file));
    h.get_by_label("U8").hover();
    settle(&mut h);
    let why = h.get_by_label_contains("How many is not known");
    let text = why.accesskit_node().value().unwrap_or_default();
    assert!(text.contains("drawing.notes"), "{text}");
}

/// The design with the text of one property of a part changed
fn with_property(path: &PathBuf, part: &str, property: &str, to: &str) {
    let text = std::fs::read_to_string(path).unwrap();
    let part = text.find(&format!("\"Reference\" \"{part}\"")).unwrap();
    let key = format!("(property \"{property}\" \"");
    // The reference's own key starts before it
    let from = part.saturating_sub("(property ".len());
    let at = from + text[from..].find(&key).unwrap() + key.len();
    let end = at + text[at..].find('"').unwrap();
    std::fs::write(path, format!("{}{to}{}", &text[..at], &text[end..])).unwrap();
}

#[test]
fn a_controller_that_is_gone_does_not_show_another() {
    let path = copy(DESIGN, "mcu_gone", "");
    let mut h = with_panel(path.clone());
    click(&mut h, "U8");
    // KiCad reads the reference of the instance
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("\"U8\"", "\"U9\"")).unwrap();
    let session = h.state().session().clone();
    let project = session.workspace().projects()[0].name.clone();
    session.apply([Request::Reload(project)]);
    settle_until(&mut h, "the renamed controller", |h| {
        h.query_by_label("U9 STM32G0B1CBT6").is_some()
    });
    settle(&mut h);
    h.get_by_label("U8 is not on the boards in scope");
    assert!(h.query_by_label("/USB_SEL").is_none());
    assert!(h.get_by_label(COPY).accesskit_node().is_disabled());
    click(&mut h, "Clear the filter");
    h.get_by_label("/USB_SEL");
    assert!(!h.get_by_label(COPY).accesskit_node().is_disabled());
}

#[test]
fn a_controller_the_checks_do_not_know_has_no_known_conflicts() {
    let path = copy(DESIGN, "mcu_unknown_part", "");
    with_property(&path, "U8", "Value", "STM32");
    let mut h = with_panel(path);
    // The checks ran for the other controllers of the board
    click(&mut h, "U8");
    assert!(h.query_by_label("No conflicts").is_none());
    h.get_by_label("Conflicts are not known").hover();
    settle(&mut h);
    let why = "the vendor pin data does not have U8";
    h.get_by_label_contains(why);
    let text = copied(&mut h, COPY);
    let said = format!("## Conflicts\n\nConflicts are not known: {why}");
    assert!(text.contains(&said), "{text}");
}

#[test]
fn a_check_that_lacks_a_setting_leaves_the_conflicts_known() {
    // BOOT-5 did not run: the design has no project file
    let mut h = with_panel(schematic(DESIGN));
    click(&mut h, "U8");
    h.get_by_label("No conflicts");
}

#[test]
fn the_panel_says_that_there_is_no_controller() {
    let h = with_panel(schematic("draw-1_ground_direction"));
    h.get_by_label("Controllers and their conflicts");
    // The panel and the view
    let text = "The boards in scope have no fitted MCU, SoC or FPGA.";
    assert_eq!(h.get_all_by_label(text).count(), 2);
}
