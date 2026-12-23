//! The power state picker (APP-9) and the states of the project file (NET-8).

use crate::support::{app, copy, nets_view, options, schematic, settle, settle_until};
use better_erc::analysis::power_states::Level;
use better_erc::workspace::Snapshot;
use better_erc_app::BetterErcApp;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const DESIGN: &str = "i2c-11_device_off_on_live_bus";

#[test]
fn a_power_state_applies_to_the_views() {
    let mut options = options(vec![schematic(DESIGN)], nets_view);
    options.shell = options.shell.slot_panels(true, true);
    let mut h = app(options);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num3);
    settle(&mut h);
    let session = h.state().session().clone();
    let project = session.workspace().projects()[0].name.clone();
    let snapshot = session.workspace().snapshot(&project).unwrap();
    let state = snapshot.power_states()[1].to_owned();
    h.get_by_value("Everything on").click();
    settle(&mut h);
    h.get_by_label(&state).click();
    settle(&mut h);
    assert_eq!(session.workspace().power_state(&project), Some(state));
    assert!(h.query_all_by_label("supply off").count() > 0);
    h.snapshot("power_state");
}

/// USB feeds U1, which makes +3V3; the MCU switches +3V3_SENS from it
const SENSORS: &str = "i2c-11_sensors_on_second_sheet/i2c-11_sensors_on_second_sheet";
const SLEEP: &str =
    "[power_states.sleep]\noff = [\"+3V3_SENS\"]\nvoltages = { \"+3V3\" = 1.8 }\n";
const NAME_FIELD: &str = "Name of the power state";

fn open(paths: Vec<PathBuf>) -> Harness<'static, BetterErcApp> {
    let mut options = options(paths, nets_view);
    options.shell = options.shell.slot_panels(true, true);
    app(options)
}

/// The app on a copy of the sensors design with this project file, and the file
fn open_copy(scratch: &str, project_file: &str) -> (Harness<'static, BetterErcApp>, PathBuf) {
    let path = copy(SENSORS, scratch, project_file);
    let file = path.with_extension("berc.toml");
    (open(vec![path]), file)
}

fn snapshot(h: &Harness<'static, BetterErcApp>) -> Arc<Snapshot> {
    let workspace = h.state().session().workspace();
    workspace.snapshot(&workspace.projects()[0].name).unwrap()
}

fn has_state(h: &Harness<'static, BetterErcApp>, name: &str) -> bool {
    snapshot(h).power_states().contains(&name)
}

fn open_picker(h: &mut Harness<'static, BetterErcApp>, shown: &str) {
    h.get_by_value(shown).click();
    settle(h);
}

fn click(h: &mut Harness<'static, BetterErcApp>, label: &str) {
    h.get_by_label(label).click();
    settle(h);
}

fn enter(h: &mut Harness<'static, BetterErcApp>, field: &str, text: &str) {
    h.get_by_label(field).focus();
    h.run();
    h.get_by_label(field).type_text(text);
    h.run();
    h.key_press(Key::Enter);
    settle(h);
}

