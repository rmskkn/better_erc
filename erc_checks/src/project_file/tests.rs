use super::intent::{
    ConnectorFacts, Debounce, Environment, Intent, UsbRole, UsbUse, absent_connectors,
};
use super::nets::SleepLevel;
use super::rgmii::{DelaySide, RgmiiDelay};
use super::*;
use crate::finding::input_hash;
use crate::{Availability, Ctx, Need};
use erc_analysis::power::RailKind;
use erc_model::{Board, BoardId, Design, Provenance};
use std::path::PathBuf;

const FULL: &str = r#"
[nets."+3V3"]
voltage = 3.3
[nets.VBAT]
voltage = { min = 3.0, max = 4.2, nominal = 3.7 }
[nets.VIN]
voltage = { min = 9, max = 36 }

[derating]
ceramic_capacitor_v = 2.0
resistor_p = 3

[checks]
disabled = ["NAME-5"]
severity = { "I2C-3" = "warning" }

[[waiver]]
fingerprint = "I2C-1:net /SDA|part R5"
input_hash = "in1:0123456789abcdef"
who = "Jane Doe"
date = 2026-11-25
reason = "the pull-up sits on the mating board"
expires = "2027-06-01"

[[waiver]]
fingerprint = "BOM-14:part R9"
board = "b"
who = "Jane Doe"
date = 2026-11-20
reason = "DNP in every variant"
"#;

fn err(text: &str) -> String {
    ProjectFile::parse("b.berc.toml", text)
        .expect_err("refused")
        .to_string()
}

#[test]
fn reads_every_section() {
    let p = ProjectFile::parse("b.berc.toml", FULL).unwrap();
    assert_eq!(p.warnings, Vec::<String>::new());
    let c = &p.config;
    assert_eq!(c.file.as_deref(), Some("b.berc.toml"));
    assert_eq!(c.nets["+3V3"].voltage, Some(NetVoltage::fixed(3.3)));
    let vbat = c.nets["VBAT"].voltage.unwrap();
    assert_eq!((vbat.min, vbat.max, vbat.nominal), (3.0, 4.2, Some(3.7)));
    let vin = c.nets["VIN"].voltage.unwrap();
    assert_eq!((vin.nominal, vin.peak()), (None, 36.0));
    assert_eq!(c.derating.ceramic_capacitor_v, 2.0);
    assert_eq!(c.derating.resistor_p, 3.0);
    assert_eq!(
        c.derating.inductor_isat, 1.3,
        "unset keys keep their default"
    );
    assert!(c.disabled.contains("NAME-5"));
    assert_eq!(c.severity["I2C-3"], Severity::Warning);
    assert_eq!(p.waivers.len(), 2);
    let w = &p.waivers[0];
    assert_eq!(w.fingerprint, "I2C-1:net /SDA|part R5");
    assert_eq!(w.input_hash.as_deref(), Some("in1:0123456789abcdef"));
    assert_eq!(w.date, Time::parse("2026-11-25").unwrap());
    assert_eq!(w.expires, Time::parse("2027-06-01"));
    assert_eq!(p.waivers[1].board.as_deref(), Some("b"));
}

#[test]
fn check_settings_and_drawing_settings() {
    let p = ProjectFile::parse(
        "berc.toml",
        "[drawing.fields]\nhide_defaults = \"always\"\n",
    )
    .unwrap();
    assert_eq!(p.warnings, Vec::<String>::new());
    assert!(p.config.params.contains_key("drawing.fields.hide_defaults"));
    assert!(
        err("[drawing.fields]\nhide_defaults = \"sometimes\"\n")
            .starts_with("b.berc.toml: drawing.fields.hide_defaults: ")
    );
}

#[test]
fn grounds_settings() {
    let p = ProjectFile::parse("berc.toml", "[grounds]\nenclosure = \"metal_chassis\"\n").unwrap();
    assert_eq!(p.warnings, Vec::<String>::new());
    assert_eq!(p.config.params.get("grounds.enclosure"), Some(&2.0));
    assert!(
        err("[grounds]\nenclosure = \"wood\"\n").starts_with("b.berc.toml: grounds.enclosure: ")
    );
}

