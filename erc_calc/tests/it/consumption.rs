//! Consumption (RPT-2)

use erc_calc::test_support::{Bench, Pin, close, figure, numbers, reason, run};
use erc_calc::{Cell, Entry, Item, Value};

const PARTS: &str = r#"
[docs]
TEST = "Made up for this test"

[[part]]
name = "BENCH-LED"
match = ["BENCH-LED"]
[part.figures]
forward_voltage = { min = 1.8, typ = 2.0, max = 2.2, doc = "TEST p. 1" }

[[part]]
name = "BENCH-D"
match = ["BENCH-D"]
[part.figures]
forward_voltage = { typ = 0.3, max = 0.5, doc = "TEST p. 2" }

[[part]]
name = "BENCH-RTC"
match = ["BENCH-RTC"]
[[part.pin]]
names = ["VBAT"]
backup_current = { typ = 2e-7, doc = "TEST p. 3" }
doc = "TEST p. 3"
"#;

fn bench() -> Bench {
    Bench::new().part_file("bench.toml", PARTS)
}

/// A supply from outside, at a connector
fn fed(bench: Bench, name: &str, supply: &str) -> Bench {
    let pins = [
        Pin::passive("1", "Pin_1", supply),
        Pin::passive("2", "Pin_2", "GND"),
    ];
    bench.part(name, "Connector:Conn_01x02", "PWR", &pins)
}

/// A bench with one supply at a connector
fn supplied(supply: &str, volts: f64) -> Bench {
    fed(bench().volts(supply, volts), "J1", supply)
}

fn mcu(bench: Bench, name: &str, supply: &str, io: &str) -> Bench {
    let pins = [
        Pin::power("1", "VDD", supply),
        Pin::power("2", "GND", "GND"),
        Pin::io("3", "PA0", io),
    ];
    bench.part(name, "Test:MCU", "MCU", &pins)
}

fn led(bench: Bench, name: &str, nets: [&str; 2]) -> Bench {
    led_without_data(bench, name, nets).field(name, "MPN", "BENCH-LED")
}

fn led_without_data(bench: Bench, name: &str, [anode, cathode]: [&str; 2]) -> Bench {
    let pins = [
        Pin::passive("1", "K", cathode),
        Pin::passive("2", "A", anode),
    ];
    bench.part(name, "Device:LED", "RED", &pins)
}

/// A linear regulator from +5V to +3V3
fn regulator(bench: Bench) -> Bench {
    let pins = [
        Pin::power("1", "GND", "GND"),
        Pin::power_out("2", "VO", "+3V3"),
        Pin::power("3", "VI", "+5V"),
    ];
    bench
        .part("U1", "Regulator_Linear:AMS1117-3.3", "AMS1117-3.3", &pins)
        .volts("+3V3", 3.3)
}

fn found(entry: &Entry, name: &str) -> [f64; 3] {
    numbers(&figure(entry, name).value)
}

fn entry(bench: Bench, title: &str, inputs: &[(&str, &str)]) -> Entry {
    let answer = bench.build().run("consumption", inputs);
    let titles: Vec<&str> = answer.entries.iter().map(|e| e.title.as_str()).collect();
    let at = titles.iter().position(|t| *t == title);
    let at = at.unwrap_or_else(|| panic!("no {title} in {titles:?}"));
    answer.entries.into_iter().nth(at).unwrap()
}

/// Why the current of a part among the consumers is not known
fn why_unknown<'e>(entry: &'e Entry, what: &str) -> &'e str {
    let table = entry.table("Consumers").unwrap();
    let is_it = |cell: &Cell| matches!(cell, Cell::Value { value: Value::Text { text } } if text.contains(what));
    let row = table.rows.iter().find(|r| r.iter().any(is_it));
    let row = row.unwrap_or_else(|| panic!("no row with {what}: {table:?}"));
    match &row[3] {
        Cell::Value { value } => reason(value),
        other @ Cell::Item { .. } => panic!("{other:?} is no value"),
    }
}

fn rows(entry: &Entry, table: &str) -> usize {
    entry.table(table).map_or(0, |t| t.rows.len())
}

#[test]
fn an_empty_board_has_no_entries_and_says_why() {
    let answer = Bench::new().build().run("consumption", &[]);
    assert!(answer.entries.is_empty());
    assert!(!answer.notes.is_empty());
}