#[test]
fn a_state_is_named_in_the_project_file_and_removed() {
    let (mut h, file) = open_copy("states-new", "");
    open_picker(&mut h, "Everything on");
    click(&mut h, "New state…");
    enter(&mut h, NAME_FIELD, "sleep");
    click(&mut h, "+3V3_SENS is off");
    enter(&mut h, "Voltage of +3V3", "1.8");
    h.snapshot("power_state_new");
    click(&mut h, "Save");
    settle_until(&mut h, "the reload", |h| has_state(h, "sleep"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), SLEEP);
    open_picker(&mut h, "Everything on");
    click(&mut h, "Edit sleep…");
    click(&mut h, "Remove…");
    click(&mut h, "Remove state");
    settle_until(&mut h, "the reload", |h| !has_state(h, "sleep"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "");
}

#[test]
fn a_state_of_the_project_file_applies_and_shows_what_is_unknown() {
    let (mut h, _) = open_copy("states-given", SLEEP);
    open_picker(&mut h, "Everything on");
    click(&mut h, "sleep");
    let session = h.state().session().clone();
    let project = session.workspace().projects()[0].name.clone();
    let chosen = session.workspace().power_state(&project);
    assert_eq!(chosen.as_deref(), Some("sleep"));
    let snapshot = snapshot(&h);
    let circuit = &snapshot.circuits[0];
    let state = circuit.state(Some("sleep")).unwrap();
    let net = |name: &str| circuit.on().net_by_name(name).unwrap();
    assert_eq!(state.level(net("+3V3_SENS")), Some(Level::Off));
    assert_eq!(state.level(net("+3V3")), Some(Level::On));
    assert_eq!(state.voltage(net("+3V3")).map(|v| v.nominal), Some(1.8));
    // The state does not name what feeds +3V3
    let sources = circuit.analyses.power_states.sources.iter();
    for source in sources.flat_map(|s| &s.nets) {
        assert_eq!(state.level(*source), Some(Level::Unknown));
    }
    h.snapshot("power_state_given");
}

#[test]
fn a_name_that_is_taken_cannot_be_saved() {
    let (mut h, file) = open_copy("states-taken", SLEEP);
    open_picker(&mut h, "Everything on");
    click(&mut h, "New state…");
    enter(&mut h, NAME_FIELD, "sleep");
    click(&mut h, "+3V3_SENS is off");
    h.get_by_label("The project file has a state sleep already");
    assert!(h.get_by_label("Save").accesskit_node().is_disabled());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), SLEEP);
}

#[test]
fn a_text_that_is_no_voltage_is_refused_in_the_dialog() {
    let (mut h, file) = open_copy("states-wrong", "");
    open_picker(&mut h, "Everything on");
    click(&mut h, "New state…");
    enter(&mut h, NAME_FIELD, "sleep");
    click(&mut h, "+3V3_SENS is off");
    enter(&mut h, "Voltage of +3V3", "three");
    h.get_by_label_contains("\"three\" is not a number of volts");
    enter(&mut h, "Another net for the power state", "NO_SUCH_NET");
    h.get_by_label("The project's boards have no net NO_SUCH_NET");
    click(&mut h, "Cancel");
    assert!(h.query_by_label("Save").is_none());
    assert!(!file.exists());
}

#[test]
fn an_edit_of_a_file_that_changed_is_refused_with_the_reason() {
    let (mut h, file) = open_copy("states-changed", "# old\n");
    open_picker(&mut h, "Everything on");
    click(&mut h, "New state…");
    enter(&mut h, NAME_FIELD, "sleep");
    click(&mut h, "+3V3_SENS is off");
    std::fs::write(&file, "# new\n").unwrap();
    click(&mut h, "Save");
    settle_until(&mut h, "the message", |h| {
        h.query_by_label_contains("changed since it was read")
            .is_some()
    });
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "# new\n");
}

#[test]
fn an_empty_design_has_no_rail_to_state() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("copies/states-empty");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("empty.kicad_sch");
    let text = r#"(kicad_sch (version 20231120) (generator "eeschema") (generator_version "8.0")
  (uuid "b1c12000-0000-4000-8000-0000000009ff") (paper "A4") (lib_symbols)
  (sheet_instances (path "/" (page "1"))))
"#;
    std::fs::write(&path, text).unwrap();
    let mut h = open(vec![path]);
    open_picker(&mut h, "Everything on");
    h.get_by_label("No other state");
    click(&mut h, "New state…");
    h.get_by_label("The design has no rail: name a net below.");
    assert!(h.get_by_label("Save").accesskit_node().is_disabled());
}

#[test]
fn without_a_project_the_picker_is_off() {
    let h = open(Vec::new());
    let picker = h.get_by_value("Everything on");
    assert!(picker.accesskit_node().is_disabled());
}
