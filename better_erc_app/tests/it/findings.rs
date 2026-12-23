//! The Findings view on the test schematics.

use crate::support::{app, copy, no_views, options, painted, schematic, settle};
use better_erc::Severity;
use better_erc::workspace::Scope;
use better_erc_app::BetterErcApp;
use better_erc_app::session::Request;
use better_erc_app::views::{FindingsFilter, FindingsView};
use egui::accesskit::Role;
use egui::{Key, Modifiers, OutputCommand};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::path::PathBuf;
use ve_app::Layout;

const DESIGN: &str = "i2c-11_device_off_on_live_bus";
const LINKED: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";
const ESTIMATES: &str = "bkf-2_lines_across_domains";
/// The start of the message of the design's I2C-11 finding
const I2C_11: &str = "I2C bus /A_I2C: +3V3_SENS is off";
const WAIVER: &str = r#"
[[waiver]]
fingerprint = "I2C-11:net +3V3_SENS|net /A_SCL|net /A_SDA"
who = "Jane Doe"
date = 2026-11-29
reason = "The sensor's pins tolerate 3.6 V without a supply"
"#;

/// Accepts the missing test points of one of the design's two buses
const CAUSE_WAIVER: &str = r#"
[[waiver]]
fingerprint = "DBG-18:net /A_SCL|net /A_SDA"
who = "Jane Doe"
date = 2026-11-29
reason = "The bus is on the connector"
"#;

type App = Harness<'static, BetterErcApp>;

fn view() -> Layout {
    Layout::tabs_of(vec![Box::<FindingsView>::default()])
}

fn findings(name: &str) -> App {
    findings_of(schematic(name))
}

fn findings_of(path: PathBuf) -> App {
    app(options(vec![path], view))
}

/// Types into the filter field
fn filter(h: &mut App, text: &str) {
    h.get_by_role(Role::TextInput).focus();
    h.run();
    h.get_by_role(Role::TextInput).type_text(text);
    settle(h);
}

fn selected(h: &App) -> Vec<String> {
    let focus = h.state().session().focus();
    focus.selection.iter().map(|i| i.to_string()).collect()
}

#[test]
fn findings_show_with_the_open_one() {
    let mut h = findings(DESIGN);
    h.snapshot("findings");
}

#[test]
fn a_finding_across_linked_boards_names_both() {
    let mut h = findings(LINKED);
    filter(&mut h, "+3V3 = sensor/+3V3");
    h.get_by_label_contains("C4 and sensor/C1) next to").click();
    settle(&mut h);
    h.snapshot("findings_linked");
    h.get_all_by_label("+3V3 = sensor/+3V3")
        .next()
        .unwrap()
        .click();
    settle(&mut h);
    let selected = selected(&h);
    assert_eq!(selected.len(), 2, "the net on both boards: {selected:?}");
}

#[test]
fn a_narrow_view_has_the_open_finding_below() {
    let mut h = findings(DESIGN);
    h.set_size(egui::vec2(620.0, 800.0));
    settle(&mut h);
    h.snapshot("findings_narrow");
}

#[test]
fn an_estimate_says_what_was_assumed() {
    let mut h = findings(ESTIMATES);
    h.get_by_label("assumed: a CMOS pin has a clamp diode to its supply");
    h.snapshot("findings_estimates");
}

#[test]
fn a_waived_finding_shows_who_waived_it() {
    let mut h = app(options(vec![copy(DESIGN, "waived", WAIVER)], view));
    assert!(
        h.query_by_label_contains(I2C_11).is_none(),
        "hidden at first"
    );
    h.get_by_label("Waived 1").click();
    settle(&mut h);
    h.get_by_label_contains("Waived by Jane Doe on 2026-11-29: ");
    h.snapshot("findings_waived");
}

#[test]
fn a_project_not_checked_says_why() {
    let project_file = "[drawing]\nnotes = \"no_such.toml\"\n";
    let broken = copy(ESTIMATES, "not_checked", project_file);
    let mut h = app(options(vec![schematic(DESIGN), broken.clone()], view));
    let all = Request::Scope(Scope::Workspace);
    h.state().session().apply([all]);
    settle(&mut h);
    let notice = h.get_by_label_contains("bkf-2_lines_across_domains was not checked");
    let text = notice.accesskit_node().value().unwrap_or_default();
    assert!(text.contains("drawing.notes"), "{text}");
    h.get_all_by_label_contains(I2C_11).next().unwrap();

    let h = app(options(vec![broken], view));
    h.get_by_label_contains("bkf-2_lines_across_domains was not checked");
    h.get_by_label("The checks could not run");
}

