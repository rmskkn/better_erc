use super::*;
use crate::value::Values;
use erc_model::part_data::McuPins;
use erc_model::{DirFiles, ImportOptions};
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

/// A board with its analyses
struct Bench {
    board: Board,
    tree: PowerTree,
    states: PowerStates,
}

impl Bench {
    fn new(board: Board) -> Bench {
        let view = board.view(None);
        let classes = PartClasses::of(&board);
        let values = Values::of(view, &classes);
        let power = Power::of(view, &classes, &values);
        let feeds = Feeds::of(view, &classes, &values, &power);
        let data = BTreeMap::new();
        let pins = Pins::of(view, &classes, &power, &data, &McuPins::default());
        let tree = PowerTree::of(view, &classes, &values, &power, &feeds, &pins, &data);
        let conduction = Conduction::of(view, &classes, &values, &power, &pins);
        let states = PowerStates::of(view, &classes, &power, &feeds, &pins, &tree, &conduction);
        Bench {
            board,
            tree,
            states,
        }
    }

    fn of(parts: &[Row]) -> Bench {
        Bench::new(board(parts))
    }

    fn net(&self, name: &str) -> NetId {
        self.board.net_by_name(name).unwrap()
    }

    /// Why `off` can be off while `on` is on; an assumed answer starts with `perhaps`
    fn why(&self, off: &str, on: &str) -> Option<String> {
        let fact = self.states.off_while(self.net(off), self.net(on))?;
        let reason = fact.value.reason(&self.board);
        Some(if fact.source.is_estimate() {
            format!("perhaps {reason}")
        } else {
            reason
        })
    }

    /// Adds a state as the project gives it: the nets that are off, and those with a voltage
    fn give(&mut self, name: &str, off: &[&str], volts: &[(&str, f64)]) {
        let exact = |v: f64| Span {
            min: v,
            nominal: v,
            max: v,
        };
        let state = GivenState {
            name: name.to_owned(),
            off: off.iter().map(|n| self.net(n)).collect(),
            volts: volts
                .iter()
                .map(|(n, v)| (self.net(n), exact(*v)))
                .collect(),
            source: Provenance::ProjectFile {
                file: "t.berc.toml".to_owned(),
                key: format!("power_states.{name}"),
            },
        };
        self.states.give(vec![state], &self.tree, &self.board);
    }

    fn state(&self, name: &str) -> &PowerState {
        self.states.states.iter().find(|s| s.name == name).unwrap()
    }

    fn level(&self, state: &str, net: &str) -> Option<Level> {
        self.state(state).level(self.net(net))
    }

    fn sources(&self) -> Vec<&str> {
        let sources = self.states.sources.iter();
        sources
            .map(|s| self.board.part(s.part).designator.as_str())
            .collect()
    }

    fn state_names(&self) -> BTreeSet<&str> {
        self.states.states.iter().map(|s| s.name.as_str()).collect()
    }
}

const P: &str = "passive";

/// A two-terminal part's row
macro_rules! two {
    ($d:expr, $lib:expr, $value:expr, $a:expr, $b:expr) => {
        ($d, $lib, $value, "", &[("~", P, $a), ("~", P, $b)])
    };
}

/// A Schottky diode's row, from anode to cathode
macro_rules! diode {
    ($d:expr, $a:expr, $k:expr) => {
        (
            $d,
            "Device:D_Schottky",
            "SS34",
            "Schottky diode",
            &[("K", P, $k), ("A", P, $a)],
        )
    };
}

/// A USB-C port's row
macro_rules! usb {
    ($d:expr, $net:expr) => {
        (
            $d,
            "Connector:USB_C_Receptacle_PowerOnly_6P",
            "USB",
            "USB Type-C receptacle",
            &[("VBUS", P, $net), ("GND", P, "GND")],
        )
    };
}

/// A battery's row
macro_rules! battery {
    ($d:expr, $net:expr) => {
        (
            $d,
            "Device:Battery_Cell",
            "18650",
            "Battery cell",
            &[("+", P, $net), ("-", P, "GND")],
        )
    };
}

/// A regulator's row: input, enable and output net
macro_rules! ldo {
    ($d:expr, $from:expr, $enable:expr, $to:expr) => {
        (
            $d,
            "Regulator_Linear:LDO_EN_Test",
            "LDO",
            "Linear regulator",
            &[
                ("IN", "power_in", $from),
                ("GND", "power_in", "GND"),
                ("EN", "input", $enable),
                ("OUT", "power_out", $to),
            ],
        )
    };
}

