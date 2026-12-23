//! Edits of a project file: what they write, what they leave as it is, and when they are refused.

use erc_checks::link::LinkedKind;
use erc_checks::project_file::edit::{Edit, EditError, Link, Seen, apply};
use erc_checks::project_file::nets::NetVoltage;
use erc_checks::project_file::power_states::PowerStateDef;
use erc_checks::project_file::waiver::Waiver;
use erc_checks::project_file::{ProjectFile, load, write};
use erc_model::Time;
use std::collections::BTreeMap;
use std::path::PathBuf;

const FILE: &str = "board.berc.toml";

/// Comments in every place, odd spacing, nets apart from each other
const TEXT: &str = "\
# The sensor board

# measured on the bench
[nets.\"+3V3\"]
voltage   = 3.3 # at 25 °C
current = \"1.5 A\"

[derating]
resistor_p = 2.5

# the old accumulator
[nets.VBAT]
voltage = { min = 3.0, max = 4.2 }

# J. looks at these

# only on the first build
[[waiver]]
fingerprint = \"RAIL-1:net /EN|part U3\"
who = \"Jane Doe\"
date = 2026-11-25
reason = \"fitted with its supply\"
# the end
";

fn edited(text: &str, edit: Edit) -> String {
    let out = apply(FILE, text, std::slice::from_ref(&edit)).unwrap();
    assert_eq!(
        apply(FILE, &out, &[edit])
            .ok()
            .filter(|again| *again != out),
        None,
        "the same edit again changes nothing or is refused"
    );
    out
}

fn volts(net: &str, voltage: Option<NetVoltage>) -> Edit {
    Edit::NetVoltage {
        net: net.to_owned(),
        voltage,
    }
}

fn waiver(fingerprint: &str) -> Waiver {
    Waiver {
        fingerprint: fingerprint.to_owned(),
        board: None,
        input_hash: Some("in1:0123".to_owned()),
        who: "Jane \"JD\" Doe".to_owned(),
        date: Time::parse("2026-12-01").unwrap(),
        reason: "mates with a pull-up".to_owned(),
        expires: Time::parse("2027-06-01"),
    }
}

#[test]
fn a_changed_value_keeps_everything_around_it() {
    let out = edited(TEXT, volts("+3V3", Some(NetVoltage::fixed(3.0))));
    assert_eq!(out, TEXT.replace("= 3.3 #", "= 3.0 #"));
}

#[test]
fn a_value_that_is_there_already_leaves_the_text_as_it_is() {
    let range = NetVoltage {
        nominal: None,
        min: 3.0,
        max: 4.2,
    };
    assert_eq!(edited(TEXT, volts("VBAT", Some(range))), TEXT);
}

#[test]
fn a_new_net_goes_below_the_last_comment() {
    let range = NetVoltage {
        nominal: Some(5.0),
        min: 4.5,
        max: 5.5,
    };
    let out = edited(TEXT, volts("+5V", Some(range)));
    let new = "\n[nets.\"+5V\"]\nvoltage = { min = 4.5, max = 5.5, nominal = 5.0 }\n";
    assert_eq!(out, format!("{TEXT}{new}"));
}

#[test]
fn a_cleared_voltage_leaves_the_other_facts_of_the_net() {
    let out = edited(TEXT, volts("+3V3", None));
    assert_eq!(out, TEXT.replace("voltage   = 3.3 # at 25 °C\n", ""));
    let out = edited(TEXT, volts("VBAT", None));
    let table = "# the old accumulator\n[nets.VBAT]\nvoltage = { min = 3.0, max = 4.2 }\n\n";
    assert_eq!(out, TEXT.replace(table, ""));
}

#[test]
fn clearing_what_is_not_there_is_refused() {
    for net in ["+1V8", "GND"] {
        let e = apply(FILE, TEXT, &[volts(net, None)]).unwrap_err();
        assert!(matches!(e, EditError::NotThere { .. }), "{e}");
    }
}

#[test]
fn a_waiver_is_added_and_taken_back() {
    let w = waiver("I2C-1:net /SDA|part R5");
    let out = edited_once(TEXT, Edit::AddWaiver(w.clone()));
    assert!(out.starts_with(TEXT), "{out}");
    let file = ProjectFile::parse(FILE, &out).unwrap();
    assert_eq!(file.waivers[1], w);
    let back = Edit::RemoveWaiver {
        fingerprint: w.fingerprint,
        board: None,
    };
    // The comment at the end stays
    assert_eq!(edited(&out, back), TEXT);
}

fn edited_once(text: &str, edit: Edit) -> String {
    apply(FILE, text, &[edit]).unwrap()
}

#[test]
fn a_removed_table_leaves_the_comments_that_are_not_about_it() {
    let edit = Edit::RemoveWaiver {
        fingerprint: "RAIL-1:net /EN|part U3".to_owned(),
        board: None,
    };
    let out = edited(TEXT, edit);
    assert!(out.contains("# J. looks at these\n"), "{out}");
    assert!(!out.contains("# only on the first build"), "{out}");
    assert!(out.ends_with("# the end\n"), "{out}");
}

#[test]
fn a_file_of_comments_keeps_them_on_top() {
    let out = edited("# mine\n", volts("VCC", Some(NetVoltage::fixed(5.0))));
    assert_eq!(out, "# mine\n\n[nets.VCC]\nvoltage = 5.0\n");
    let out = edited("", volts("VCC", Some(NetVoltage::fixed(5.0))));
    assert_eq!(out, "[nets.VCC]\nvoltage = 5.0\n");
}

#[test]
fn inline_tables_and_dotted_keys_are_edited_in_their_form() {
    let text = "nets = { VCC = { voltage = 5 } }\nwaiver = []\n";
    let out = edited(text, volts("VDD", Some(NetVoltage::fixed(3.3))));
    let nets = ProjectFile::parse(FILE, &out).unwrap().config.nets;
    assert_eq!(nets["VDD"].voltage, Some(NetVoltage::fixed(3.3)));
    assert_eq!(nets["VCC"].voltage, Some(NetVoltage::fixed(5.0)));
    let out = edited_once(&out, Edit::AddWaiver(waiver("NAME-1:net A")));
    assert_eq!(ProjectFile::parse(FILE, &out).unwrap().waivers.len(), 1);
    let out = edited(
        "nets.VCC.voltage = 5\n",
        volts("VCC", Some(NetVoltage::fixed(4.0))),
    );
    assert_eq!(out, "nets.VCC.voltage = 4.0\n");
}

#[test]
fn line_ends_of_windows_stay() {
    let text = "[nets.VCC]\r\nvoltage = 5.0\r\n";
    let out = edited(text, volts("VDD", Some(NetVoltage::fixed(3.3))));
    assert_eq!(out, format!("{text}\r\n[nets.VDD]\r\nvoltage = 3.3\r\n"));
}

#[test]
fn a_power_state_is_added_changed_and_removed() {
    let state = |off: &[&str], volts: &[(&str, f64)]| PowerStateDef {
        off: off.iter().map(|n| (*n).to_owned()).collect(),
        voltages: volts
            .iter()
            .map(|(n, v)| ((*n).to_owned(), NetVoltage::fixed(*v)))
            .collect(),
    };
    let set = |state| Edit::PowerState {
        name: "sleep".to_owned(),
        state,
    };
    let first = state(&["+3V3_SENS"], &[("+3V3", 1.8)]);
    let out = edited(TEXT, set(Some(first.clone())));
    let new = "\n[power_states.sleep]\noff = [\"+3V3_SENS\"]\nvoltages = { \"+3V3\" = 1.8 }\n";
    assert_eq!(out, format!("{TEXT}{new}"));
    let read = |text: &str| ProjectFile::parse(FILE, text).unwrap().config.power_states;
    assert_eq!(read(&out)["sleep"], first);
    let second = state(&["+5V", "VBUS"], &[]);
    let out = edited(&out, set(Some(second.clone())));
    assert_eq!(read(&out)["sleep"], second);
    assert_eq!(edited(&out, set(None)), TEXT);
    let both = state(&["+5V"], &[("+5V", 5.0)]);
    let e = apply(FILE, TEXT, &[set(Some(both))]).unwrap_err();
    assert!(matches!(e, EditError::Invalid(_)), "{e}");
}

#[test]
fn a_design_is_linked_to_connectors() {
    let link = |path: &str| {
        Edit::Link(Link {
            name: "sensor".to_owned(),
            kind: LinkedKind::Project,
            path: path.to_owned(),
            connectors: BTreeMap::from([
                ("J1".to_owned(), Some("J2".to_owned())),
                ("J4".to_owned(), None),
            ]),
        })
    };
    let out = edited(TEXT, link("../sensor/sensor.kicad_pro"));
    let config = ProjectFile::parse(FILE, &out).unwrap().config;
    assert_eq!(config.linked["sensor"].path, "../sensor/sensor.kicad_pro");
    assert_eq!(config.parts["J1"].internals.as_deref(), Some("sensor:J2"));
    assert_eq!(config.parts["J4"].internals.as_deref(), Some("sensor"));
    let e = apply(FILE, TEXT, &[link("/abs/sensor.kicad_pro")]).unwrap_err();
    assert!(matches!(e, EditError::Invalid(_)), "{e}");
}

fn scratch(test: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("project_file_edit-{test}"));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_file_is_made_and_then_written_only_as_it_was_read() {
    let dir = scratch("write");
    let edit = [volts("VCC", Some(NetVoltage::fixed(5.0)))];
    let path = write(&dir, "board.kicad_pro", &Seen::Absent, &edit).unwrap();
    assert_eq!(path, dir.join(FILE));
    // Made for a design without a project file, which it has now
    let e = write(&dir, "board.kicad_pro", &Seen::Absent, &edit).unwrap_err();
    assert!(matches!(e, EditError::Changed { .. }), "{e}");
    let seen = load(&dir, FILE).unwrap().seen;
    std::fs::write(&path, "# mine\n").unwrap();
    let e = write(&dir, "board.kicad_pro", &seen, &edit).unwrap_err();
    assert!(matches!(e, EditError::Changed { .. }), "{e}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "# mine\n");
    let seen = load(&dir, FILE).unwrap().seen;
    write(&dir, "board.kicad_pro", &seen, &edit).unwrap();
    // Nothing is left beside it
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
}

#[test]
fn a_voltage_reads_back_what_it_writes() {
    for text in ["3.3 V", "-5 V", "3 to 4.2 V", "3.7 V (3 to 4.2 V)"] {
        let v: NetVoltage = text.parse().unwrap();
        assert_eq!(v.to_string(), text);
    }
    assert_eq!("3.3".parse(), Ok(NetVoltage::fixed(3.3)));
    for text in ["", "3.3 mV", "4 to 3", "5 (3 to 4)", "NaN", "3 to"] {
        assert!(text.parse::<NetVoltage>().is_err(), "{text}");
    }
}