#[test]
fn a_divider_by_hand() {
    let bench = supplied("+5V", 5.0)
        .resistor("R1", "30k", ["+5V", "/TAP"])
        .resistor("R2", "10k", ["/TAP", "GND"])
        .field("R1", "Tolerance", "1%")
        .field("R2", "Tolerance", "1%");
    let bench = mcu(bench, "U2", "+5V", "/IO");
    let entry = entry(bench, "+5V current", &[("ic", "0")]);
    // 5 V over 40k, 1 % either way: 125 µA; 625 µW
    let amps = [5.0 / 40.4e3, 125e-6, 5.0 / 39.6e3];
    close(found(&entry, "Counted current"), amps);
    close(found(&entry, "Total current"), amps);
    close(found(&entry, "Counted power"), amps.map(|a| 5.0 * a));
    assert_eq!(rows(&entry, "Consumers"), 2, "the divider and U2");
    assert_eq!(rows(&entry, "Switched loads"), 0);
}

#[test]
fn an_ic_is_unknown_with_the_reason() {
    let bench = mcu(supplied("+3V3", 3.3), "U2", "+3V3", "/IO");
    let bench = bench
        .resistor("R1", "3k3", ["+3V3", "GND"])
        .field("R1", "Tolerance", "0%");
    let entry = entry(bench, "+3V3 current", &[]);
    close(found(&entry, "Counted current"), [1e-3; 3]);
    assert!(reason(&figure(&entry, "Total current").value).contains("U2"));
    let table = entry.table("Consumers").unwrap();
    let Cell::Value { value } = &table.rows[1][3] else {
        panic!("{table:?}");
    };
    assert!(reason(value).contains("U2"));
}

#[test]
fn supplies_with_nothing_known_are_named_in_one_note() {
    let bench = mcu(supplied("+3V3", 3.3), "U2", "+3V3", "/IO");
    let bench = fed(bench.volts("+12V", 12.0), "J2", "+12V");
    let answer = mcu(bench, "U3", "+12V", "/IO3")
        .build()
        .run("consumption", &[]);
    assert!(answer.entries.is_empty(), "{:#?}", answer.entries);
    let names_both = |n: &&String| n.contains("+3V3") && n.contains("+12V");
    assert_eq!(
        answer.notes.iter().filter(names_both).count(),
        1,
        "{:?}",
        answer.notes
    );
}

#[test]
fn a_signal_at_a_connector_is_no_supply() {
    // A data line with its pull-up, a pin with a resistor to ground, and the charge pump of a display
    let port = [
        Pin::passive("1", "RD-", "/RD_N"),
        Pin::passive("2", "TEST", "Net-(J2-Pad2)"),
    ];
    let display = [
        Pin::power("1", "VDD", "+3V3"),
        Pin::power("2", "C2P", "/C2P"),
        Pin::power("3", "GND", "GND"),
    ];
    let bench = mcu(supplied("+3V3", 3.3), "U2", "+3V3", "/RD_N")
        .part("J2", "Connector:Conn_01x02", "PORT", &port)
        .resistor("R1", "50", ["+3V3", "/RD_N"])
        .resistor("R2", "1k", ["Net-(J2-Pad2)", "GND"])
        .part("U5", "Test:OLED", "OLED", &display)
        .resistor("R3", "1k", ["/C2P", "GND"]);
    let answer = bench.build().run("consumption", &[("ic", "0.001")]);
    let titles: Vec<&str> = answer.entries.iter().map(|e| e.title.as_str()).collect();
    assert_eq!(titles, ["+3V3 current"]);
}

#[test]
fn the_current_of_each_ic_counts_once() {
    // U2 has two pins on +3V3 and one on +1V8
    let pins = [
        Pin::power("1", "VDD", "+3V3"),
        Pin::power("2", "VDDIO", "+3V3"),
        Pin::power("3", "VCORE", "+1V8"),
        Pin::power("4", "GND", "GND"),
    ];
    let bench = supplied("+3V3", 3.3)
        .volts("+1V8", 1.8)
        .part("U2", "Test:MCU", "MCU", &pins);
    let answer = bench.build().run("consumption", &[("ic", "0.002")]);
    assert_eq!(answer.entries.len(), 1, "{:#?}", answer.entries);
    assert_eq!(answer.entries[0].title, "+3V3 current");
    close(found(&answer.entries[0], "Total current"), [2e-3; 3]);
}