#[test]
fn i2c_settings() {
    let p = ProjectFile::parse(
        "berc.toml",
        "[i2c]\nbus_speed = \"400k\"\ncable_capacitance = 100\n",
    )
    .unwrap();
    assert_eq!(p.warnings, Vec::<String>::new());
    assert_eq!(p.config.params.get("i2c.bus_speed"), Some(&1.0));
    assert_eq!(p.config.params.get("i2c.cable_capacitance"), Some(&100.0));
    assert!(err("[i2c]\nbus_speed = 400000\n").starts_with("b.berc.toml: i2c.bus_speed: "));
}

#[test]
fn note_colours_are_a_table() {
    let p = ProjectFile::parse(
        "berc.toml",
        "[drawing.note.colour]\ninformation = \"rgb(72, 72, 72)\"\n",
    )
    .unwrap();
    assert_eq!(p.warnings, Vec::<String>::new());
    let c = p.config.colour("drawing.note.colour.information");
    assert_eq!(c.map(|c| (c.r, c.g, c.b)), Some((72, 72, 72)));
    assert_eq!(
        err("[drawing.note.colour]\ncaution = \"amber\"\n"),
        "b.berc.toml: drawing.note.colour.caution: drawing.note.colour.caution takes a colour, rgb(r, g, b), not amber"
    );
}

#[test]
fn unknown_keys_warn() {
    let p = ProjectFile::parse(
        "b.berc.toml",
        "[intent]\nvibration = true\n[derating]\nresistr_p = 2\n[nets.X]\ncolour = 1\n[drawing]\nnope = 1\n[connectors.J1]\nmates = 1\n[later]\n",
    )
    .unwrap();
    assert_eq!(
        p.warnings,
        [
            "b.berc.toml: unknown key `connectors.J1.mates`, ignored",
            "b.berc.toml: unknown key `derating.resistr_p`, ignored",
            "b.berc.toml: unknown key `drawing.nope`, ignored",
            "b.berc.toml: unknown key `intent.vibration`, ignored",
            "b.berc.toml: unknown key `later`, ignored",
            "b.berc.toml: unknown key `nets.X.colour`, ignored",
        ]
    );
}

#[test]
fn errors_name_file_and_key() {
    assert_eq!(
        err("[derating]\nresistor_p = \"2\"\n"),
        "b.berc.toml: derating.resistor_p: a number, not a string"
    );
    assert_eq!(
        err("[derating]\nresistor_p = 0.8\n"),
        "b.berc.toml: derating.resistor_p: a factor from 1 to 10, not 0.8"
    );
    assert_eq!(
        err("[nets.\"+5V\"]\nvoltage = \"5V\"\n"),
        "b.berc.toml: nets.\"+5V\".voltage: volts as a number, or { min, max, nominal }, not a string"
    );
    assert_eq!(
        err("[nets.VIN]\nvoltage = { min = 12, max = 9 }\n"),
        "b.berc.toml: nets.VIN.voltage: min 12 V is above max 9 V"
    );
    assert_eq!(
        err("[nets.VIN]\nvoltage = { min = 9 }\n"),
        "b.berc.toml: nets.VIN.voltage: a range needs both min and max"
    );
    assert_eq!(
        err("[checks.severity]\n\"I2C-3\" = \"loud\"\n"),
        "b.berc.toml: checks.severity.I2C-3: error, warning, suggestion or info, not \"loud\""
    );
    assert_eq!(
        err("[[waiver]]\nfingerprint = \"X-1:part R1\"\nwho = \"a\"\ndate = 2026-11-25\n"),
        "b.berc.toml: waiver[0].reason: missing: a waiver needs fingerprint, who, date and reason"
    );
    assert_eq!(
        err(
            "[[waiver]]\nfingerprint = \"X-1:part R1\"\nwho = \"a\"\nreason = \"r\"\ndate = \"25.11.2026\"\n"
        ),
        "b.berc.toml: waiver[0].date: a date like 2026-11-25, not \"25.11.2026\""
    );
    assert!(err("[nets\n").starts_with("b.berc.toml: not TOML: "));
}

#[test]
fn candidate_names_prefer_the_projects_own() {
    assert_eq!(
        candidate_names("board.kicad_pro"),
        ["board.berc.toml".to_owned(), "berc.toml".to_owned()]
    );
}

