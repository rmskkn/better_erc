use super::*;
use erc_model::part_data::{Figure, McuPins, PartData};
use erc_model::{Board, DirFiles, ImportOptions, Provenance, Rank};
use std::fmt::Write as _;
use std::path::Path;

/// A part of a test board: designator, library id, value, description and pins (name, type, net)
type Row<'a> = (
    &'a str,
    &'a str,
    &'a str,
    &'a str,
    &'a [(&'a str, &'a str, &'a str)],
);

fn schematic(file: &str) -> Board {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    let imported =
        erc_kicad::project::read(&DirFiles(dir), file, &ImportOptions::default()).unwrap();
    imported.design.boards.into_iter().next().unwrap()
}

/// A board from a netlist of `parts`; every part has a library symbol of its own but the two-terminal ones
fn board(parts: &[Row]) -> Board {
    let (mut comps, mut libs) = (String::new(), String::new());
    let mut nets: BTreeMap<&str, String> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for (designator, lib_id, value, description, pins) in parts {
        let (lib, name) = lib_id.split_once(':').unwrap();
        write!(
            comps,
            r#"(comp (ref "{designator}") (value "{value}")
              (libsource (lib "{lib}") (part "{name}") (description "{description}"))
              (sheetpath (names "/") (tstamps "/")) (tstamps "{designator}"))"#
        )
        .unwrap();
        let mut rows = String::new();
        for (i, (pin, etype, net)) in pins.iter().enumerate() {
            let number = i + 1;
            write!(
                rows,
                r#"(pin (num "{number}") (name "{pin}") (type "{etype}"))"#
            )
            .unwrap();
            write!(
                nets.entry(*net).or_default(),
                r#"(node (ref "{designator}") (pin "{number}") (pintype "{etype}"))"#
            )
            .unwrap();
        }
        if seen.insert(*lib_id) {
            write!(
                libs,
                r#"(libpart (lib "{lib}") (part "{name}") (description "{description}") (pins {rows}))"#
            )
            .unwrap();
        }
    }
    let nets: String = nets
        .iter()
        .enumerate()
        .map(|(i, (name, nodes))| format!(r#"(net (code "{}") (name "{name}") {nodes})"#, i + 1))
        .collect();
    let text = format!(
        r#"(export (version "E") (design (source "t.kicad_sch") (tool "Eeschema 8.0.9"))
        (components {comps}) (libparts {libs}) (nets {nets}))"#
    );
    erc_kicad::netlist::read(&text, "t.net").unwrap().0
}

/// The tree of a board with the figures `(designator, key, figure)` in the part database
fn tree(b: &Board, figures: &[(&str, &str, Figure)]) -> PowerTree {
    let mut data: BTreeMap<PartId, PartEntry> = BTreeMap::new();
    for (designator, key, figure) in figures {
        let part = b.part_by_designator(designator).unwrap();
        data.entry(part)
            .or_insert_with(|| PartEntry {
                file: "parts.toml".into(),
                entry: (*designator).into(),
                data: PartData::default(),
            })
            .data
            .figures
            .insert((*key).into(), figure.clone());
    }
    let view = b.view(None);
    let classes = PartClasses::of(b);
    let values = Values::of(view, &classes);
    let power = Power::of(view, &classes, &values);
    let feeds = Feeds::of(view, &classes, &values, &power);
    let pins = Pins::of(view, &classes, &power, &data, &McuPins::default());
    PowerTree::of(view, &classes, &values, &power, &feeds, &pins, &data)
}

fn figure(min: f64, typ: f64, max: f64) -> Figure {
    Figure {
        min: Some(min),
        typ: Some(typ),
        max: Some(max),
        doc: "test".into(),
    }
}

fn net(b: &Board, name: &str) -> NetId {
    b.net_by_name(name).unwrap()
}

fn part(b: &Board, designator: &str) -> PartId {
    b.part_by_designator(designator).unwrap()
}