#[test]
fn a_linear_regulator_passes_its_load_on() {
    let bench = || regulator(supplied("+5V", 5.0)).current("+3V3", 0.05);
    let without = entry(bench(), "+5V current", &[]);
    close(found(&without, "Counted current"), [0.05; 3]);
    assert!(reason(&figure(&without, "Total current").value).contains("U1"));
    // 50 mA and 1 mA of its own
    let with = entry(bench(), "+5V current", &[("ic", "0.001")]);
    close(found(&with, "Total current"), [0.051; 3]);
}

#[test]
fn a_buck_converter_takes_its_power() {
    let pins = [
        Pin::power("1", "VIN", "+5V"),
        Pin::power("2", "GND", "GND"),
        Pin::output("3", "SW", "/SW"),
    ];
    let bench = supplied("+5V", 5.0)
        .volts("+3V3", 3.3)
        .current("+3V3", 0.1)
        .part("U1", "Regulator_Switching:Buck", "BUCK", &pins)
        .inductor("L1", "2u2", ["/SW", "+3V3"]);
    // 330 mW at 80 % are 412.5 mW, 82.5 mA from 5 V
    let entry = entry(bench, "+5V current", &[("efficiency", "80")]);
    close(found(&entry, "Counted current"), [0.0825; 3]);
}

#[test]
fn a_stated_current_replaces_the_parts() {
    let bench = mcu(supplied("+3V3", 3.3), "U2", "+3V3", "/IO")
        .resistor("R1", "1k", ["+3V3", "GND"])
        .current("+3V3", 0.2);
    let entry = entry(bench, "+3V3 current", &[]);
    close(found(&entry, "Total current"), [0.2; 3]);
    close(found(&entry, "Stated current"), [0.2; 3]);
    assert_eq!(rows(&entry, "Consumers"), 2);
}

#[test]
fn an_led_to_ground_counts() {
    let bench = supplied("+3V3", 3.3)
        .resistor("R1", "1k3", ["+3V3", "/LED"])
        .field("R1", "Tolerance", "0%");
    let bench = mcu(led(bench, "D1", ["/LED", "GND"]), "U2", "+3V3", "/IO");
    let entry = entry(bench, "+3V3 current", &[]);
    // (3.3 - 2.0) V over 1.3k is 1 mA; 2.2 V leave 1.1 V and 1.8 V leave 1.5 V
    let amps = [1.1 / 1.3e3, 1e-3, 1.5 / 1.3e3];
    close(found(&entry, "Counted current"), amps);
    assert_eq!(rows(&entry, "Consumers"), 2, "D1 and U2");
}

#[test]
fn an_led_on_a_pin_is_a_switched_load() {
    let bench = supplied("+3V3", 3.3)
        .resistor("R1", "1k3", ["/K", "/PIN"])
        .field("R1", "Tolerance", "0%");
    let bench = mcu(led(bench, "D1", ["+3V3", "/K"]), "U2", "+3V3", "/PIN");
    let entry = entry(bench, "+3V3 current", &[]);
    close(
        found(&entry, "Switched loads"),
        [1.1 / 1.3e3, 1e-3, 1.5 / 1.3e3],
    );
    assert_eq!(rows(&entry, "Consumers"), 1, "only U2");
}

#[test]
fn an_led_without_data_says_so() {
    let bench = supplied("+3V3", 3.3).resistor("R1", "1k", ["+3V3", "/LED"]);
    let bench = led_without_data(bench, "D1", ["/LED", "GND"]);
    let bench = mcu(bench, "U2", "+3V3", "/IO");
    let entry = entry(bench, "+3V3 current", &[("ic", "0")]);
    let why = reason(&figure(&entry, "Total current").value).to_owned();
    assert!(why.contains("D1"), "{why}");
}

#[test]
fn a_button_with_its_pull_up_is_a_switched_load() {
    let button = [
        Pin::passive("1", "1", "/BTN"),
        Pin::passive("2", "2", "GND"),
    ];
    let bench = supplied("+3V3", 3.3)
        .resistor("R1", "3k3", ["+3V3", "/BTN"])
        .field("R1", "Tolerance", "0%")
        .part("SW1", "Switch:SW_Push", "SW_Push", &button);
    let entry = entry(mcu(bench, "U2", "+3V3", "/BTN"), "+3V3 current", &[]);
    close(found(&entry, "Switched loads"), [1e-3; 3]);
    assert_eq!(rows(&entry, "Consumers"), 1, "only U2");
}