#[test]
fn a_click_on_a_finding_opens_it_and_selects_its_items() {
    let mut h = findings(DESIGN);
    h.get_by_label_contains(I2C_11).click();
    settle(&mut h);
    h.get_by_label("About I2C-11");
    let selected = selected(&h);
    assert_eq!(selected.len(), 3, "{selected:?}");
    h.snapshot("findings_selected");
}

#[test]
fn a_click_on_a_name_selects_that_item() {
    let mut h = findings(DESIGN);
    h.get_by_label("U3.3").click();
    settle(&mut h);
    let selected = selected(&h);
    assert_eq!(selected.len(), 1, "{selected:?}");
    assert!(selected[0].ends_with("U3.3"), "{selected:?}");
}

#[test]
fn groups_fold() {
    let mut h = findings(DESIGN);
    h.get_by_label("BOM-14 Mounted part without an MPN").click();
    settle(&mut h);
    assert!(h.query_by_label_contains("no part has an MPN").is_none());
    h.get_by_label("Fold all").click();
    settle(&mut h);
    assert!(h.query_by_label_contains(I2C_11).is_none());
    h.get_by_label("Unfold all").click();
    settle(&mut h);
    h.get_by_label_contains(I2C_11);
}

#[test]
fn findings_group_by_severity_item_and_board() {
    let mut h = findings(LINKED);
    for (by, group) in [
        ("Severity", "warning"),
        ("Item", "board sensor"),
        ("Board", "sensor"),
    ] {
        h.get_by_role_and_label(Role::RadioButton, by).click();
        settle(&mut h);
        h.get_by_label("Fold all").click();
        settle(&mut h);
        assert!(h.query_all_by_label(group).count() > 0, "{by}: {group}");
        h.get_by_label("Unfold all").click();
        settle(&mut h);
    }
}

#[test]
fn a_hidden_severity_leaves_the_others() {
    let mut h = findings(DESIGN);
    h.get_by_label("Errors 3").click();
    settle(&mut h);
    assert!(h.query_by_label_contains(I2C_11).is_none());
    h.get_by_label("148 of 151");
}

#[test]
fn a_filter_that_hides_all_can_be_cleared() {
    let mut h = findings(DESIGN);
    filter(&mut h, "no such thing");
    h.get_by_label("No finding matches the filters");
    h.snapshot("findings_filtered_out");
    h.get_by_label("Clear the filters").click();
    settle(&mut h);
    h.get_by_label("151 of 151");
}

#[test]
fn confidence_filters() {
    let mut h = findings(ESTIMATES);
    h.get_by_label("Any confidence").click();
    settle(&mut h);
    h.get_by_label("Estimates").click();
    settle(&mut h);
    h.get_by_label("Certain, To judge");
    assert!(h.query_by_label("estimate").is_none());
}

#[test]
fn a_finding_copies_as_text() {
    let mut h = findings(DESIGN);
    h.get_by_label("Copy as text").click();
    let mut copied = None;
    for _ in 0..3 {
        h.step();
        let commands = &h.output().platform_output.commands;
        copied = copied.or(commands.iter().find_map(|c| match c {
            OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        }));
    }
    let copied = copied.expect("nothing was copied");
    assert!(copied.starts_with("error I2C-5 "), "{copied}");
    assert!(copied.contains("\nAbout: part U5, part U7\n"), "{copied}");
    assert!(
        copied.contains("SCPS192E table 8-3 p. 25"),
        "a figure's source: {copied}"
    );
}

#[test]
fn nothing_open_is_no_empty_list() {
    let h = app(options(Vec::new(), view));
    h.get_by_label("No project is open");
    let h = app(options(Vec::new(), no_views));
    assert!(h.query_by_label("No project is open").is_none());
}

