//! Voltage dividers (RPT-6)

use erc_calc::test_support::{Bench, Pin, close, figure, numbers, reason};
use erc_calc::{Cell, Entry, Item};

/// 12 V over 30 kΩ and 10 kΩ, 1 % each, into an MCU
fn divider() -> Bench {
    Bench::new()
        .resistor("R1", "30k", ["+12V", "/ADC"])
        .resistor("R2", "10k", ["/ADC", "GND"])
        .field("R1", "Tolerance", "1%")
        .field("R2", "Tolerance", "1%")
        .part("U1", "Test:MCU", "MCU", &[Pin::input("1", "PA0", "/ADC")])
}

fn found(entry: &Entry, name: &str) -> [f64; 3] {
    numbers(&figure(entry, name).value)
}

#[test]
fn two_resistors_by_hand() {
    let bench = divider().build();
    let entry = bench.entry("divider", &[]);
    assert_eq!(entry.title, "/ADC from +12V");
    // The ends: 9.9 kΩ under 30.3 kΩ, and 10.1 kΩ under 29.7 kΩ
    let (low, high) = (9.9 / 40.2, 10.1 / 39.8);
    close(found(&entry, "Ratio"), [low, 0.25, high]);
    close(found(&entry, "Coefficient"), [1.0 / high, 4.0, 1.0 / low]);
    close(found(&entry, "Tap voltage"), [12.0 * low, 3.0, 12.0 * high]);
    close(found(&entry, "Source impedance"), [7425.0, 7500.0, 7575.0]);
    close(
        found(&entry, "Divider current"),
        [12.0 / 40.4e3, 0.3e-3, 12.0 / 39.6e3],
    );
    let sources = &figure(&entry, "Tap voltage").inputs;
    let names: Vec<&str> = sources.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["+12V", "R1", "R1 tolerance", "R2", "R2 tolerance"]);
}

#[test]
fn it_names_its_parts_and_nets() {
    let bench = divider().build();
    let cx = bench.circuit();
    let entry = bench.entry("divider", &[]);
    for part in ["R1", "R2", "U1"] {
        assert!(
            entry
                .subjects
                .contains(&Item::Part(cx.find_part(part).unwrap()))
        );
    }
    for net in ["/ADC", "+12V"] {
        assert!(
            entry
                .subjects
                .contains(&Item::Net(cx.find_net(net).unwrap()))
        );
    }
}

#[test]
fn what_no_source_states_is_unknown_with_the_reason() {
    let entry = divider().build().entry("divider", &[]);
    assert!(reason(&figure(&entry, "Highest voltage, resistors").value).contains("R1"));
    assert!(reason(&figure(&entry, "Highest voltage, pins").value).contains("U1.1"));
    assert!(reason(&figure(&entry, "Shift by leakage").value).contains("U1.1"));
}

/// 1 MΩ, 1 MΩ and 1.98 MΩ over 20 kΩ, exact, from a net without a voltage
fn chain() -> Bench {
    let mut bench = Bench::new()
        .resistor("R1", "1M", ["/HV", "/X"])
        .resistor("R2", "1M", ["/X", "/Y"])
        .resistor("R3", "1.98M", ["/Y", "/ADC"])
        .resistor("R4", "20k", ["/ADC", "GND"])
        .part("U1", "Test:MCU", "MCU", &[Pin::input("1", "PA0", "/ADC")]);
    for part in ["R1", "R2", "R3", "R4"] {
        bench = bench
            .field(part, "Tolerance", "0%")
            .field(part, "Power", "0.1W")
            .field(part, "MPN", "BENCH-HV");
    }
    bench.part_file(
        "bench.toml",
        r#"
[docs]
TEST = "Made up for this test"

[[part]]
name = "BENCH-HV"
match = ["BENCH-HV"]

[part.passive]
working_voltage = { is = 200.0, doc = "TEST p. 1" }
"#,
    )
}

#[test]
fn a_chain_takes_what_its_weakest_resistor_takes() {
    let entry = chain().build().entry("divider", &[("top", "400")]);
    close(found(&entry, "Tap voltage"), [2.0; 3]);
    // R3 has 1.98 MΩ of 4 MΩ: 200 V across it with 404.04 V on top. Its 0.1 W would allow 445 V across it.
    close(
        found(&entry, "Highest voltage, resistors"),
        [200.0 / 0.495; 3],
    );
    let rows = &entry.table("Resistors").unwrap().rows;
    let volts = |row: usize| match &rows[row][2] {
        Cell::Value { value } => numbers(value),
        other => panic!("{other:?}"),
    };
    close(volts(0), [100.0; 3]);
    close(volts(2), [198.0; 3]);
    close(volts(3), [2.0; 3]);
    assert!(entry.notes.is_empty(), "{:?}", entry.notes);

    let over = chain().build().entry("divider", &[("top", "500")]);
    assert_eq!(
        over.notes,
        ["The top voltage is higher than the resistors take."]
    );
}

#[test]
fn a_top_without_a_voltage_leaves_the_ratio() {
    let entry = chain().build().entry("divider", &[]);
    close(found(&entry, "Ratio"), [0.005; 3]);
    assert!(reason(&figure(&entry, "Tap voltage").value).contains("/HV"));
    assert!(entry.curves.is_empty());
}

#[test]
fn a_series_resistor_to_the_pin_is_named() {
    let bench = Bench::new()
        .resistor("R1", "30k", ["+12V", "/TAP"])
        .resistor("R2", "10k", ["/TAP", "GND"])
        .resistor("R3", "1k", ["/TAP", "/ADC"])
        .part("U1", "Test:MCU", "MCU", &[Pin::input("1", "PA0", "/ADC")]);
    let entry = bench.build().entry("divider", &[]);
    assert_eq!(entry.title, "/TAP from +12V");
    assert!(
        entry.notes.iter().any(|n| n.contains("R3")),
        "{:?}",
        entry.notes
    );
}

#[test]
fn the_high_voltage_schematic() {
    let bench = Bench::schematic("pas-23_high_voltage_divider")
        .volts("/HV_BUS", 400.0)
        .volts("/HV_NEG", -400.0)
        .build();
    let answer = bench.run("divider", &[]);
    let positive = answer.entries.iter().find(|e| e.title.ends_with("/HV_BUS"));
    let positive = positive.expect("the divider of /HV_BUS");
    // 10 kΩ under four times 1 MΩ
    let [low, nominal, high] = found(positive, "Tap voltage");
    close([nominal], [400.0 * 10.0 / 4010.0]);
    assert!(low < nominal && nominal < high);
    let negative = answer.entries.iter().find(|e| e.title.ends_with("/HV_NEG"));
    let tap = found(negative.expect("the divider of /HV_NEG"), "Tap voltage");
    assert!(tap[0] < tap[1] && tap[1] < 0.0, "{tap:?}");
}

#[test]
fn a_board_without_dividers_says_so() {
    let answer = Bench::new().build().run("divider", &[]);
    assert!(answer.entries.is_empty());
    assert_eq!(answer.notes.len(), 1);
}