#[test]
fn what_is_behind_a_diode_counts_on_the_supply() {
    let diode = [
        Pin::passive("1", "K", "/VIN"),
        Pin::passive("2", "A", "+5V"),
    ];
    let bench = supplied("+5V", 5.0)
        .part("D1", "Device:D_Schottky", "D_Schottky", &diode)
        .field("D1", "MPN", "BENCH-D")
        .resistor("R1", "4k7", ["/VIN", "GND"])
        .field("R1", "Tolerance", "0%");
    let bench = mcu(bench, "U2", "/VIN", "/IO");
    let answer = bench.build().run("consumption", &[("ic", "0")]);
    assert_eq!(answer.entries.len(), 1, "{:#?}", answer.entries);
    // 5 V less 0.3 V, at most 0.5 V, over 4.7k
    close(
        found(&answer.entries[0], "Total current"),
        [4.5 / 4.7e3, 1e-3, 1e-3],
    );
}

#[test]
fn a_backup_pin_has_its_own_current() {
    let pins = [
        Pin::power("1", "VDD", "+3V3"),
        Pin::power("2", "VBAT", "+BATT"),
        Pin::power("3", "GND", "GND"),
    ];
    let bench = bench()
        .volts("+3V3", 3.3)
        .volts("+BATT", 3.0)
        .part("U2", "Test:MCU", "MCU", &pins)
        .field("U2", "MPN", "BENCH-RTC");
    let entry = entry(fed(bench, "J1", "+BATT"), "+BATT current", &[]);
    close(found(&entry, "Total current"), [2e-7; 3]);
}

#[test]
fn what_carries_no_direct_current_does_not_count() {
    // A pull-up that nothing pulls down, a capacitor, and a resistor between two grounds
    let bench = supplied("+3V3", 3.3)
        .resistor("R1", "10k", ["+3V3", "/RST"])
        .capacitor("C1", "100n", ["/RST", "GND"])
        .capacitor("C2", "100n", ["+3V3", "GND"])
        .resistor("R2", "1k", ["GND", "GNDA"]);
    let bench = mcu(bench, "U2", "+3V3", "/IO");
    let entry = entry(bench, "+3V3 current", &[("ic", "0.001")]);
    close(found(&entry, "Total current"), [1e-3; 3]);
    assert_eq!(rows(&entry, "Consumers"), 1, "only U2");
    assert_eq!(rows(&entry, "Switched loads"), 0);
}

#[test]
fn a_supply_that_is_off_has_no_entry() {
    let bench = regulator(supplied("+5V", 5.0))
        .resistor("R1", "1k", ["+3V3", "GND"])
        .build();
    assert_eq!(bench.run("consumption", &[]).entries.len(), 1);
    let absent = bench.states().into_iter().find(|s| *s == "J1 absent");
    let cx = bench.circuit_in(absent.expect("the only supply can be absent"));
    let answer = run(&cx, "consumption", &[]);
    assert!(answer.entries.is_empty(), "{:#?}", answer.entries);
}

#[test]
fn the_dividers_on_a_battery() {
    let bench = Bench::schematic("leak-7_battery_dividers")
        .volts("+BATT", 3.7)
        .build();
    let answer = bench.run("consumption", &[]);
    let battery = answer.entries.iter().find(|e| e.title == "+BATT current");
    let battery = battery.expect("an entry for the battery");
    // R1 and R2 of 100k each are always on it
    let r1 = bench.circuit().find_part("R1").unwrap();
    assert!(battery.subjects.contains(&Item::Part(r1)));
    let table = battery.table("Consumers").unwrap();
    let pair = table.rows.iter().find(
        |row| matches!(&row[2], Cell::Value { value: Value::Text { text } } if text == "R1, R2"),
    );
    let Cell::Value { value } = &pair.unwrap()[3] else {
        panic!("{table:?}");
    };
    assert!((numbers(value)[1] - 3.7 / 200e3).abs() < 1e-12);
}