/// An MCU's row: its supply and the net of `PA0`
macro_rules! mcu {
    ($d:expr, $supply:expr, $pa0:expr) => {
        (
            $d,
            "MCU_Test:Chip",
            "MCU",
            "Microcontroller",
            &[
                ("VDD", "power_in", $supply),
                ("VSS", "power_in", "GND"),
                ("PA0", "bidirectional", $pa0),
            ],
        )
    };
}

/// A P-channel MOSFET's row: gate, source and drain net
macro_rules! pmos {
    ($d:expr, $g:expr, $s:expr, $drain:expr) => {
        (
            $d,
            "Device:Q_PMOS_GSD",
            "PMOS",
            "P-MOSFET transistor, gate/source/drain",
            &[("G", "input", $g), ("S", P, $s), ("D", P, $drain)],
        )
    };
}

fn fixture() -> Bench {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/analyses");
    let options = ImportOptions::default();
    let imported =
        erc_kicad::project::read(&DirFiles(dir), "power_states.kicad_sch", &options).unwrap();
    Bench::new(imported.design.boards.into_iter().next().unwrap())
}

#[test]
fn the_sources_are_what_comes_from_outside() {
    let b = fixture();
    let found: BTreeSet<&str> = b.sources().into_iter().collect();
    let expected = BTreeSet::from(["BT1", "J1"]);
    assert_eq!(found, expected, "J2 is a signal, J3 hands +3V3 out");
}

#[test]
fn each_switched_supply_and_each_source_has_a_state() {
    let b = fixture();
    assert_eq!(b.states.states[0].name, "everything on");
    let expected = BTreeSet::from([
        "everything on",
        "+1V8 off",
        "+3V3_SD off",
        "+2V8 off",
        "J1 absent",
        "BT1 absent",
    ]);
    assert_eq!(b.state_names(), expected);
}

#[test]
fn a_firmware_pin_switches_a_regulator() {
    let b = fixture();
    let why = b.why("+1V8", "+3V3");
    assert_eq!(why.as_deref(), Some("U2.3 (PA0) switches off U3.3 (EN)"));
    assert_eq!(b.why("+3V3", "+1V8"), None, "it is made from +3V3");
    assert!(b.states.needs(b.net("+1V8"), b.net("+3V3")));
    assert!(!b.states.needs(b.net("+3V3"), b.net("+1V8")));
    let switches = b.states.switches(b.net("+1V8"));
    assert_eq!(switches.len(), 1);
    assert!(b.states.switches(b.net("+3V3")).is_empty());
}

#[test]
fn a_firmware_pin_switches_a_transistor_through_another() {
    let b = fixture();
    let why = b.why("+3V3_SD", "+3V3");
    assert_eq!(why.as_deref(), Some("U2.4 (PA1) switches off Q1.1 (G)"));
    let states = &b.states.states;
    let state = states.iter().find(|s| s.name == "+3V3_SD off").unwrap();
    let unpowered = b.states.unpowered(state, &b.tree, &b.board);
    let sensor = b.board.part_by_designator("U8").unwrap();
    assert_eq!(unpowered, BTreeSet::from([sensor]));
}

#[test]
fn a_header_pin_switches_a_regulator() {
    let b = fixture();
    let why = b.why("+2V8", "+VSYS");
    assert_eq!(why.as_deref(), Some("J2.1 (Pin_1) switches off U6.3 (EN)"));
}

#[test]
fn either_source_keeps_the_common_rail_on() {
    let b = fixture();
    assert_eq!(b.why("+5V_USB", "+3V3").as_deref(), Some("J1 is absent"));
    assert_eq!(b.why("+VBAT", "+3V3").as_deref(), Some("BT1 is absent"));
    assert_eq!(b.why("+3V3", "+5V_USB"), None);
    assert_eq!(b.why("+VSYS", "+VBAT"), None);
    assert_eq!(b.why("+3V3", "+VSYS"), None, "an enable on its own input");
}

#[test]
fn a_power_good_output_passes_the_loss_on() {
    let b = fixture();
    assert_eq!(b.why("+2V5", "+3V3").as_deref(), Some("J1 is absent"));
    assert_eq!(b.why("+1V2", "+2V5"), None);
}

