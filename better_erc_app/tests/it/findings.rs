//! The Findings view on the test schematics.

use crate::support::{app, no_views, options, schematic, settle};
use better_erc::workspace::Scope;
use better_erc_app::BetterErcApp;
use better_erc_app::session::Request;
use better_erc_app::views::FindingsView;
use egui::OutputCommand;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::path::{Path, PathBuf};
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

type App = Harness<'static, BetterErcApp>;

fn view() -> Layout {
    Layout::tabs_of(vec![Box::<FindingsView>::default()])
}

fn findings(name: &str) -> App {
    app(options(vec![schematic(name)], view))
}

/// A copy of a test schematic with a project file of its own
fn copy(name: &str, scratch: &str, project_file: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("findings")
        .join(scratch);
    std::fs::create_dir_all(&dir).unwrap();
    let to = dir.join(name).with_extension("kicad_sch");
    std::fs::copy(schematic(name), &to).unwrap();
    std::fs::write(to.with_extension("berc.toml"), project_file).unwrap();
    to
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
    h.get_by_label("152 of 155");
}

#[test]
fn a_filter_that_hides_all_can_be_cleared() {
    let mut h = findings(DESIGN);
    filter(&mut h, "no such thing");
    h.get_by_label("No finding matches the filters");
    h.snapshot("findings_filtered_out");
    h.get_by_label("Clear the filters").click();
    settle(&mut h);
    h.get_by_label("155 of 155");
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
fn waive_is_off_and_says_why() {
    let mut h = findings(DESIGN);
    let waive = h.get_by_label("Waive…");
    assert!(waive.accesskit_node().is_disabled());
    waive.hover();
    h.run();
    h.get_by_label_contains("The app does not change the project file yet");
}

#[test]
fn nothing_open_is_no_empty_list() {
    let h = app(options(Vec::new(), view));
    h.get_by_label("No project is open");
    let h = app(options(Vec::new(), no_views));
    assert!(h.query_by_label("No project is open").is_none());
}