#[test]
fn each_colour_of_a_common_anode_led_counts() {
    let pins = [
        Pin::passive("1", "A", "+5V"),
        Pin::passive("2", "RK", "/R"),
        Pin::passive("3", "GK", "/G"),
        Pin::passive("4", "BK", "/B"),
    ];
    let mut bench = supplied("+5V", 5.0)
        .part("D1", "Device:LED_ARGB", "RGB", &pins)
        .field("D1", "MPN", "BENCH-LED");
    for (name, net) in [("R1", "/R"), ("R2", "/G"), ("R3", "/B")] {
        bench = bench
            .resistor(name, "3k", [net, "GND"])
            .field(name, "Tolerance", "0%");
    }
    let entry = entry(
        mcu(bench, "U2", "+5V", "/IO"),
        "+5V current",
        &[("ic", "0")],
    );
    // 5 V less 1.8 to 2.2 V over 3k for each
    close(found(&entry, "Total current"), [2.8e-3, 3e-3, 3.2e-3]);
    assert_eq!(rows(&entry, "Consumers"), 4, "three colours and U2");
}

/// A second regulator from a net to +3V3
fn second_regulator(bench: Bench, input: &str) -> Bench {
    let pins = [
        Pin::power("1", "GND", "GND"),
        Pin::power_out("2", "VO", "+3V3"),
        Pin::power("3", "VI", input),
    ];
    bench.part("U3", "Regulator_Linear:AMS1117-3.3", "AMS1117-3.3", &pins)
}

#[test]
fn regulators_in_parallel_have_one_load() {
    let bench = second_regulator(regulator(supplied("+5V", 5.0)), "+5V")
        .resistor("R1", "3k3", ["+3V3", "GND"])
        .field("R1", "Tolerance", "0%");
    let entry = entry(bench, "+5V current", &[("ic", "0")]);
    close(found(&entry, "Total current"), [1e-3; 3]);
}

#[test]
fn a_load_that_two_supplies_feed_is_unknown_on_both() {
    let or = |bench: Bench, name: &str, anode: &str| {
        let pins = [
            Pin::passive("1", "K", "/VIN"),
            Pin::passive("2", "A", anode),
        ];
        bench.part(name, "Device:D_Schottky", "D_Schottky", &pins)
    };
    let bench = fed(supplied("+5V", 5.0).volts("+BATT", 5.0), "J2", "+BATT")
        .resistor("R2", "10k", ["+5V", "GND"])
        .field("R2", "Tolerance", "0%");
    let bench = or(or(bench, "D1", "+5V"), "D2", "+BATT");
    let bench = mcu(mcu(bench, "U2", "/VIN", "/IO"), "U4", "+5V", "/IO4");
    let entry = entry(bench, "+5V current", &[("ic", "0.1")]);
    close(found(&entry, "Counted current"), [0.1005; 3]);
    assert!(reason(&figure(&entry, "Total current").value).contains("D1"));
    let why = why_unknown(&entry, "Load on /VIN");
    assert!(why.contains("D1") && why.contains("D2"), "{why}");
}

#[test]
fn resistors_with_a_zener_diode_are_unknown() {
    let zener = [Pin::passive("1", "K", "/Z"), Pin::passive("2", "A", "GND")];
    let bench = supplied("+12V", 12.0)
        .resistor("R1", "1k", ["+12V", "/Z"])
        .resistor("R2", "12k", ["/Z", "GND"])
        .part("D1", "Device:D_Zener", "5V1", &zener);
    let entry = entry(
        mcu(bench, "U2", "+12V", "/IO"),
        "+12V current",
        &[("ic", "0")],
    );
    assert!(reason(&figure(&entry, "Total current").value).contains("R1"));
    let why = why_unknown(&entry, "R1");
    assert!(why.contains("D1"), "{why}");
}

#[test]
fn a_connector_on_a_made_rail_is_named() {
    let bench = fed(regulator(supplied("+5V", 5.0)), "J2", "+3V3");
    let entry = entry(bench, "+5V current", &[("ic", "0.001")]);
    close(found(&entry, "Total current"), [1e-3; 3]);
    let is_named = |n: &String| n.contains("J2") && n.contains("does not count");
    assert!(entry.notes.iter().any(is_named), "{:?}", entry.notes);
}