/// The converters of a part: kind, input, output, switching node, enable and feedback pin
fn converters(b: &Board, t: &PowerTree, designator: &str) -> Vec<String> {
    let name = |n: Option<NetId>| n.map_or("-", |n| b.net(n).name.as_str());
    let pin = |p: Option<PinId>| p.map_or("-", |p| b.pin(p).name.as_str());
    t.of_part(part(b, designator))
        .map(|c| {
            format!(
                "{:?} {} > {} {} {} {}",
                c.kind,
                name(c.power_input),
                name(c.output),
                name(c.switch_node),
                pin(c.enable),
                pin(c.feedback)
            )
        })
        .collect()
}

fn stated(b: &Board, t: &PowerTree, rail: &str, by: VoltageBy) -> Option<Span> {
    let facts = t.voltages.get(&net(b, rail))?;
    facts.iter().find(|f| f.value.1 == by).map(|f| f.value.0)
}

fn close(span: Option<Span>, min: f64, nominal: f64, max: f64) {
    let s = span.expect("the rail has the statement");
    for (got, want) in [(s.min, min), (s.nominal, nominal), (s.max, max)] {
        assert!((got - want).abs() < 1e-3, "{s:?} is not {want}");
    }
}

const R: &str = "Device:R";
const P: &str = "passive";

/// A resistor's, inductor's or ferrite's row
macro_rules! two {
    ($d:expr, $lib:expr, $value:expr, $a:expr, $b:expr) => {
        ($d, $lib, $value, "", &[("~", P, $a), ("~", P, $b)])
    };
}

#[test]
fn fixed_outputs_and_names() {
    let b = schematic("rail-3_wrong_voltage_names.kicad_sch");
    let t = tree(&b, &[("U6", "vfb", figure(1.193, 1.23, 1.267))]);
    assert_eq!(converters(&b, &t, "U1"), ["Linear +5V > +1V8_LDO - - -"]);
    assert_eq!(converters(&b, &t, "U5"), ["Buck +5V > +3V3_BUCK /SW1 - FB"]);
    let fixed = |r: &str| VoltageBy::FixedOutput(part(&b, r));
    close(stated(&b, &t, "+1V8_LDO", fixed("U1")), 3.3, 3.3, 3.3);
    close(stated(&b, &t, "+3V3_BUCK", fixed("U5")), 5.0, 5.0, 5.0);
    close(stated(&b, &t, "+1V8_M", fixed("U7")), 1.8, 1.8, 1.8);
    assert_eq!(
        t.volts(net(&b, "+1V8_LDO")),
        Some(3.3),
        "the part number before the net's name"
    );
    close(stated(&b, &t, "+1V8_LDO", VoltageBy::Name), 1.8, 1.8, 1.8);
    assert_eq!(
        stated(&b, &t, "+3V3_ADJ", fixed("U6")),
        None,
        "its divider sets the output"
    );
    let by_divider = VoltageBy::Divider(part(&b, "U6"));
    close(
        stated(&b, &t, "+3V3_ADJ", by_divider),
        1.193 * 2.69,
        1.23 * 2.69,
        1.267 * 2.69,
    );
}

#[test]
fn a_ferrite_passes_the_voltage_on_and_not_back() {
    let b = schematic("rail-3_wrong_voltage_names.kicad_sch");
    let t = tree(&b, &[]);
    let (front, behind) = (net(&b, "+1V8_LDO"), net(&b, "+1V8_A"));
    close(
        stated(&b, &t, "+1V8_A", VoltageBy::Passed(front)),
        3.3,
        3.3,
        3.3,
    );
    assert_eq!(t.volts(behind), Some(3.3), "what makes it before its name");
    assert_eq!(stated(&b, &t, "+1V8_LDO", VoltageBy::Passed(behind)), None);
}