#[test]
fn waiver_entry_reads_back() {
    let w = Waiver {
        fingerprint: "RATE-1:part C4".into(),
        board: None,
        input_hash: Some(input_hash(&[("C4.Vworking", "3.3")])),
        who: "Jane \"JD\" Doe".into(),
        date: Time::parse("2026-11-25").unwrap(),
        reason: "derated by the\nsupplier".into(),
        expires: Time::parse("2027-01-31"),
    };
    let text = edit::apply("b.berc.toml", "", &[edit::Edit::AddWaiver(w.clone())]).unwrap();
    let p = ProjectFile::parse("b.berc.toml", &text).unwrap();
    assert_eq!(p.waivers, vec![w]);
}

#[test]
fn input_hash_is_order_free() {
    let a = input_hash(&[("a", "1"), ("b", "2")]);
    assert_eq!(a, input_hash(&[("b", "2"), ("a", "1")]));
    assert_ne!(a, input_hash(&[("a", "1"), ("b", "3")]));
    assert!(a.starts_with("in1:") && a.len() == 20, "{a}");
}

/// docs/project-file.md: its example reads without warnings, and its derating table has every key with its default
#[test]
fn the_docs_page_matches() {
    let page = include_str!("../../../docs/project-file.md");
    let example = page
        .split("## An example\n\n```toml\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("an example block");
    let p = ProjectFile::parse("board.berc.toml", example).unwrap();
    assert_eq!(p.warnings, Vec::<String>::new());
    for k in derating::KEYS {
        let row = format!(
            "| `{}` | {} | {} |",
            k.name,
            show_factor(k.default),
            k.doc.trim()
        );
        assert!(
            page.contains(&row),
            "docs/project-file.md lacks the row {row}"
        );
    }
}

/// A factor as the docs write it: `2.0`, `1.25`
fn show_factor(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{v:.1}")
    } else {
        v.to_string()
    }
}

#[test]
fn parts_lock_path() {
    let f = ProjectFile::parse("b.berc.toml", "[parts]\nlock = \"data/b.lock.toml\"\n").unwrap();
    assert_eq!(f.parts.lock_path(), "data/b.lock.toml");
    assert_eq!(ProjectFile::default().parts.lock_path(), "parts.lock.toml");
    assert_eq!(
        err("[parts]\nlock = \"../other/parts.lock.toml\"\n"),
        "b.berc.toml: parts.lock: a path inside the project directory, not \"../other/parts.lock.toml\""
    );
    assert_eq!(
        err("[parts]\nlock = \"/etc/parts.lock.toml\"\n"),
        "b.berc.toml: parts.lock: a path inside the project directory, not \"/etc/parts.lock.toml\""
    );
}

#[test]
fn report_units_are_read() {
    let f = ProjectFile::parse("b.berc.toml", "[report]\nunits = \"mil\"\n").expect("parses");
    assert_eq!(f.config.units, Some(Units::Mil));
    assert!(f.warnings.is_empty(), "{:?}", f.warnings);
    let none = ProjectFile::parse("b.berc.toml", "").expect("parses");
    assert_eq!(none.config.units, None);
}

#[test]
fn unknown_report_units_are_refused() {
    let e = err("[report]\nunits = \"inch\"\n");
    assert!(e.contains("report.units"), "{e}");
    assert!(e.contains("mm, mil or in"), "{e}");
}

#[test]
fn linked_boards_and_pin_maps() {
    use crate::link::LinkedKind;
    use erc_model::LinkMap;
    let f = ProjectFile::parse(
        "b.berc.toml",
        r#"
[internals.fixture]
project = "../fixture_breakout"
description = "Test fixture breakout"

[internals.sensor]
schematic = "modules/sensor.kicad_sch"

[parts.J1]
internals = "fixture:J9"
map = "reversed"

[parts.J2]
map = { "20" = "1", "19" = "2" }

[parts.J3]
map = "by-number"
"#,
    )
    .unwrap();
    let fixture = &f.config.linked["fixture"];
    assert_eq!(
        (
            fixture.kind,
            fixture.path.as_str(),
            fixture.description.as_str()
        ),
        (
            LinkedKind::Project,
            "../fixture_breakout",
            "Test fixture breakout"
        )
    );
    assert_eq!(f.config.linked["sensor"].kind, LinkedKind::Schematic);
    assert!(f.config.internals.is_empty(), "a linked board is no pinout");
    assert_eq!(f.config.parts["J1"].map, Some(LinkMap::Reversed));
    assert_eq!(
        f.config.parts["J2"].map,
        Some(LinkMap::Table(vec![
            ("19".into(), "2".into()),
            ("20".into(), "1".into())
        ]))
    );
    assert_eq!(f.config.parts["J3"].map, Some(LinkMap::ByNumber));
    assert_eq!(
        err("[internals.m]\nproject = \"/abs/m\"\n"),
        "b.berc.toml: internals.m.project: a path relative to the project directory, not \"/abs/m\""
    );
    assert_eq!(
        err("[internals.m]\nproject = \"m\"\nschematic = \"m.kicad_sch\"\n"),
        "b.berc.toml: internals.m: project or schematic, not both"
    );
    assert_eq!(
        err("[internals.m]\nproject = \"m\"\npins = {}\n"),
        "b.berc.toml: internals.m.pins: a linked board takes only project and description"
    );
    assert_eq!(
        err("[parts.J1]\nmap = \"crossed\"\n"),
        "b.berc.toml: parts.J1.map: by-number, reversed or a table of pins, not \"crossed\""
    );
}