#[test]
fn an_enable_nothing_drives_is_only_a_guess() {
    let b = fixture();
    let why = b.why("+1V5", "+3V3");
    assert_eq!(why.as_deref(), Some("perhaps U7 is off, if it can be"));
    assert!(b.states.has_origin(b.net("+1V5")));
}

#[test]
fn an_active_low_load_switch_on_the_usb_port() {
    let b = Bench::of(&[
        usb!("J1", "+5V_USB"),
        battery!("BT1", "+VBAT"),
        (
            "U1",
            "Power_Management:Switch",
            "SWITCH",
            "Load switch",
            &[
                ("VIN", "power_in", "+5V_USB"),
                ("VOUT", "power_out", "+5V_SYS"),
                ("ENB", "input", "/PATH"),
                ("GND", "power_in", "GND"),
            ],
        ),
        mcu!("U2", "+VBAT", "/PATH"),
    ]);
    let why = b.why("+5V_SYS", "+5V_USB");
    assert_eq!(why.as_deref(), Some("U2.3 (PA0) switches off U1.3 (ENB)"));
    let feed = b.states.switches(b.net("+5V_SYS"))[0];
    assert!(matches!(
        feed.control.value,
        Control::Driven { high: false, .. }
    ));
    assert!(b.why("+5V_SYS", "+VBAT").is_some());
}

#[test]
fn a_reverse_polarity_transistor_is_no_switch() {
    let b = Bench::of(&[
        usb!("J1", "+5V_IN"),
        pmos!("Q1", "/GATE", "+5V", "+5V_IN"),
        two!("R1", "Device:R", "100k", "/GATE", "GND"),
    ]);
    assert_eq!(b.why("+5V", "+5V_IN"), None);
    assert!(b.states.needs(b.net("+5V"), b.net("+5V_IN")));
}

#[test]
fn of_back_to_back_transistors_the_second_switches() {
    let b = Bench::of(&[
        usb!("J1", "+5V_IN"),
        battery!("BT1", "+VBAT"),
        pmos!("Q1", "/GATE", "/MID", "+5V_IN"),
        pmos!("Q2", "/GATE", "/MID", "+5V"),
        two!("R1", "Device:R", "100k", "/GATE", "/MID"),
        (
            "Q3",
            "Device:Q_NMOS_GSD",
            "NMOS",
            "N-MOSFET transistor, gate/source/drain",
            &[("G", "input", "/PATH"), ("S", P, "GND"), ("D", P, "/GATE")],
        ),
        mcu!("U1", "+VBAT", "/PATH"),
    ]);
    let why = b.why("+5V", "+5V_IN");
    assert_eq!(why.as_deref(), Some("U1.3 (PA0) switches off Q2.1 (G)"));
}

#[test]
fn a_supply_that_is_on_while_another_is_absent() {
    let b = Bench::of(&[
        usb!("J1", "+5V_USB"),
        battery!("BT1", "+VBAT"),
        pmos!("Q1", "+5V_USB", "+VBAT", "+VAUX"),
        two!("R1", "Device:R", "100k", "+5V_USB", "GND"),
    ]);
    let why = b.why("+VAUX", "+VBAT");
    assert_eq!(why.as_deref(), Some("every supply is present"));
    assert_eq!(b.why("+VBAT", "+VAUX"), None);
    assert_eq!(b.why("+5V_USB", "+VAUX").as_deref(), Some("J1 is absent"));
}

#[test]
fn one_pin_switches_two_supplies_together() {
    let b = Bench::of(&[
        battery!("BT1", "+VBAT"),
        ldo!("U1", "+VBAT", "/RUN", "+1V8"),
        ldo!("U2", "+VBAT", "/RUN", "+2V5"),
        mcu!("U3", "+VBAT", "/RUN"),
    ]);
    assert_eq!(b.why("+1V8", "+2V5"), None);
    assert_eq!(b.why("+2V5", "+1V8"), None);
    let expected = BTreeSet::from(["everything on", "+1V8, +2V5 off", "BT1 absent"]);
    assert_eq!(b.state_names(), expected);
}

