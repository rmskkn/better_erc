//! Rail sensitivity (RPT-5)

use erc_calc::test_support::{Bench, Pin, close, figure, numbers, reason, run};
use erc_calc::{Cell, Entry, Input, Item, Table, Value};
use erc_model::Provenance;

const PARTS: &str = r#"
[docs]
TEST = "Made up for this test"

[[part]]
name = "BENCH-LDO"
match = ["BENCH-LDO"]
[part.figures]
vin = { min = 2.5, max = 6.0, doc = "TEST p. 1" }
dropout = { typ = 0.2, max = 0.3, doc = "TEST p. 1" }
iout_max = { max = 0.3, doc = "TEST p. 1" }
[[part.pin]]
names = ["EN"]
vih = { volts = 0.9 }
vil = { volts = 0.4 }
doc = "TEST p. 2"

[[part]]
name = "BENCH-MCU"
match = ["BENCH-MCU"]
[part.figures]
vin = { min = 2.7, max = 3.6, doc = "TEST p. 3" }

[[part]]
name = "BENCH-BUCK"
match = ["BENCH-BUCK"]
[part.figures]
vin = { min = 2.0, max = 6.0, doc = "TEST p. 4" }
duty_max = { max = 0.9, doc = "TEST p. 4" }

[[part]]
name = "BENCH-BOOST"
match = ["BENCH-BOOST"]
[part.figures]
uvlo = { min = 1.5, typ = 1.6, max = 1.7, doc = "TEST p. 5" }

[[part]]
name = "BENCH-D"
match = ["BENCH-D"]
[part.figures]
forward_voltage = { typ = 0.3, max = 0.5, doc = "TEST p. 6" }
"#;

/// A linear regulator from a net to +3V3, its enable on another net
fn regulator(bench: Bench, input: &str, enable: &str) -> Bench {
    let pins = [
        Pin::power("1", "VIN", input),
        Pin::power("2", "GND", "GND"),
        Pin::input("3", "EN", enable),
        Pin::power_out("5", "VOUT", "+3V3"),
    ];
    bench
        .part("U1", "Regulator_Linear:LDO", "LDO", &pins)
        .field("U1", "MPN", "BENCH-LDO")
        .volts("+3V3", 3.3)
}

/// A supply from outside, at a connector
fn fed(bench: Bench, name: &str, supply: &str) -> Bench {
    let pins = [
        Pin::passive("1", "Pin_1", supply),
        Pin::passive("2", "Pin_2", "GND"),
    ];
    bench.part(name, "Connector:Conn_01x02", "PWR", &pins)
}

fn mcu(bench: Bench, name: &str, supply: &str) -> Bench {
    let pins = [
        Pin::power("1", "VDD", supply),
        Pin::power("2", "GND", "GND"),
    ];
    bench.part(name, "Test:MCU", "MCU", &pins)
}

/// 4.2 V over a regulator to 3.3 V for one MCU
fn battery() -> Bench {
    let bench = Bench::new()
        .volts("+BATT", 4.2)
        .part_file("bench.toml", PARTS);
    let bench = regulator(fed(bench, "J1", "+BATT"), "+BATT", "+BATT");
    mcu(bench, "U2", "+3V3").field("U2", "MPN", "BENCH-MCU")
}

fn found(entry: &Entry, name: &str) -> [f64; 3] {
    numbers(&figure(entry, name).value)
}

/// The value of the row that has `text` in one of its cells
fn cell<'e>(table: &'e Table, text: &str, column: &str) -> &'e Value {
    let has = |cell: &Cell| matches!(cell, Cell::Value { value: Value::Text { text: t } } if t.contains(text));
    let row = table.rows.iter().find(|r| r.iter().any(has));
    let row = row.unwrap_or_else(|| panic!("no row with {text}: {table:?}"));
    let at = table
        .columns
        .iter()
        .position(|c| c.title == column)
        .unwrap();
    match &row[at] {
        Cell::Value { value } => value,
        other @ Cell::Item { .. } => panic!("{other:?} is no value"),
    }
}

fn text(value: &Value) -> &str {
    match value {
        Value::Text { text } => text,
        other => panic!("{other:?} is no text"),
    }
}

#[test]
fn an_empty_board_has_no_entries_and_says_why() {
    let answer = Bench::new().build().run("sag", &[]);
    assert!(answer.entries.is_empty());
    assert!(!answer.notes.is_empty());
}