#[test]
fn mates_and_cables() {
    use crate::link::cable::{Cable, CableKind};
    use erc_model::layout::Side;
    use erc_model::{LinkMap, Mate};
    let f = ProjectFile::parse(
        "b.berc.toml",
        r#"
[parts.J1]
mate = "usb-c"

[parts.J2]
cable = { type = "same-side", contacts = ["top", "bottom"] }

[parts.J3]
cable = { type = "opposite-side", contacts = ["top", "top"], sides = ["top", "bottom"] }
"#,
    )
    .unwrap();
    assert_eq!(f.config.parts["J1"].map, Some(LinkMap::Mate(Mate::UsbC)));
    assert_eq!(
        f.config.parts["J2"].cable,
        Some(Cable {
            kind: CableKind::SameSide,
            contacts: [Side::Front, Side::Back],
            sides: None
        })
    );
    assert_eq!(
        f.config.parts["J3"].cable.as_ref().and_then(|c| c.sides),
        Some([Side::Front, Side::Back])
    );
    assert_eq!(
        err("[parts.J1]\nmate = \"usb-a\"\n"),
        "b.berc.toml: parts.J1.mate: usb-c or unkeyed, not \"usb-a\""
    );
    assert_eq!(
        err("[parts.J1]\nmap = \"reversed\"\nmate = \"usb-c\"\n"),
        "b.berc.toml: parts.J1.mate: map or mate, not both"
    );
    assert_eq!(
        err("[parts.J1]\ncable = { type = \"type-a\", contacts = [\"top\", \"top\"] }\n"),
        "b.berc.toml: parts.J1.cable.type: same-side or opposite-side, not \"type-a\""
    );
    assert_eq!(
        err("[parts.J1]\ncable = { type = \"same-side\" }\n"),
        "b.berc.toml: parts.J1.cable: contacts: the contact side of this connector and of the linked one, [\"top\", \"bottom\"]"
    );
    assert_eq!(
        err("[parts.J1]\ncable = { type = \"same-side\", contacts = [\"top\"] }\n"),
        "b.berc.toml: parts.J1.cable.contacts: two sides, this connector's and the linked one's: [\"top\", \"bottom\"]"
    );
    assert_eq!(
        err(
            "[parts.J1]\nmap = \"reversed\"\ncable = { type = \"same-side\", contacts = [\"top\", \"top\"] }\n"
        ),
        "b.berc.toml: parts.J1.cable: a cable gives the pin order: no map or mate beside it"
    );
}

#[test]
fn position_links() {
    use crate::needles::{Origin, PositionDef};
    use erc_model::layout::Side;
    let f = ProjectFile::parse(
        "b.berc.toml",
        r#"
[links.head]
breakout = "fixture_breakout"
board = "dut"
at = [120.0, 80]
rotation = 180
side = "top"
tolerance_mm = 0.2
origin = "aux"
needles = ["TP*", "P?"]

[links.side]
breakout = "b"
board = "dut"
"#,
    )
    .expect("parses");
    assert_eq!(
        f.config.positions["head"],
        PositionDef {
            breakout: "fixture_breakout".into(),
            board: "dut".into(),
            at_mm: (120.0, 80.0),
            rotation_deg: 180.0,
            side: Side::Front,
            tolerance_mm: 0.2,
            origin: Origin::Aux,
            needles: vec!["TP*".into(), "P?".into()],
        }
    );
    let side = &f.config.positions["side"];
    assert_eq!(
        (
            side.at_mm,
            side.side,
            side.tolerance_mm,
            side.needles.as_slice()
        ),
        ((0.0, 0.0), Side::Back, 0.3, ["TP*".to_owned()].as_slice())
    );
    assert!(f.config.sets("links"));
}