#[test]
fn three_sources_have_a_state_each_alone() {
    let b = Bench::of(&[
        usb!("J1", "+5V_A"),
        usb!("J2", "+5V_B"),
        battery!("BT1", "+VBAT"),
        diode!("D1", "+5V_A", "+VSYS"),
        diode!("D2", "+5V_B", "+VSYS"),
        diode!("D3", "+VBAT", "+VSYS"),
    ]);
    assert!(b.state_names().contains("only BT1"));
    assert_eq!(b.why("+VSYS", "+VBAT"), None);
    assert_eq!(b.why("+5V_A", "+VSYS").as_deref(), Some("J1 is absent"));
}

#[test]
fn a_rail_from_nowhere_answers_nothing() {
    let b = Bench::of(&[
        battery!("BT1", "+VBAT"),
        mcu!("U1", "+VBAT", "/A"),
        mcu!("U2", "+3V3", "/A"),
    ]);
    assert!(!b.states.has_origin(b.net("+3V3")));
    assert_eq!(b.why("+3V3", "+VBAT"), None);
    assert!(!b.states.needs(b.net("+3V3"), b.net("+VBAT")));
    let level = b.states.states[0].level(b.net("+3V3"));
    assert_eq!(level, Some(Level::Unknown));
}

#[test]
fn a_battery_on_a_net_without_a_rail_name() {
    let b = Bench::of(&[
        battery!("BT1", "Net-(BT1-+)"),
        pmos!("Q1", "/PWR_ON", "+VSYS", "Net-(BT1-+)"),
        ldo!("U1", "+VSYS", "+VSYS", "+3V3"),
    ]);
    assert!(b.states.has_origin(b.net("+3V3")));
}

/// A battery with a regulator that is always on, an MCU on it, and a regulator the MCU switches
fn sleeper() -> Bench {
    Bench::of(&[
        battery!("BT1", "+VBAT"),
        ldo!("U1", "+VBAT", "+VBAT", "+3V3"),
        two!("R1", "Device:R", "0", "+3V3", "+3V3A"),
        mcu!("U2", "+3V3", "/RUN"),
        mcu!("U4", "+3V3A", "/OTHER"),
        ldo!("U3", "+3V3", "/RUN", "+1V8"),
    ])
}

#[test]
fn a_state_of_the_project_says_what_is_off_and_at_which_voltage() {
    let mut b = sleeper();
    b.give("sleep", &["+1V8"], &[("+3V3", 1.8)]);
    assert_eq!(b.level("sleep", "+1V8"), Some(Level::Off));
    assert_eq!(b.level("sleep", "+3V3"), Some(Level::On));
    assert_eq!(b.level("sleep", "+3V3A"), Some(Level::On), "through 0 Ohm");
    assert_eq!(b.level("sleep", "+VBAT"), Some(Level::Unknown), "not named");
    let volts = |state: &str, net: &str| b.state(state).voltage(b.net(net)).map(|s| s.nominal);
    assert_eq!(volts("sleep", "+3V3"), Some(1.8));
    assert_eq!(volts("sleep", "+3V3A"), Some(1.8));
    assert_eq!(volts("sleep", "+VBAT"), None);
    assert_eq!(volts("everything on", "+3V3"), None);
}

#[test]
fn a_rail_fed_only_from_one_that_is_off_is_off() {
    let mut b = sleeper();
    b.give("shelf", &["+3V3"], &[("+VBAT", 3.7)]);
    assert_eq!(b.level("shelf", "+1V8"), Some(Level::Off));
    assert_eq!(b.level("shelf", "+3V3A"), Some(Level::Off));
    // The schematic has no way to it: the enable of U1 is on its own input
    let why = b.why("+3V3", "+VBAT");
    assert_eq!(
        why.as_deref(),
        Some("the product is in the state `shelf` of the project file")
    );
}

#[test]
fn a_rail_the_project_puts_at_zero_volts_is_off() {
    let mut b = sleeper();
    b.give("flat", &[], &[("+VBAT", 0.0)]);
    for net in ["+VBAT", "+3V3", "+1V8"] {
        assert_eq!(b.level("flat", net), Some(Level::Off), "{net}");
    }
    assert_eq!(b.state("flat").voltage(b.net("+VBAT")), None);
}

#[test]
fn a_regulator_is_not_known_to_run_in_a_state_of_the_project() {
    let mut b = sleeper();
    b.give("low", &[], &[("+VBAT", 3.0)]);
    assert_eq!(b.level("low", "+3V3"), Some(Level::Unknown));
    assert_eq!(b.level("low", "+1V8"), Some(Level::Unknown));
}

