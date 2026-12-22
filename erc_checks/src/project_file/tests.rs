use super::*;
use crate::finding::input_hash;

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
        "[intent]\nvibration = true\n[derating]\nresistr_p = 2\n[nets.X]\ncurrent = 1\n[drawing]\nnope = 1\n",
    )
    .unwrap();
    assert_eq!(
        p.warnings,
        [
            "b.berc.toml: unknown key `derating.resistr_p`, ignored",
            "b.berc.toml: unknown key `drawing.nope`, ignored",
            "b.berc.toml: unknown key `intent`, ignored",
            "b.berc.toml: unknown key `nets.X.current`, ignored",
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
    let text = waiver::entry_text(&w);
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
board = "b153b"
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
            board: "b153b".into(),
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