#[test]
fn position_link_mistakes() {
    assert_eq!(
        err("[links.head]\nboard = \"dut\""),
        "b.berc.toml: links.head: breakout is missing"
    );
    assert_eq!(
        err("[links.head]\nbreakout = \"b\"\nboard = \"d\"\nside = \"left\""),
        "b.berc.toml: links.head.side: top or bottom, not \"left\""
    );
    assert_eq!(
        err("[links.head]\nbreakout = \"b\"\nboard = \"d\"\nat = [1]"),
        "b.berc.toml: links.head.at: [x, y] in mm, not an array"
    );
    assert_eq!(
        err("[links.head]\nbreakout = \"b\"\nboard = \"d\"\ntolerance_mm = 20"),
        "b.berc.toml: links.head.tolerance_mm: 0 to 10 mm, not 20"
    );
}

fn config(text: &str) -> Config {
    let f = ProjectFile::parse("b.berc.toml", text).expect("parses");
    assert_eq!(f.warnings, Vec::<String>::new());
    f.config
}

#[test]
fn net_currents_kinds_and_speeds() {
    let c = config(
        r#"
[nets."+5V"]
current = "1.5 A"
voltage = 5
[nets.VIN]
current = 2
kind = "external"
[nets.CLK]
speed = "5M"
[nets.SDA]
speed = "400k"
[nets.TX]
speed = "2 Mbit/s"
[nets.RX]
speed = 115200
kind = "analog"
"#,
    );
    assert_eq!(
        c.nets["+5V"],
        NetFacts {
            voltage: Some(NetVoltage::fixed(5.0)),
            current: Some(1.5),
            ..NetFacts::default()
        }
    );
    assert_eq!(
        c.nets["VIN"],
        NetFacts {
            current: Some(2.0),
            kind: Some(NetUse::External),
            ..NetFacts::default()
        }
    );
    let speed = |n: &str| c.nets[n].speed;
    assert_eq!(speed("CLK"), Some(5e6));
    assert_eq!(speed("SDA"), Some(400e3));
    assert_eq!(speed("TX"), Some(2e6));
    assert_eq!(speed("RX"), Some(115_200.0));
    assert_eq!(c.nets["RX"].kind, Some(NetUse::Analog));
}

#[test]
fn net_fact_mistakes() {
    let current = "amperes above 0, a number or a text like \"1.5 A\"";
    for (given, told) in [
        ("\"5 V\"", "\"5 V\""),
        ("\"2 A 1%\"", "\"2 A 1%\""),
        ("0", "0"),
        ("-1", "-1"),
        ("true", "a boolean"),
    ] {
        assert_eq!(
            err(&format!("[nets.X]\ncurrent = {given}\n")),
            format!("b.berc.toml: nets.X.current: {current}, not {told}")
        );
    }
    assert_eq!(
        err("[nets.X]\nkind = \"mains\"\n"),
        "b.berc.toml: nets.X.kind: battery, usb, external or analog, not \"mains\""
    );
    // Milli, not mega
    assert_eq!(
        err("[nets.X]\nspeed = \"5m\"\n"),
        "b.berc.toml: nets.X.speed: hertz or bit/s from 1, a number or a text like \"400k\" or \"5 MHz\", not \"5m\""
    );
}

#[test]
fn intent_and_connectors() {
    let c = config(
        r#"
[intent]
ambient = { min = -20, max = 60.5 }
isolation_voltage = "1.5 kV"
keeps_time = true
field_updatable = true
environment = ["sulfur", "industrial"]
audio = true
debounce = "hardware"
life_years = 7.5
[connectors.J1]
cable_length = "30 cm"
hot_plug = true
contact_current = "500 mA"
rated_voltage = 60
bus_end = false
usb_role = "otg"
usb_uses = ["usb3", "usb2"]
bus_nodes = 32
self_test = true
positive_pin = "2"
[connectors.J2]
cable_length = 0
"#,
    );
    assert_eq!(
        c.intent,
        Intent {
            ambient: Some((-20.0, 60.5)),
            isolation_voltage: Some(1500.0),
            field_updatable: Some(true),
            keeps_time: Some(true),
            environment: Some([Environment::Industrial, Environment::Sulfur].into()),
            audio: Some(true),
            debounce: Some(Debounce::Hardware),
            life_years: Some(7.5),
        }
    );
    assert_eq!(
        c.connectors["J1"],
        ConnectorFacts {
            cable_length: Some(0.3),
            hot_plug: Some(true),
            contact_current: Some(0.5),
            rated_voltage: Some(60.0),
            bus_end: Some(false),
            usb_role: Some(UsbRole::Otg),
            usb_uses: Some([UsbUse::Usb2, UsbUse::Usb3].into()),
            bus_nodes: Some(32),
            self_test: Some(true),
            positive_pin: Some("2".to_owned()),
        }
    );
    assert_eq!(c.connectors["J2"].cable_length, Some(0.0));
}