#[test]
fn a_database_output_brings_its_limits() {
    let b = schematic("rail-3_wrong_voltage_names.kicad_sch");
    let t = tree(&b, &[("U1", "vout", figure(3.234, 3.3, 3.366))]);
    let best = t.voltage(net(&b, "+1V8_LDO")).unwrap();
    assert_eq!(best.rank, Rank::DATASHEET);
    assert!(matches!(best.source, Provenance::PartDb { .. }));
    assert_eq!(t.volts_max(net(&b, "+1V8_LDO")), Some(3.366));
}

#[test]
fn supply_pins_load_their_rail() {
    let b = schematic("rail-1_unpowered_pins.kicad_sch");
    let t = tree(&b, &[]);
    let pins: BTreeSet<PinId> = t.loads.values().flatten().copied().collect();
    assert!(!pins.is_empty());
    let grounded = t.loads.keys().any(|n| b.net(*n).name == "GND");
    assert!(!grounded, "a ground pin is no load");
    for p in pins {
        assert!(b.part(b.pin(p).part).designator.starts_with('U'));
    }
}

#[test]
fn a_boost_output_lies_behind_its_diode() {
    let b = board(&[
        (
            "U1",
            "Regulator_Switching:Boost",
            "BOOST",
            "Boost converter",
            &[
                ("VIN", "power_in", "+5V"),
                ("GND", "power_in", "GND"),
                ("SW", P, "/SW"),
                ("EN", "input", "/EN"),
                ("FB", "input", "/FB"),
            ],
        ),
        two!("L1", "Device:L", "10u", "+5V", "/SW"),
        (
            "D1",
            "Device:D_Schottky",
            "SS34",
            "Schottky diode",
            &[("K", P, "+12V"), ("A", P, "/SW")],
        ),
        two!("R1", R, "110k 1%", "+12V", "/FB"),
        two!("R2", R, "10k 1%", "/FB", "GND"),
    ]);
    let t = tree(&b, &[("U1", "vfb", figure(0.98, 1.0, 1.02))]);
    assert_eq!(converters(&b, &t, "U1"), ["Boost +5V > +12V /SW EN FB"]);
    close(
        stated(&b, &t, "+12V", VoltageBy::Divider(part(&b, "U1"))),
        0.98 * (1.0 + 11.0 * 0.99 / 1.01),
        12.0,
        1.02 * (1.0 + 11.0 * 1.01 / 0.99),
    );
    assert_eq!(
        stated(&b, &t, "+12V", VoltageBy::Passed(net(&b, "+5V"))),
        None,
        "neither the inductor nor the diode passes the input's voltage"
    );
}

#[test]
fn an_inverting_buck_makes_the_rail_its_ground_is_on() {
    let b = board(&[
        (
            "U1",
            "Regulator_Switching:Buck",
            "BUCK",
            "Step-down converter",
            &[
                ("VIN", "power_in", "+12V"),
                ("GND", "power_in", "-5V"),
                ("SW", "output", "/SW"),
                ("FB", "input", "/FB"),
            ],
        ),
        two!("L1", "Device:L", "10u", "/SW", "GND"),
        two!("R1", R, "40k", "GND", "/FB"),
        two!("R2", R, "10k", "/FB", "-5V"),
    ]);
    let t = tree(&b, &[("U1", "vfb", figure(0.98, 1.0, 1.02))]);
    assert_eq!(converters(&b, &t, "U1"), ["Switching +12V > -5V /SW - FB"]);
    close(
        stated(&b, &t, "-5V", VoltageBy::Divider(part(&b, "U1"))),
        -5.1,
        -5.0,
        -4.9,
    );
}

