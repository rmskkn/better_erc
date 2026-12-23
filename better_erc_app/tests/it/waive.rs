//! Waiving a finding from the Findings page (CFG-3).

use crate::support::{app, copy, options, settle, settle_until};
use better_erc::checks::project_file::waiver::Waiver;
use better_erc::workspace::Snapshot;
use better_erc_app::BetterErcApp;
use better_erc_app::views::FindingsView;
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ve_app::Layout;

const DESIGN: &str = "i2c-11_device_off_on_live_bus";
const LINKED: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";
/// The start of the message of the design's I2C-11 finding
const I2C_11: &str = "I2C bus /A_I2C: +3V3_SENS is off";
const FINGERPRINT: &str = "I2C-11:net +3V3_SENS|net /A_SCL|net /A_SDA";
/// A waiver of it that ran out
const EXPIRED: &str = r#"[[waiver]]
fingerprint = "I2C-11:net +3V3_SENS|net /A_SCL|net /A_SDA"
who = "Jane Doe"
date = 2026-11-01
reason = "Only on the first samples"
expires = 2026-11-30
"#;

const REASON: &str = "Reason of the waiver";
const WHO: &str = "Who accepts the finding";
const LAST_DAY: &str = "Last day of the waiver";
const WHY: &str = "The sensor's pins tolerate 3.6 V without a supply";

type App = Harness<'static, BetterErcApp>;

fn view() -> Layout {
    Layout::tabs_of(vec![Box::<FindingsView>::default()])
}

/// The app on the design file, the finding whose message has `text` open
fn open(path: PathBuf, text: &str) -> App {
    let mut h = app(options(vec![path], view));
    h.get_by_role(Role::TextInput).focus();
    h.run();
    h.get_by_role(Role::TextInput).type_text(text);
    settle(&mut h);
    h
}

/// The app on a copy of the design with this project file, its I2C-11 finding open
fn open_copy(scratch: &str, project_file: &str) -> (App, PathBuf) {
    let path = copy(DESIGN, scratch, project_file);
    let file = path.with_extension("berc.toml");
    (open(path, I2C_11), file)
}