#[test]
fn intent_and_connector_mistakes() {
    for (text, told) in [
        (
            "[intent]\nambient = 60\n",
            "intent.ambient: a range in °C, { min, max }, not an integer",
        ),
        (
            "[intent]\nambient = { max = 60 }\n",
            "intent.ambient: a range needs both min and max",
        ),
        (
            "[intent]\nambient = { min = 60, max = -20 }\n",
            "intent.ambient: min 60 °C is above max -20 °C",
        ),
        (
            "[intent]\nambient = { min = -300, max = 20 }\n",
            "intent.ambient: at least -273.15 °C, not -300",
        ),
        (
            "[intent]\nisolation_voltage = \"2 A\"\n",
            "intent.isolation_voltage: volts above 0, a number or a text like \"60 V\", not \"2 A\"",
        ),
        (
            "[intent]\nenvironment = [\"marine\"]\n",
            "intent.environment: automotive, industrial, sulfur or vibration, not \"marine\"",
        ),
        (
            "[intent]\nfield_updatable = \"yes\"\n",
            "intent.field_updatable: true or false, not a string",
        ),
        (
            "[connectors.J1]\nbus_nodes = 0\n",
            "connectors.J1.bus_nodes: a whole number from 1, not 0",
        ),
        (
            "[connectors.J1]\ncable_length = \"2 ft\"\n",
            "connectors.J1.cable_length: metres from 0, a number or a text like \"2 m\" or \"30 cm\", not \"2 ft\"",
        ),
        (
            "[connectors.J1]\nhot_plug = 1\n",
            "connectors.J1.hot_plug: true or false, not an integer",
        ),
        (
            "[connectors.J1]\nusb_role = \"dual\"\n",
            "connectors.J1.usb_role: device, host or otg, not \"dual\"",
        ),
        (
            "[connectors.J1]\nusb_uses = \"usb2\"\n",
            "connectors.J1.usb_uses: an array of words, not a string",
        ),
        (
            "[connectors.J1]\nusb_uses = [\"hdmi\"]\n",
            "connectors.J1.usb_uses: usb2, usb3, alternate_mode or sideband, not \"hdmi\"",
        ),
        (
            "[intent]\ndebounce = \"none\"\n",
            "intent.debounce: hardware or software, not \"none\"",
        ),
        (
            "[intent]\nlife_years = 0\n",
            "intent.life_years: a number of years above 0, not 0",
        ),
        (
            "[connectors.J1]\nself_test = \"yes\"\n",
            "connectors.J1.self_test: true or false, not a string",
        ),
        (
            "[connectors.J1]\npositive_pin = 1\n",
            "connectors.J1.positive_pin: a pin number as text, like \"1\", not 1",
        ),
        (
            "[connectors]\nJ1 = 1\n",
            "connectors.J1: a table, not an integer",
        ),
    ] {
        assert_eq!(err(text), format!("b.berc.toml: {told}"));
    }
}

#[test]
fn sleep_levels_and_impedances() {
    let c = config(
        "[nets.INT]\nsleep = \"low\"\n[nets.USB_P]\nimpedance = \"90 Ω\"\n[nets.CS]\nsleep = \"high\"\nimpedance = 50\n",
    );
    assert_eq!(c.nets["INT"].sleep, Some(SleepLevel::Low));
    assert_eq!(c.nets["CS"].sleep, Some(SleepLevel::High));
    assert_eq!(c.nets["USB_P"].impedance, Some(90.0));
    assert_eq!(c.nets["CS"].impedance, Some(50.0));
    assert!(c.sets("nets.sleep") && c.sets("nets.INT.sleep") && !c.sets("nets.INT.impedance"));
    assert_eq!(
        err("[nets.X]\nsleep = \"off\"\n"),
        "b.berc.toml: nets.X.sleep: low or high, not \"off\""
    );
    assert!(
        err("[nets.X]\nimpedance = 0\n").starts_with("b.berc.toml: nets.X.impedance: ohms above 0")
    );
}