#[test]
fn a_battery_behind_a_regulator_by_hand() {
    let bench = battery().build();
    let entry = bench.entry("sag", &[("rail", "+BATT"), ("low", "3.2")]);
    assert_eq!(entry.title, "+BATT as it falls");
    // U1 holds 3.3 V down to 3.3 + 0.2 V, at most 3.3 + 0.3 V
    close(found(&entry, "First known limit"), [3.5, 3.5, 3.6]);
    close(found(&entry, "Headroom"), [-0.4, -0.3, -0.3]);
    assert!(text(&figure(&entry, "First to stop").value).starts_with("U1: "));

    let limits = entry.table("What stops first").unwrap();
    assert_eq!(limits.rows.len(), 3, "{limits:?}");
    let column = "Supply voltage";
    close(
        numbers(cell(limits, "No longer holds", column)),
        [3.5, 3.5, 3.6],
    );
    assert_eq!(
        text(cell(limits, "No longer holds", "At the lowest")),
        "out of range"
    );
    // U2 needs 2.7 V, which is 2.9 V in front of U1, and at most 3 V
    let mcu = &limits.rows[1];
    let (Cell::Value { value: at }, Cell::Value { value: works }) = (&mcu[4], &mcu[5]) else {
        panic!("{mcu:?}");
    };
    close(numbers(at), [2.9, 2.9, 3.0]);
    assert_eq!(text(works), "in range");

    // 3.2 V leaves 3 V, at least 2.9 V
    let rails = entry.table("Rails behind it").unwrap();
    let Cell::Value { value } = &rails.rows[0][3] else {
        panic!("{rails:?}");
    };
    close(numbers(value), [2.9, 3.0, 3.0]);
    assert_eq!(entry.curves[0].lines.len(), 2);
}

#[test]
fn a_stated_load_lowers_the_dropout() {
    let bench = battery().current("+3V3", 0.05).build();
    let entry = bench.entry("sag", &[("rail", "+BATT")]);
    // 0.2 V and 0.3 V at 300 mA are 33.3 mV and 50 mV at 50 mA
    let nominal = 3.3 + 0.2 / 6.0;
    close(found(&entry, "First known limit"), [nominal, nominal, 3.35]);
}

#[test]
fn a_buck_converter_drops_out_at_its_duty() {
    let pins = [
        Pin::power("1", "VIN", "+BATT"),
        Pin::power("2", "GND", "GND"),
        Pin::output("3", "SW", "/SW"),
    ];
    let bench = Bench::new()
        .volts("+BATT", 4.2)
        .volts("+3V3", 3.3)
        .part("U1", "Regulator_Switching:Buck", "BUCK", &pins)
        .field("U1", "MPN", "BENCH-BUCK")
        .inductor("L1", "2u2", ["/SW", "+3V3"])
        .part_file("bench.toml", PARTS);
    let entry = fed(bench, "J1", "+BATT")
        .build()
        .entry("sag", &[("rail", "+BATT")]);
    // 3.3 V at 90 %
    close(found(&entry, "First known limit"), [3.3 / 0.9; 3]);
}

/// A boost converter from +BATT to +5V for one MCU without data
fn boost() -> Bench {
    let pins = [
        Pin::power("1", "VIN", "+BATT"),
        Pin::power("2", "GND", "GND"),
        Pin::output("3", "SW", "/SW"),
    ];
    let diode = [Pin::passive("1", "K", "+5V"), Pin::passive("2", "A", "/SW")];
    let bench = Bench::new()
        .volts("+BATT", 3.0)
        .volts("+5V", 5.0)
        .part("U1", "Regulator_Switching:Boost", "BOOST", &pins)
        .field("U1", "MPN", "BENCH-BOOST")
        .inductor("L1", "2u2", ["+BATT", "/SW"])
        .part("D1", "Device:D_Schottky", "SS34", &diode)
        .part_file("bench.toml", PARTS);
    mcu(fed(bench, "J1", "+BATT"), "U2", "+5V")
}

#[test]
fn a_boost_converter_holds_until_its_lockout() {
    let entry = boost()
        .build()
        .entry("sag", &[("rail", "+BATT"), ("low", "1.4")]);
    close(found(&entry, "First known limit"), [1.5, 1.6, 1.7]);
    let limits = entry.table("What stops first").unwrap();
    assert_eq!(limits.rows.len(), 1, "U2 stops with U1: {limits:?}");
    let rails = entry.table("Rails behind it").unwrap();
    assert_eq!(text(cell(rails, "off", "At the lowest")), "off");
    assert!(entry.notes.iter().any(|n| n.contains("U1 holds +5V")));
}