#[test]
fn a_block_names_each_finding_and_what_it_leads_to() {
    let mut h = findings(DESIGN);
    filter(&mut h, "DBG-18");
    h.get_by_label("2 of 151");
    h.get_by_label("2 findings");
    assert_eq!(h.query_all_by_label("leads to").count(), 4);
    h.snapshot("findings_block");
}

#[test]
fn a_click_in_a_block_opens_that_finding() {
    let mut h = findings(DESIGN);
    filter(&mut h, "DBG-18");
    let ids: Vec<String> = {
        let ids = h.query_all_by_label_contains("#");
        let ids = ids.filter_map(|n| n.accesskit_node().value());
        ids.filter(|id| id.starts_with('#')).collect()
    };
    assert_eq!(ids.len(), 2, "{ids:?}");
    h.get_by_label(&ids[1]).click();
    settle(&mut h);
    let of_second = selected(&h);
    assert!(!of_second.is_empty());
    h.get_by_label(&ids[0]).click();
    settle(&mut h);
    assert_ne!(selected(&h), of_second);
    // A consequence opens too, and leads back to its cause
    h.get_all_by_label("leads to").next().unwrap().click();
    settle(&mut h);
    h.get_by_label("About TEST-5");
    h.get_by_label_contains("DBG-18: ").click();
    settle(&mut h);
    h.get_by_label("About DBG-18");
}

#[test]
fn a_waived_cause_brings_its_consequences_back() {
    let waived = copy(DESIGN, "waived_cause", CAUSE_WAIVER);
    let mut h = with_panel(vec![waived], view);
    h.get_by_label("1 waived finding is not counted");
    // The two lines of the bus count on their own again
    click_group(&mut h, "TEST-5");
    h.get_by_label("2 of 153");
    assert!(h.query_by_label("leads to").is_none());
}

#[test]
fn a_cause_raised_by_its_consequence_says_so() {
    // A 3.3 V regulator on a rail named for 3.6 V, fed from 3.5 V: RAIL-3 and, for that reason, RAIL-9
    let path = copy("rail-9_no_headroom", "raised", "");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("+3V3_B", "+3V6_B")).unwrap();
    let mut h = findings_of(path);
    filter(&mut h, "RAIL-3");
    h.get_all_by_label("warning by itself").next().unwrap();
    h.get_by_label("leads to");
    h.get_by_label("Errors 1");
    h.snapshot("findings_raised");
}

/// The Findings page with its panel, in a window with room for every group
fn with_panel(paths: Vec<PathBuf>, layout: fn() -> Layout) -> App {
    let mut options = options(paths, layout);
    options.shell = options.shell.slot_panels(true, false);
    let mut h = app(options);
    h.set_size(egui::vec2(1300.0, 1800.0));
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num1);
    settle(&mut h);
    h
}

fn has_group(h: &App, name: &str) -> bool {
    h.query_by_role_and_label(Role::Button, name).is_some()
}

fn click_group(h: &mut App, name: &str) {
    h.get_by_role_and_label(Role::Button, name).click();
    settle(h);
}

/// What the page is filtered by
fn page_filter(h: &App) -> Option<FindingsFilter> {
    let session = h.state().session();
    session.filters(&session.focus().scope).findings
}

#[test]
fn a_severity_of_the_panel_leaves_its_findings() {
    let mut h = with_panel(vec![schematic(DESIGN)], view);
    h.set_size(egui::vec2(1300.0, 800.0));
    settle(&mut h);
    h.get_by_label("151 of 151");
    click_group(&mut h, "Errors");
    h.get_by_label("3 of 151");
    h.snapshot("findings_panel");
    click_group(&mut h, "Errors");
    h.get_by_label("151 of 151");
    // No finding is an info: the group takes no click
    click_group(&mut h, "Infos");
    assert_eq!(page_filter(&h), None);
}

#[test]
fn a_check_of_the_panel_leaves_its_findings() {
    let mut h = with_panel(vec![schematic(DESIGN)], view);
    click_group(&mut h, "DEC-1");
    h.get_by_label("3 of 151");
    let check = FindingsFilter::Check("DEC-1".to_owned());
    assert_eq!(page_filter(&h), Some(check));
    // Another group takes its place
    click_group(&mut h, "I2C-5");
    h.get_by_label("1 of 151");
}