#[test]
fn rgmii_delays() {
    let c = config(
        "[parts.U1]\nrgmii_delay = \"phy\"\n[parts.U2]\nrgmii_delay = { tx = \"mac\", rx = \"trace\" }\n[parts.U3]\nvalue = \"X\"\n",
    );
    let both = |tx, rx| Some(RgmiiDelay { tx, rx });
    assert_eq!(
        c.parts["U1"].rgmii_delay,
        both(DelaySide::Phy, DelaySide::Phy)
    );
    assert_eq!(
        c.parts["U2"].rgmii_delay,
        both(DelaySide::Mac, DelaySide::Trace)
    );
    assert!(c.sets("parts.rgmii_delay") && c.sets("parts.U1.rgmii_delay"));
    assert!(!c.sets("parts.U3.rgmii_delay"));
    for bad in ["\"both\"", "{ tx = \"mac\" }", "2"] {
        let told = err(&format!("[parts.U1]\nrgmii_delay = {bad}\n"));
        assert!(
            told.starts_with("b.berc.toml: parts.U1.rgmii_delay"),
            "{told}"
        );
    }
}

#[test]
fn keys_a_need_may_name() {
    let c = config(
        "[nets.\"+5V\"]\ncurrent = 1\n[intent]\nambient = { min = 0, max = 40 }\n[connectors.J1]\nhot_plug = false\n",
    );
    for key in [
        "nets",
        "nets.+5V",
        "nets.+5V.current",
        "nets.\"+5V\".current",
        "nets.current",
        "intent",
        "intent.ambient",
        "connectors",
        "connectors.J1",
        "connectors.J1.hot_plug",
        "connectors.hot_plug",
    ] {
        assert!(c.sets(key), "{key}");
    }
    for key in [
        "nets.+5V.voltage",
        "nets.+3V3.current",
        "nets.voltage",
        "intent.isolation_voltage",
        "connectors.J2",
        "connectors.J1.cable_length",
        "connectors.cable_length",
    ] {
        assert!(!c.sets(key), "{key}");
    }
    assert!(!Config::default().sets("intent"));
}

#[test]
fn overlay_merges_fact_by_fact() {
    let mut c = config(
        "[nets.VIN]\nvoltage = 12\ncurrent = 1\n[intent]\nfield_updatable = true\n[connectors.J1]\nhot_plug = true\n",
    );
    c.part_files.insert("a.toml".into(), "old".into());
    c.part_files.insert("b.toml".into(), "kept".into());
    let mut over = config(
        "[nets.VIN]\ncurrent = 3\n[nets.VBAT]\nkind = \"battery\"\n[intent]\nisolation_voltage = 1500\n[connectors.J1]\ncable_length = 2\n",
    );
    over.part_files.insert("a.toml".into(), "new".into());
    c.overlay(&over);
    assert_eq!(c.nets["VIN"].voltage, Some(NetVoltage::fixed(12.0)));
    assert_eq!(c.nets["VIN"].current, Some(3.0));
    assert_eq!(c.nets["VBAT"].kind, Some(NetUse::Battery));
    assert_eq!(c.intent.field_updatable, Some(true));
    assert_eq!(c.intent.isolation_voltage, Some(1500.0));
    assert_eq!(c.connectors["J1"].hot_plug, Some(true));
    assert_eq!(c.connectors["J1"].cable_length, Some(2.0));
    assert_eq!(c.part_files["a.toml"], "new");
    assert_eq!(c.part_files["b.toml"], "kept");
}