#[test]
fn a_divider_on_the_enable_turns_off_earlier() {
    let bench = Bench::new()
        .volts("+BATT", 4.2)
        .resistor("R1", "300k", ["+BATT", "/EN"])
        .resistor("R2", "100k", ["/EN", "GND"])
        .field("R1", "Tolerance", "0%")
        .field("R2", "Tolerance", "0%")
        .part_file("bench.toml", PARTS);
    let entry = regulator(fed(bench, "J1", "+BATT"), "+BATT", "/EN")
        .build()
        .entry("sag", &[("rail", "+BATT")]);
    let limits = entry.table("What stops first").unwrap();
    // 0.4 V to 0.9 V on a quarter of the battery
    close(
        numbers(cell(limits, "divider on its enable", "Supply voltage")),
        [1.6, 2.6, 3.6],
    );
}

#[test]
fn the_usual_enable_threshold_is_named_as_assumed() {
    let bench = Bench::new()
        .volts("+BATT", 4.2)
        .resistor("R1", "300k", ["+BATT", "/EN"])
        .resistor("R2", "100k", ["/EN", "GND"])
        .part_file("bench.toml", PARTS);
    // At 1.2 V the output holds longer than the enable does
    let entry = regulator(fed(bench, "J1", "+BATT"), "+BATT", "/EN")
        .volts("+3V3", 1.2)
        .build()
        .entry("sag", &[("rail", "+BATT")]);
    let first = figure(&entry, "First known limit");
    let is_assumed = |i: &Input| {
        i.name.ends_with("usual threshold") && matches!(i.source, Provenance::Assumed { .. })
    };
    assert!(first.inputs.iter().any(is_assumed), "{first:?}");
}

/// One MCU behind a diode from +BATT
fn behind_a_diode() -> Bench {
    let pins = [
        Pin::passive("1", "K", "/VIN"),
        Pin::passive("2", "A", "+BATT"),
    ];
    let bench = Bench::new()
        .volts("+BATT", 4.2)
        .part("D1", "Device:D_Schottky", "D_Schottky", &pins)
        .field("D1", "MPN", "BENCH-D")
        .part_file("bench.toml", PARTS);
    mcu(fed(bench, "J1", "+BATT"), "U2", "/VIN").field("U2", "MPN", "BENCH-MCU")
}

#[test]
fn a_diode_takes_its_forward_voltage() {
    let entry = behind_a_diode().build().entry("sag", &[]);
    assert_eq!(entry.title, "+BATT as it falls");
    close(found(&entry, "First known limit"), [3.0, 3.0, 3.2]);
}

#[test]
fn a_net_behind_two_diodes_follows_neither() {
    let pins = [
        Pin::passive("1", "K", "/VIN"),
        Pin::passive("2", "A", "+5V"),
    ];
    let bench = fed(behind_a_diode(), "J2", "+5V")
        .part("D2", "Device:D_Schottky", "D_Schottky", &pins)
        .field("D2", "MPN", "BENCH-D")
        .build();
    // The other supply holds the net up, so it is a supply of its own
    let entry = bench.entry("sag", &[]);
    assert_eq!(entry.title, "/VIN as it falls");
    assert!(reason(&figure(&entry, "Supply voltage").value).contains("/VIN"));
    close(found(&entry, "First known limit"), [2.7; 3]);
}

#[test]
fn a_part_without_data_is_unknown_with_the_reason() {
    let bench = mcu(battery(), "U3", "+3V3").build();
    let entry = bench.entry("sag", &[("rail", "+BATT")]);
    close(found(&entry, "First known limit"), [3.5, 3.5, 3.6]);
    let limits = entry.table("What stops first").unwrap();
    let last = limits.rows.last().unwrap();
    assert!(matches!(&last[4], Cell::Value { value } if reason(value).contains("U3")));
    assert!(
        entry.notes.iter().any(|n| n.contains("U3")),
        "{:?}",
        entry.notes
    );
}