#[test]
fn a_state_of_the_project_takes_the_place_of_one_with_its_name() {
    let mut b = sleeper();
    let before = b.states.states.len();
    b.give("BT1 absent", &["+VBAT"], &[]);
    b.give("everything on", &["+VBAT"], &[]);
    b.give("sleep", &["+1V8"], &[]);
    assert_eq!(b.states.states.len(), before + 1);
    assert!(b.state("BT1 absent").source.is_some());
    assert!(b.state("everything on").source.is_none());
    assert_eq!(b.states.states.last().unwrap().name, "sleep");
}

#[test]
fn a_board_without_a_supply_takes_a_state_of_the_project() {
    let mut b = Bench::of(&[two!("R1", "Device:R", "10k", "/A", "/B")]);
    assert_eq!(b.state_names(), BTreeSet::from(["everything on"]));
    b.give("sleep", &[], &[]);
    assert_eq!(b.level("sleep", "/A"), None);
}

#[test]
fn a_regulator_without_its_bias_supply_is_off() {
    let b = Bench::of(&[
        usb!("J1", "+5V_USB"),
        battery!("BT1", "+VBAT"),
        (
            "U1",
            "Regulator_Linear:LDO_BIAS_Test",
            "LDO",
            "Linear regulator",
            &[
                ("IN", "power_in", "+VBAT"),
                ("BIAS", "power_in", "+5V_USB"),
                ("GND", "power_in", "GND"),
                ("OUT", "power_out", "+1V0"),
            ],
        ),
    ]);
    assert_eq!(b.level("everything on", "+1V0"), Some(Level::On));
    assert_eq!(b.level("J1 absent", "+VBAT"), Some(Level::On));
    assert_eq!(b.why("+1V0", "+VBAT").as_deref(), Some("J1 is absent"));
    assert!(b.states.needs(b.net("+1V0"), b.net("+5V_USB")));
}

/// A regulator on the battery that an MCU on the USB supply switches, with a resistor from the enable to `pull`
fn switched_from_usb(pull: Option<&str>) -> Bench {
    let mut parts: Vec<Row> = vec![
        usb!("J1", "+5V_USB"),
        battery!("BT1", "+VBAT"),
        ldo!("U1", "+5V_USB", "+5V_USB", "+3V3"),
        mcu!("U2", "+3V3", "/RUN"),
        ldo!("U3", "+VBAT", "/RUN", "+1V8"),
    ];
    let pins;
    if let Some(net) = pull {
        pins = [("~", P, "/RUN"), ("~", P, net)];
        parts.push(("R1", "Device:R", "100k", "", &pins));
    }
    Bench::of(&parts)
}

#[test]
fn the_pull_decides_when_the_switching_mcu_has_no_supply() {
    let cases = [
        (None, Level::Unknown),
        (Some("GND"), Level::Off),
        (Some("+VBAT"), Level::On),
        (Some("+3V3"), Level::Off),
    ];
    for (pull, expected) in cases {
        let b = switched_from_usb(pull);
        assert_eq!(
            b.level("everything on", "+1V8"),
            Some(Level::On),
            "{pull:?}"
        );
        assert_eq!(b.level("J1 absent", "+3V3"), Some(Level::Off), "{pull:?}");
        assert_eq!(b.level("J1 absent", "+1V8"), Some(expected), "{pull:?}");
        assert_eq!(b.level("+1V8 off", "+1V8"), Some(Level::Off), "{pull:?}");
    }
}

#[test]
fn an_mcu_that_holds_its_own_supply_can_let_it_go() {
    let b = Bench::of(&[
        battery!("BT1", "+VBAT"),
        ldo!("U1", "+VBAT", "/KEEP", "+3V3"),
        mcu!("U2", "+3V3", "/KEEP"),
        two!("R1", "Device:R", "100k", "/KEEP", "GND"),
    ]);
    assert_eq!(b.level("everything on", "+3V3"), Some(Level::On));
    assert_eq!(b.level("+3V3 off", "+3V3"), Some(Level::Off));
    let why = b.why("+3V3", "+VBAT");
    assert_eq!(why.as_deref(), Some("U2.3 (PA0) switches off U1.3 (EN)"));
}