#[test]
fn a_sheet_of_the_panel_leaves_its_findings() {
    let two_sheets = "i2c-11_sensors_on_second_sheet/i2c-11_sensors_on_second_sheet";
    let mut h = with_panel(vec![schematic(two_sheets)], view);
    assert!(has_group(&h, "Sheet /"));
    click_group(&mut h, "Sheet /Sensors/");
    let Some(FindingsFilter::Sheet(sheet)) = page_filter(&h) else {
        panic!("the page is filtered by the sheet");
    };
    assert_eq!(sheet.name, "/Sensors/");
    // About a connector on the first sheet
    assert!(has_group(&h, "PIN-4"));
    let about = |h: &App, text: &str| h.query_all_by_label_contains(text).count() > 0;
    assert!(about(&h, "I2C-11 ") && !about(&h, "PIN-4 "));
}

#[test]
fn the_panel_leaves_out_waived_findings() {
    let waived = copy(DESIGN, "panel_waived", WAIVER);
    let h = with_panel(vec![waived], view);
    assert!(has_group(&h, "I2C-5") && !has_group(&h, "I2C-11"));
    h.get_by_label("1 waived finding is not counted");
}

#[test]
fn the_panel_says_that_a_project_was_not_checked() {
    let project_file = "[drawing]\nnotes = \"no_such.toml\"\n";
    let broken = copy(ESTIMATES, "panel_not_checked", project_file);
    let mut h = with_panel(vec![broken], view);
    h.get_by_label_contains("so its findings are not known");
    // A count that is not known is no 0: the group takes a click
    click_group(&mut h, "Infos");
    let infos = FindingsFilter::Severity(Severity::Info);
    assert_eq!(page_filter(&h), Some(infos));
    // Every severity and what is waived
    let texts = painted(&h);
    assert_eq!(texts.iter().filter(|t| t.text() == "—").count(), 5);
}

/// What the hover text of the toolbar's `button` says
fn hover_text(h: &mut App, button: &str) -> String {
    h.get_by_label_contains(button).hover();
    // A tooltip waits for the pointer to rest
    h.run_steps(60);
    let texts = painted(h).into_iter().map(|t| t.text().to_owned());
    let of_button = texts.filter(|t| t.contains("show or hide them"));
    of_button.collect::<Vec<_>>().join("\n")
}

#[test]
fn counts_that_nobody_knows_are_dashes() {
    let project_file = "[drawing]\nnotes = \"no_such.toml\"\n";
    let broken = copy(ESTIMATES, "toolbar_not_checked", project_file);
    let mut h = app(options(vec![broken], view));
    for label in [
        "Errors —",
        "Warnings —",
        "Suggestions —",
        "Infos —",
        "Waived —",
    ] {
        h.get_by_label(label);
    }
    assert!(h.query_by_label("0 of 0").is_none());
    let said = hover_text(&mut h, "Errors —");
    assert!(said.contains("drawing.notes"), "{said}");
}

#[test]
fn counts_say_which_project_they_leave_out() {
    let project_file = "[drawing]\nnotes = \"no_such.toml\"\n";
    let broken = copy(ESTIMATES, "toolbar_one_not_checked", project_file);
    let mut h = app(options(vec![schematic(DESIGN), broken], view));
    h.state()
        .session()
        .apply([Request::Scope(Scope::Workspace)]);
    settle(&mut h);
    assert!(h.query_all_by_label_contains("Errors —").next().is_none());
    let said = hover_text(&mut h, "Errors ");
    assert!(said.contains(ESTIMATES), "{said}");
}

#[test]
fn a_filter_with_nothing_left_stays_in_the_panel() {
    let mut h = with_panel(vec![schematic(DESIGN)], view);
    let session = h.state().session().clone();
    // The design has no USB data lines
    let gone = FindingsFilter::Check("USB-7".to_owned());
    session.apply([Request::Filter(session.focus().scope, gone.into())]);
    settle(&mut h);
    click_group(&mut h, "USB-7");
    assert_eq!(page_filter(&h), None);
    assert!(!has_group(&h, "USB-7"));
}

#[test]
fn the_panel_without_a_project_says_so() {
    let h = with_panel(Vec::new(), no_views);
    h.get_by_label("No project is open");
    assert!(!has_group(&h, "Errors"));
}