#[test]
fn channels_pair_by_their_number() {
    let b = board(&[
        (
            "U1",
            "Regulator_Switching:Dual",
            "DUAL",
            "Dual buck converter",
            &[
                ("VIN", "power_in", "+5V"),
                ("GND", "power_in", "GND"),
                ("SW1", "output", "/SW_A"),
                ("SW2", "output", "/SW_B"),
                ("EN1", "input", "/EN_A"),
                ("EN2", "input", "/EN_B"),
                ("FB1", "input", "/FB_A"),
                ("FB2", "input", "/FB_B"),
            ],
        ),
        two!("L1", "Device:L", "2.2u", "/SW_A", "+3V3"),
        two!("L2", "Device:L", "2.2u", "/SW_B", "+1V8"),
    ]);
    let t = tree(&b, &[]);
    assert_eq!(
        converters(&b, &t, "U1"),
        [
            "Buck +5V > +3V3 /SW_A EN1 FB1",
            "Buck +5V > +1V8 /SW_B EN2 FB2"
        ]
    );
    assert_eq!(
        t.made_by(net(&b, "+1V8")).and_then(|c| c.switch_node),
        Some(net(&b, "/SW_B"))
    );
}

#[test]
fn a_load_switch_passes_its_input_on() {
    let b = board(&[
        (
            "U1",
            "Power_Management:Switch",
            "SWITCH",
            "Dual load switch",
            &[
                ("VBIAS", "power_in", "+5V"),
                ("VIN1", "power_in", "+3V3"),
                ("VIN2", "power_in", "+1V8"),
                ("VOUT1", "power_out", "/SENSOR"),
                ("VOUT2", "power_out", "/RADIO"),
                ("ON1", "input", "/ON_A"),
                ("ON2", "input", "/ON_B"),
                ("GND", "power_in", "GND"),
            ],
        ),
        two!("FB1", "Device:FerriteBead", "600R", "/SENSOR", "/SENSOR_A"),
    ]);
    let t = tree(&b, &[]);
    assert_eq!(
        converters(&b, &t, "U1"),
        [
            "LoadSwitch +3V3 > /SENSOR - ON1 -",
            "LoadSwitch +1V8 > /RADIO - ON2 -"
        ]
    );
    assert_eq!(t.volts(net(&b, "/SENSOR")), Some(3.3));
    assert_eq!(t.volts(net(&b, "/RADIO")), Some(1.8));
    assert_eq!(
        t.volts(net(&b, "/SENSOR_A")),
        Some(3.3),
        "through the switch and the ferrite"
    );
}

#[test]
fn a_load_switch_flag_is_no_rail() {
    let b = board(&[(
        "U1",
        "Power_Management:LS",
        "LS",
        "Load switch",
        &[
            ("VIN", "power_in", "+5V"),
            ("VOUT", "power_out", "/LOAD"),
            ("FLT", "open_collector", "/PWR_FLT"),
            ("GND", "power_in", "GND"),
        ],
    )]);
    let classes = PartClasses::of(&b);
    let values = Values::of(b.view(None), &classes);
    let power = Power::of(b.view(None), &classes, &values);
    assert!(!power.is_power_net(net(&b, "/PWR_FLT")));
    assert!(power.is_power_net(net(&b, "+5V")));
}

#[test]
fn resistors_and_circles_pass_nothing() {
    let switch: &[(&str, &str, &str)] = &[
        ("VIN", "power_in", "/A"),
        ("VOUT", "power_out", "/B"),
        ("GND", "power_in", "GND"),
    ];
    let b = board(&[
        two!("R1", R, "10", "+5V", "/FILTERED"),
        two!("R2", R, "0", "+5V", "/LINKED"),
        ("U1", "Power_Management:SwitchA", "S", "Load switch", switch),
        (
            "U2",
            "Power_Management:SwitchB",
            "S",
            "Load switch",
            &[
                ("VIN", "power_in", "/B"),
                ("VOUT", "power_out", "/A"),
                ("GND", "power_in", "GND"),
            ],
        ),
    ]);
    let t = tree(&b, &[]);
    assert_eq!(t.volts(net(&b, "/FILTERED")), None);
    assert_eq!(t.volts(net(&b, "/LINKED")), Some(5.0));
    assert_eq!(t.volts(net(&b, "/A")), None);
}