fn click(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

/// Types `text` in place of what the field has: the name is at first that of this machine's git
fn fill(h: &mut App, field: &str, text: &str) {
    // The tooltip of a button says its name again
    h.remove_cursor();
    h.get_by_label(field).focus();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.key_press(Key::Backspace);
    h.run();
    if !text.is_empty() {
        h.get_by_label(field).type_text(text);
    }
    settle(h);
}

/// Hovers the button that writes the waiver, which is off
fn hover_off(h: &mut App) {
    let waive = h.get_by_label("Waive");
    assert!(waive.accesskit_node().is_disabled());
    waive.hover();
    h.run();
}

/// Clicks a button that writes the project file: it is off in the next frame, so a second click asks for nothing
fn click_once(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    h.step();
    h.remove_cursor();
    h.step();
    assert!(is_off(h, label), "{label} is on while the file is written");
}

fn is_off(h: &App, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().is_disabled()
}

fn snapshot(h: &App) -> Option<Arc<Snapshot>> {
    let workspace = h.state().session().workspace();
    workspace.snapshot(&workspace.projects()[0].name)
}

/// The waivers of the project file as the app has read it
fn waivers(h: &App) -> Vec<Waiver> {
    let file = snapshot(h).and_then(|s| s.project_file.clone());
    file.map(|f| f.waivers.clone()).unwrap_or_default()
}

/// Whether the finding that `waiver` names is waived
fn applies(h: &App, waiver: &Waiver) -> bool {
    let snapshot = snapshot(h).unwrap();
    let Ok(run) = &snapshot.run else {
        return false;
    };
    let findings = &run.report.findings;
    findings.iter().any(|f| {
        f.fingerprint == waiver.fingerprint && f.waiver.as_ref().is_some_and(|w| w.applied())
    })
}

fn read(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap()
}

#[test]
fn a_finding_is_waived_in_the_project_file_and_the_waiver_removed() {
    let (mut h, file) = open_copy("waive-set", "");
    click(&mut h, "Waive…");
    fill(&mut h, REASON, WHY);
    fill(&mut h, WHO, "Jane Doe");
    fill(&mut h, LAST_DAY, "2099-12-31");
    h.snapshot("waive_form");
    click_once(&mut h, "Waive");
    settle_until(&mut h, "the reload", |h| !waivers(h).is_empty());

    let text = read(&file);
    for line in [
        format!("fingerprint = \"{FINGERPRINT}\""),
        format!("reason = \"{WHY}\""),
        "who = \"Jane Doe\"".to_owned(),
        "expires = 2099-12-31".to_owned(),
    ] {
        assert!(text.contains(&line), "{line} in {text}");
    }
    assert!(applies(&h, &waivers(&h)[0]));
    assert!(h.query_by_label(REASON).is_none(), "the form is closed");

    click(&mut h, "Waived 1");
    h.get_by_label_contains(", until 2099-12-31: The sensor's pins");
    assert!(h.query_by_label("Waive…").is_none(), "it is waived already");
    click_once(&mut h, "Remove waiver");
    settle_until(&mut h, "the reload", |h| waivers(h).is_empty());
    assert_eq!(read(&file), "");
}

#[test]
fn the_form_says_what_it_lacks() {
    let (mut h, file) = open_copy("waive-lacks", "");
    click(&mut h, "Waive…");
    fill(&mut h, WHO, "");
    hover_off(&mut h);
    h.get_by_label_contains("Say first why the finding is accepted");
    fill(&mut h, REASON, WHY);
    hover_off(&mut h);
    h.get_by_label_contains("Say first who accepts the finding");
    fill(&mut h, WHO, "Jane Doe");
    fill(&mut h, LAST_DAY, "2020-01-31");
    // Another field has the keyboard: the day is typed
    h.get_by_label(REASON).focus();
    settle(&mut h);
    h.get_by_label_contains("2020-01-31 is over");
    h.snapshot("waive_form_wrong_day");
    fill(&mut h, LAST_DAY, "");
    assert!(!h.get_by_label("Waive").accesskit_node().is_disabled());

    click(&mut h, "Cancel");
    assert!(h.query_by_label(REASON).is_none(), "the form is closed");
    assert!(!file.exists());
}

#[test]
fn a_refused_waiver_says_why_and_keeps_what_was_typed() {
    let (mut h, file) = open_copy("waive-changed", "# old\n");
    click(&mut h, "Waive…");
    fill(&mut h, REASON, WHY);
    fill(&mut h, WHO, "Jane Doe");
    std::fs::write(&file, "# new\n").unwrap();
    click_once(&mut h, "Waive");
    settle_until(&mut h, "the message", |h| {
        h.query_by_label_contains("changed since it was read")
            .is_some()
    });
    assert_eq!(read(&file), "# new\n");
    assert_eq!(h.get_by_label(REASON).value().as_deref(), Some(WHY));
    // The file is read again: the next click writes
    settle_until(&mut h, "the reload", |h| !is_off(h, "Waive"));
    click(&mut h, "Waive");
    settle_until(&mut h, "the waiver", |h| !waivers(h).is_empty());
    assert!(read(&file).starts_with("# new\n"));
}

#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_written_leaves_the_form_on() {
    use std::os::unix::fs::PermissionsExt;
    let (mut h, file) = open_copy("waive-read-only", "");
    click(&mut h, "Waive…");
    fill(&mut h, REASON, WHY);
    fill(&mut h, WHO, "Jane Doe");
    let dir = file.parent().unwrap();
    let allow = |mode| std::fs::set_permissions(dir, PermissionsExt::from_mode(mode)).unwrap();
    allow(0o555);
    click_once(&mut h, "Waive");
    settle_until(&mut h, "the refusal", |h| !is_off(h, "Waive"));
    allow(0o755);
    assert!(!file.exists());
    assert_eq!(h.get_by_label(REASON).value().as_deref(), Some(WHY));
}

#[test]
fn an_expired_waiver_is_given_again() {
    let (mut h, _) = open_copy("waive-again", EXPIRED);
    h.get_by_label_contains("The waiver has expired. Waived by Jane Doe");
    click(&mut h, "Waive again…");
    let reason = h.get_by_label(REASON).value();
    assert_eq!(reason.as_deref(), Some("Only on the first samples"));
    fill(&mut h, WHO, "Jane Doe");
    click(&mut h, "Waive");
    settle_until(&mut h, "the reload", |h| {
        waivers(h).first().is_some_and(|w| w.expires.is_none())
    });
    let written = waivers(&h);
    assert_eq!(written.len(), 1, "the expired one is gone: {written:?}");
    assert!(applies(&h, &written[0]));
}

#[test]
fn a_waiver_on_linked_boards_names_its_board() {
    let path = copy(LINKED, "waive-linked", "");
    let mut h = open(path, "C4 and sensor/C1) next to");
    let before = waivers(&h).len();
    click(&mut h, "Waive…");
    fill(&mut h, REASON, "Both boards need their own");
    fill(&mut h, WHO, "Jane Doe");
    click(&mut h, "Waive");
    settle_until(&mut h, "the reload", |h| waivers(h).len() > before);
    let written = waivers(&h).pop().unwrap();
    assert!(written.board.is_some());
    assert!(applies(&h, &written));
}

#[test]
fn without_a_project_there_is_nothing_to_waive() {
    let h = app(options(Vec::new(), view));
    assert!(h.query_by_label("Waive…").is_none());
}