#[test]
fn two_regulators_on_one_battery_are_one_entry() {
    let pins = [
        Pin::power("1", "VIN", "+BATT"),
        Pin::power("2", "GND", "GND"),
        Pin::power_out("5", "VOUT", "+1V8"),
    ];
    let bench = battery()
        .part("U4", "Regulator_Linear:LDO", "LDO", &pins)
        .field("U4", "MPN", "BENCH-LDO")
        .volts("+1V8", 1.8)
        .build();
    let entry = bench.entry("sag", &[("rail", "+BATT")]);
    let cx = bench.circuit();
    for part in ["U1", "U2", "U4"] {
        let part = Item::Part(cx.find_part(part).unwrap());
        assert!(entry.subjects.contains(&part), "{part:?}");
    }
    let limits = entry.table("What stops first").unwrap();
    close(
        numbers(cell(limits, "+1V8", "Supply voltage")),
        [2.0, 2.0, 2.1],
    );
}

#[test]
fn what_is_no_falling_supply_has_no_entry() {
    // A ground, a negative rail, and a rail with only a resistor on it
    let bench = Bench::new().volts("-5V", -5.0).volts("+12V", 12.0);
    let bench = mcu(fed(bench, "J1", "-5V"), "U1", "-5V").field("U1", "MPN", "BENCH-MCU");
    let bench = fed(bench, "J2", "+12V")
        .resistor("R1", "10k", ["+12V", "GND"])
        .part_file("bench.toml", PARTS)
        .build();
    let answer = bench.run("sag", &[]);
    assert!(answer.entries.is_empty(), "{:#?}", answer.entries);
}

#[test]
fn a_supply_that_is_off_has_no_entry() {
    let bench = battery().build();
    assert_eq!(bench.run("sag", &[]).entries.len(), 2);
    let absent = bench.states().into_iter().find(|s| *s == "J1 absent");
    let cx = bench.circuit_in(absent.expect("the only supply can be absent"));
    let answer = run(&cx, "sag", &[]);
    assert!(answer.entries.is_empty(), "{:#?}", answer.entries);
}

#[test]
fn the_schematic_without_headroom() {
    let bench = Bench::schematic("rail-9_no_headroom")
        .volts("VBAT", 3.7)
        .build();
    let entry = bench.entry("sag", &[("rail", "VBAT")]);
    let u1 = bench.circuit().find_part("U1").unwrap();
    assert!(entry.subjects.contains(&Item::Part(u1)));
}

#[test]
fn a_supply_with_no_known_limit_is_named_in_one_note() {
    let bench = Bench::new().volts("+5V", 5.0).volts("+12V", 12.0);
    let bench = mcu(fed(bench, "J1", "+5V"), "U1", "+5V");
    let bench = mcu(fed(bench, "J2", "+12V"), "U2", "+12V").build();
    let answer = bench.run("sag", &[]);
    assert!(answer.entries.is_empty(), "{:#?}", answer.entries);
    let names_both = |n: &&String| n.contains("+5V") && n.contains("+12V");
    assert_eq!(
        answer.notes.iter().filter(names_both).count(),
        1,
        "{:?}",
        answer.notes
    );
}

#[test]
fn a_charge_pump_pin_has_no_entry() {
    let pins = [
        Pin::power("1", "VDD", "+3V3"),
        Pin::power("2", "C2P", "/C2P"),
        Pin::power("3", "C2N", "/C2N"),
        Pin::power("4", "GND", "GND"),
    ];
    let bench = battery()
        .part("U5", "Test:OLED", "OLED", &pins)
        .field("U5", "MPN", "BENCH-MCU")
        .capacitor("C1", "1u", ["/C2P", "/C2N"])
        .build();
    let answer = bench.run("sag", &[]);
    let titles: Vec<&str> = answer.entries.iter().map(|e| e.title.as_str()).collect();
    assert_eq!(titles, ["+BATT as it falls", "+3V3 as it falls"]);
    let is_named = |n: &String| n.contains("/C2P") && n.contains("/C2N");
    assert!(answer.notes.iter().any(is_named), "{:?}", answer.notes);
}

#[test]
fn between_the_ends_of_a_limit_the_tolerances_decide() {
    let bench = battery().build();
    let says = |low: &str, what: &str| {
        let entry = bench.entry("sag", &[("rail", "+BATT"), ("low", low)]);
        entry.notes.iter().any(|n| n.contains(what))
    };
    // The regulator holds its output down to 3.5 V, at most 3.6 V
    assert!(says("3.55", "may be out of the range"));
    assert!(!says("3.55", "is out of the range"));
    assert!(says("3.45", "is out of the range"));
}