/// The power analysis: a current alone changes nothing, a kind that is a source of power makes a rail
#[test]
fn net_kinds_reach_the_power_analysis() {
    let design = crate::testing::design("ana-26_switch_supply");
    let board = &design.boards[0];
    let index = board
        .nets
        .iter()
        .position(|n| n.name == "/MEAS")
        .expect("the net is on the sheet");
    let net = erc_model::NetId::from_index(index);
    let power = |text: &str| {
        let c = config(text);
        Ctx::new(&design, BoardId(0), None, &c).power().clone()
    };
    let plain = power("");
    let current = power("[nets.\"/MEAS\"]\ncurrent = 1\n");
    assert_eq!(current.rails, plain.rails);
    assert_eq!(current.grounds, plain.grounds);
    let analog = power("[nets.\"/MEAS\"]\nkind = \"analog\"\n");
    assert_eq!(analog.rails, plain.rails);

    let battery = power("[nets.\"/MEAS\"]\nkind = \"battery\"\n");
    let rail = &battery.rails[&net];
    assert_eq!((rail.kind, rail.volts()), (RailKind::Battery, None));
    assert_eq!(
        rail.signals[0].source,
        Provenance::ProjectFile {
            file: "b.berc.toml".into(),
            key: "nets.\"/MEAS\".kind".into()
        }
    );
    let both = power("[nets.\"/MEAS\"]\nkind = \"usb\"\nvoltage = 5\n");
    let rail = &both.rails[&net];
    assert_eq!((rail.kind, rail.volts()), (RailKind::Usb, Some(5.0)));
}

#[test]
fn connectors_no_board_has() {
    let design = crate::testing::design("ana-26_switch_supply");
    let there = &design.boards[0].parts[0].designator;
    let mut c = config("[connectors.J99]\nhot_plug = true\n");
    c.connectors
        .insert(there.clone(), ConnectorFacts::default());
    assert_eq!(
        absent_connectors(&c, &design),
        ["connectors.J99: no board has a part J99"]
    );
}

#[test]
fn availability_follows_the_analyses() {
    const NEEDS: [Need; 5] = [
        Need::Conduction,
        Need::PinRoles,
        Need::PinThresholds,
        Need::PinFunctions,
        Need::PartDb,
    ];
    let c = config("[intent]\nambient = { min = 0, max = 40 }\n");
    let empty = Design::single(Board::default());
    let cx = Ctx::new(&empty, BoardId(0), None, &c);
    for need in NEEDS {
        assert!(
            matches!(cx.availability(need), Availability::Missing { .. }),
            "{need:?}"
        );
    }
    let design = crate::testing::design("ana-26_switch_supply");
    let cx = Ctx::new(&design, BoardId(0), None, &c);
    for need in [
        Need::Conduction,
        Need::PinRoles,
        Need::PinThresholds,
        Need::Project("intent.ambient"),
    ] {
        assert_eq!(cx.availability(need), Availability::Available, "{need:?}");
    }
    assert_eq!(
        cx.availability(Need::Project("nets.current")),
        Availability::Missing {
            why: "b.berc.toml does not set `nets.current`".into()
        }
    );
}

/// A project directory of its own under the system's temporary directory, gone at the end of the test
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("berc-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(part_files::DIR)).unwrap();
        Scratch(dir)
    }

    fn part(&self, name: &str, text: &str) {
        std::fs::write(self.0.join(part_files::DIR).join(name), text).unwrap();
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

#[test]
fn part_files_are_read() {
    let dir = Scratch::new("part-files");
    dir.part("buck.toml", "a = 1\n");
    dir.part("board.parts.lock.toml", "the snapshot, not a part file");
    dir.part(".hidden.toml", "");
    dir.part("notes.md", "");
    std::fs::create_dir(dir.0.join("parts/folder.toml")).unwrap();
    let mut c = Config::default();
    c.read_paths(&dir.0).unwrap();
    let read: Vec<(&str, &str)> = c
        .part_files
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    assert_eq!(read, [("buck.toml", "a = 1\n")]);

    let mut none = Config::default();
    none.read_paths(&dir.0.join("parts")).unwrap();
    assert!(none.part_files.is_empty(), "no parts directory there");
}

#[test]
fn part_files_have_limits() {
    let dir = Scratch::new("part-files-large");
    let large = std::fs::File::create(dir.0.join("parts/large.toml")).unwrap();
    large.set_len(FILE_SIZE_BYTES_MAX + 1).unwrap();
    let e = Config::default().read_paths(&dir.0).unwrap_err();
    assert!(e.starts_with("parts: "), "{e}");
    assert!(e.ends_with("large.toml: larger than 4 MiB"), "{e}");

    let dir = Scratch::new("part-files-many");
    for i in 0..=part_files::FILES_MAX {
        dir.part(&format!("p{i}.toml"), "");
    }
    let e = Config::default().read_paths(&dir.0).unwrap_err();
    assert!(e.ends_with("more than 256 part files"), "{e}");
}
