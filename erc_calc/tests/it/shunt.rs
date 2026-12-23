//! Current shunts (RPT-11)

use erc_calc::test_support::{Bench, Built, Pin, close, figure, numbers, reason};
use erc_calc::{Cell, Entry, Item, Unit, Value};

/// The reference of the MCU's ADC, V
const VDDA: f64 = 3.3;
/// The highest output of an INA181 at 3.3 V: 0.03 V below its supply (SBOS793H table 6.5)
const INA_TOP: f64 = 3.27;

fn found(entry: &Entry, name: &str) -> [f64; 3] {
    numbers(&figure(entry, name).value)
}

fn nominal(entry: &Entry, name: &str) -> f64 {
    found(entry, name)[1]
}

/// The two ends of the measured range
fn range(entry: &Entry) -> [f64; 2] {
    match figure(entry, "Measured range").value {
        Value::Range { low, high, unit } => {
            assert_eq!(unit, Unit::Ampere);
            [low, high]
        }
        ref other => panic!("no range but {other:?}"),
    }
}

fn titled<'a>(entries: &'a [Entry], title: &str) -> &'a Entry {
    let titles: Vec<&str> = entries.iter().map(|e| e.title.as_str()).collect();
    let entry = entries.iter().find(|e| e.title == title);
    entry.unwrap_or_else(|| panic!("no entry {title} among {titles:?}"))
}

fn cell(entry: &Entry, row: usize, column: usize) -> &Value {
    let table = entry
        .table("Resistors")
        .expect("the table of the resistors");
    match &table.rows[row][column] {
        Cell::Value { value } => value,
        other @ Cell::Item { .. } => panic!("no value but {other:?}"),
    }
}

fn has_note(entry: &Entry, text: &str) -> bool {
    entry.notes.iter().any(|n| n.contains(text))
}

fn no_entry(bench: Bench) {
    let answer = bench.build().run("shunt", &[]);
    let titles: Vec<&str> = answer.entries.iter().map(|e| e.title.as_str()).collect();
    assert!(titles.is_empty(), "{titles:?}");
    assert!(!answer.notes.is_empty());
}

/// An exact resistor
fn exact(bench: Bench, name: &str, value: &str, nets: [&str; 2]) -> Bench {
    bench
        .resistor(name, value, nets)
        .field(name, "Tolerance", "0%")
}

/// An INA181 at 3.3 V
fn ina(bench: Bench, name: &str, value: &str, [plus, minus, reference, out]: [&str; 4]) -> Bench {
    let pins = [
        Pin::output("1", "OUT", out),
        Pin::power("2", "GND", "GND"),
        Pin::input("3", "IN+", plus),
        Pin::input("4", "IN-", minus),
        Pin::power("5", "VS", "+3V3"),
        Pin::input("6", "REF", reference),
    ];
    bench.part(name, "Amplifier_Current:INA181", value, &pins)
}

/// A single TLV9001 at 3.3 V: its output stays 0.02 V away from both supplies (SBOS833R section 7.10)
fn op_amp(bench: Bench, name: &str, [plus, minus, out]: [&str; 3]) -> Bench {
    let pins = [
        Pin::output("1", "~", out),
        Pin::power("2", "V-", "GND"),
        Pin::input("3", "+", plus),
        Pin::input("4", "-", minus),
        Pin::power("5", "V+", "+3V3"),
    ];
    bench.part(name, "Amplifier_Operational:TLV9001xDBV", "TLV9001", &pins)
}

/// An MCU with PA0, an ADC input, on `net`
fn mcu(bench: Bench, name: &str, net: &str) -> Bench {
    let pins = [
        Pin::power("4", "VDDA", "+3V3"),
        Pin::power("5", "VSSA", "GND"),
        Pin::io("7", "PA0", net),
    ];
    bench
        .part(name, "MCU_ST_STM32G0:STM32G071KBTx", "STM32G071KBT6", &pins)
        .capacitor("C9", "100n", ["+3V3", "GND"])
}

/// A terminal block for the source and the load, so that the current has a way
fn load(bench: Bench, from: &str, to: &str) -> Bench {
    let pins = [
        Pin::passive("1", "Pin_1", from),
        Pin::passive("2", "Pin_2", to),
    ];
    bench.part("J1", "Connector:Conn_01x02_Pin", "Load", &pins)
}

/// 10 mΩ, 1 %, 1 W, in front of a load of 5 A, with an INA181A1 (gain 20) and an ADC
fn sensed() -> Bench {
    let bench = Bench::new()
        .resistor("R1", "10m", ["+12V", "/LOAD"])
        .field("R1", "Tolerance", "1%")
        .field("R1", "Power", "1W")
        .current("/LOAD", 5.0);
    let bench = ina(bench, "U1", "INA181A1", ["+12V", "/LOAD", "GND", "/OUT"]);
    load(mcu(bench, "U2", "/OUT"), "/LOAD", "GND")
}

fn entry(bench: Bench) -> Entry {
    bench.build().entry("shunt", &[])
}

#[test]
fn an_empty_board_has_no_entries_and_says_why() {
    let answer = Bench::new().build().run("shunt", &[]);
    assert!(answer.entries.is_empty());
    assert!(!answer.notes.is_empty());
}

#[test]
fn a_sense_amplifier_by_hand() {
    let entry = entry(sensed());
    assert_eq!(entry.title, "R1 with U1");
    // 5 A in 9.9, 10 and 10.1 mΩ
    close(found(&entry, "Current"), [5.0; 3]);
    close(found(&entry, "Shunt voltage"), [49.5e-3, 50e-3, 50.5e-3]);
    close(found(&entry, "Power"), [0.2475, 0.25, 0.2525]);
    // 1 W = I² 10.1 mΩ
    let limit = (1.0_f64 / 10.1e-3).sqrt();
    close(found(&entry, "Highest current, resistors"), [limit; 3]);
    // 20 times the shunt voltage, and 0 V without a current
    close(found(&entry, "Gain"), [20.0; 3]);
    close(found(&entry, "Output at the current"), [0.99, 1.0, 1.01]);
    close(found(&entry, "Output without current"), [0.0; 3]);
    // 3.27 V over 20 times 10 mΩ; the ADC would take 3.3 V
    let highest = [INA_TOP / 0.202, INA_TOP / 0.2, INA_TOP / 0.198];
    close(found(&entry, "Highest measured current"), highest);
    close(range(&entry), [0.0, INA_TOP / 0.2]);
    let used = [99.0 / INA_TOP, 100.0 / INA_TOP, 101.0 / INA_TOP];
    close(found(&entry, "Range used"), used);
    assert!(entry.notes.is_empty(), "{:?}", entry.notes);
}

#[test]
fn it_names_its_sources() {
    let entry = entry(sensed());
    let inputs = &figure(&entry, "Shunt voltage").inputs;
    let names: Vec<&str> = inputs.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["/LOAD current", "R1", "R1 tolerance"]);
    assert!(entry.figures.iter().all(|f| !f.help.is_empty()));
}

#[test]
fn it_names_its_parts_and_nets() {
    let bench = sensed().build();
    let cx = bench.circuit();
    let entry = bench.entry("shunt", &[]);
    for part in ["R1", "U1", "U2"] {
        let item = Item::Part(cx.find_part(part).unwrap());
        assert!(entry.subjects.contains(&item), "{part}");
    }
    for net in ["+12V", "/LOAD", "/OUT"] {
        let item = Item::Net(cx.find_net(net).unwrap());
        assert!(entry.subjects.contains(&item), "{net}");
    }
}

#[test]
fn the_curve_goes_over_the_range() {
    let entry = entry(sensed());
    let [curve] = entry.curves.as_slice() else {
        panic!("one curve, not {}", entry.curves.len());
    };
    let names: Vec<&str> = curve.lines.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["Nominal", "Lowest", "Highest"]);
    let line = &curve.lines[0].points;
    close(line[0], [0.0, 0.0]);
    close(*line.last().unwrap(), [INA_TOP / 0.2, INA_TOP]);
    close(curve.marks[0].at, [5.0, 1.0]);
}

#[test]
fn each_input_counts() {
    let bench = sensed().build();
    // 2 A in 10 mΩ, times 20
    let entry = bench.entry("shunt", &[("current", "2")]);
    close([nominal(&entry, "Output at the current")], [0.4]);
    // 5 A in 10 mΩ, times 50
    let entry = bench.entry("shunt", &[("gain", "50")]);
    close([nominal(&entry, "Output at the current")], [2.5]);
    close(
        [nominal(&entry, "Highest measured current")],
        [INA_TOP / 0.5],
    );
    // 2 V over 20 times 10 mΩ
    let entry = bench.entry("shunt", &[("full_scale", "2")]);
    close([nominal(&entry, "Highest measured current")], [10.0]);
    // 4096 steps of the 3.3 V of the reference, not of what the amplifier reaches
    let entry = bench.entry("shunt", &[("bits", "12")]);
    let step = VDDA / 4096.0;
    let steps = [step / 0.202, step / 0.2, step / 0.198];
    close(found(&entry, "Current per ADC step"), steps);
}

#[test]
fn what_no_source_states_is_unknown_with_the_reason() {
    let bench = Bench::new().resistor("R1", "10m", ["+12V", "/LOAD"]);
    let bench = ina(bench, "U1", "BENCH-AMP", ["+12V", "/LOAD", "GND", "/OUT"]).field(
        "U1",
        "MPN",
        "BENCH-AMP",
    );
    let entry = entry(load(bench, "/LOAD", "GND"));
    let reason = |name: &str| reason(&figure(&entry, name).value).to_owned();
    for name in ["Current", "Shunt voltage", "Power", "Output at the current"] {
        let reason = reason(name);
        assert!(
            reason.contains("R1") && reason.contains("/LOAD"),
            "{reason}"
        );
    }
    assert!(reason("Highest current, resistors").contains("power of R1"));
    assert!(reason("Gain").contains("U1"));
    assert!(reason("Highest measured current").contains("out_headroom"));
    assert!(reason("Current per ADC step").contains("bits"));
    // The tolerance is assumed, 5 %
    close(found(&entry, "Resistance"), [9.5e-3, 10e-3, 10.5e-3]);
}

#[test]
fn a_part_file_gives_the_gain_with_its_error() {
    let data = r#"
[docs]
TEST = "Made up for this test"

[[part]]
name = "BENCH-AMP"
match = ["BENCH-AMP"]

[part.figures]
gain = { min = 9.0, typ = 10.0, max = 11.0, doc = "TEST p. 1" }
out_headroom = { max = 0.3, doc = "TEST p. 1" }
"#;
    let bench = exact(Bench::new(), "R1", "100m", ["+12V", "/LOAD"]).current("/LOAD", 1.0);
    let bench = ina(bench, "U1", "BENCH-AMP", ["+12V", "/LOAD", "GND", "/OUT"]).field(
        "U1",
        "MPN",
        "BENCH-AMP",
    );
    let entry = entry(load(bench, "/LOAD", "GND").part_file("bench.toml", data));
    // 0.1 V times 9, 10 and 11; 3.0 V over 1.1, 1.0 and 0.9 V for each ampere
    close(found(&entry, "Output at the current"), [0.9, 1.0, 1.1]);
    let highest = [3.0 / 1.1, 3.0, 3.0 / 0.9];
    close(found(&entry, "Highest measured current"), highest);
}

#[test]
fn too_much_current_is_noted() {
    // 20 A: 4 W in a 1 W resistor, and 4 V at the output of 3.27 V
    let entry = sensed().build().entry("shunt", &[("current", "20")]);
    assert!(has_note(&entry, "rated power"), "{:?}", entry.notes);
    assert!(
        has_note(&entry, "the reading stops at"),
        "{:?}",
        entry.notes
    );
    close([nominal(&entry, "Output at the current")], [4.0]);
    // Between 3.27 V / 0.202 and 3.27 V / 0.2: only the worst parts clip
    let entry = sensed().build().entry("shunt", &[("current", "16.3")]);
    assert!(has_note(&entry, "tolerances at their worst"));
}

#[test]
fn a_reference_in_the_middle_measures_both_directions() {
    let bench = exact(Bench::new(), "R1", "10m", ["+12V", "/LOAD"]).current("/LOAD", 2.0);
    let bench = exact(bench, "R2", "10k", ["+3V3", "/REF"]);
    let bench = exact(bench, "R3", "10k", ["/REF", "GND"]);
    let bench = ina(bench, "U1", "INA181A1", ["+12V", "/LOAD", "/REF", "/OUT"]);
    let entry = entry(load(bench, "/LOAD", "GND"));
    // 1.65 V without a current, 0.2 V for each ampere
    close(found(&entry, "Output without current"), [1.65; 3]);
    close(found(&entry, "Output at the current"), [2.05; 3]);
    close(range(&entry), [-1.65 / 0.2, (INA_TOP - 1.65) / 0.2]);
}

#[test]
fn parallel_resistors_are_one_shunt() {
    let bench = exact(Bench::new(), "R1", "10m", ["+12V", "/LOAD"]).field("R1", "Power", "1W");
    let bench = exact(bench, "R2", "30m", ["/LOAD", "+12V"]).field("R2", "Power", "1W");
    let bench = ina(bench, "U1", "INA181A1", ["+12V", "/LOAD", "GND", "/OUT"]);
    let entry = entry(load(bench, "/LOAD", "GND").current("/LOAD", 10.0));
    assert_eq!(entry.title, "R1, R2 with U1");
    // 7.5 mΩ: 75 mV, 0.75 W, of which 7.5 A and 0.5625 W in R1
    close(found(&entry, "Resistance"), [7.5e-3; 3]);
    close(found(&entry, "Shunt voltage"), [75e-3; 3]);
    close(found(&entry, "Power"), [0.75; 3]);
    close(numbers(cell(&entry, 0, 2)), [7.5; 3]);
    close(numbers(cell(&entry, 0, 3)), [0.5625; 3]);
    close(numbers(cell(&entry, 1, 2)), [2.5; 3]);
    close(numbers(cell(&entry, 1, 3)), [0.1875; 3]);
    // R1 is first at its 1 W: 10 A of its own, three quarters of the whole
    close(
        found(&entry, "Highest current, resistors"),
        [10.0 / 0.75; 3],
    );
}

#[test]
fn two_amplifiers_on_one_shunt_are_two_entries() {
    let bench = exact(Bench::new(), "R1", "10m", ["+12V", "/LOAD"]);
    let bench = ina(bench, "U1", "INA181A1", ["+12V", "/LOAD", "GND", "/HIGH"]);
    let bench = ina(bench, "U2", "INA181A4", ["+12V", "/LOAD", "GND", "/LOW"]);
    let answer = load(bench, "/LOAD", "GND").build().run("shunt", &[]);
    assert_eq!(answer.entries.len(), 2);
    let highest = |title| nominal(titled(&answer.entries, title), "Highest measured current");
    // Gains of 20 and 200
    close([highest("R1 with U1")], [INA_TOP / 0.2]);
    close([highest("R1 with U2")], [INA_TOP / 2.0]);
}

#[test]
fn a_shared_rail_says_nothing_about_one_shunt() {
    let bench = exact(Bench::new(), "R1", "10m", ["+12V", "/A"]).current("+12V", 9.0);
    let bench = exact(bench, "R2", "10m", ["+12V", "/B"]).current("/B", 2.0);
    let bench = ina(bench, "U1", "INA181A1", ["+12V", "/A", "GND", "/OUT1"]);
    let bench = ina(bench, "U2", "INA181A1", ["+12V", "/B", "GND", "/OUT2"]);
    let answer = load(bench, "/A", "/B").build().run("shunt", &[]);
    let first = figure(titled(&answer.entries, "R1 with U1"), "Current");
    assert!(reason(&first.value).contains("/A"));
    close(
        found(titled(&answer.entries, "R2 with U2"), "Current"),
        [2.0; 3],
    );
}

/// 10 mΩ in the return of a load, amplified by 1 + 19 kΩ / 1 kΩ
fn non_inverting(tolerance: &str) -> Bench {
    let bench = exact(Bench::new(), "R1", "10m", ["/SENSE", "GND"]).current("/SENSE", 2.0);
    let bench = bench
        .resistor("R2", "19k", ["/OUT", "/FB"])
        .field("R2", "Tolerance", tolerance)
        .resistor("R3", "1k", ["/FB", "GND"])
        .field("R3", "Tolerance", tolerance);
    load(
        op_amp(bench, "U1", ["/SENSE", "/FB", "/OUT"]),
        "+12V",
        "/SENSE",
    )
}

#[test]
fn a_non_inverting_op_amp() {
    let entry = entry(non_inverting("1%"));
    assert_eq!(entry.title, "R1 with U1");
    // 18.81 kΩ over 1.01 kΩ, and 19.19 kΩ over 0.99 kΩ
    let gain = [1.0 + 18.81 / 1.01, 20.0, 1.0 + 19.19 / 0.99];
    close(found(&entry, "Gain"), gain);
    close(
        found(&entry, "Output at the current"),
        gain.map(|g| g * 0.02),
    );
    // The output goes from 0.02 V to 3.28 V, 0.2 V for each ampere
    close(range(&entry), [0.1, 16.4]);
    // No ADC reads it
    let entry = non_inverting("0%")
        .build()
        .entry("shunt", &[("bits", "12")]);
    let step = &figure(&entry, "Current per ADC step").value;
    assert!(reason(step).contains("full_scale"));
}

#[test]
fn a_difference_amplifier() {
    let bench = exact(Bench::new(), "R1", "10m", ["+12V", "/LOAD"]).current("/LOAD", 1.0);
    let bench = exact(bench, "R2", "1k", ["+12V", "/P"]);
    let bench = exact(bench, "R3", "50k", ["/P", "+1V65"]).volts("+1V65", 1.65);
    let bench = exact(bench, "R4", "1k", ["/LOAD", "/N"]);
    let bench = exact(bench, "R5", "50k", ["/N", "/OUT"]);
    let bench = op_amp(bench, "U1", ["/P", "/N", "/OUT"]);
    let entry = entry(load(bench, "/LOAD", "GND"));
    // 50 times 10 mV on top of the reference; the 12 V at both ends cancel
    close(found(&entry, "Gain"), [50.0; 3]);
    close(found(&entry, "Output without current"), [1.65; 3]);
    close(found(&entry, "Output at the current"), [2.15; 3]);
    close(range(&entry), [(0.02 - 1.65) / 0.5, (3.28 - 1.65) / 0.5]);
}

#[test]
fn an_adc_without_an_amplifier() {
    let bench = exact(Bench::new(), "R1", "0.1", ["/SENSE", "GND"])
        .resistor("R2", "100", ["/SENSE", "/ADC"])
        .capacitor("C1", "100n", ["/ADC", "GND"])
        .current("/SENSE", 1.0);
    let bench = load(mcu(bench, "U1", "/ADC"), "+12V", "/SENSE").build();
    let entry = bench.entry("shunt", &[("bits", "12")]);
    assert_eq!(entry.title, "R1 with U1.7");
    close(found(&entry, "Gain"), [1.0; 3]);
    close(range(&entry), [0.0, VDDA / 0.1]);
    close(found(&entry, "Range used"), [100.0 / 33.0; 3]);
    close(
        found(&entry, "Current per ADC step"),
        [VDDA / 4096.0 / 0.1; 3],
    );
}

#[test]
fn an_adc_behind_a_loaded_way_needs_its_full_scale() {
    let bench = exact(Bench::new(), "R1", "0.1", ["/SENSE", "GND"])
        .resistor("R2", "100", ["/SENSE", "/ADC"])
        .resistor("R3", "100k", ["/ADC", "GND"])
        .current("/SENSE", 1.0);
    let bench = load(mcu(bench, "U1", "/ADC"), "+12V", "/SENSE").build();
    let entry = bench.entry("shunt", &[("bits", "12")]);
    assert_eq!(entry.title, "R1 with U1.7");
    for name in ["Highest measured current", "Current per ADC step"] {
        let reason = reason(&figure(&entry, name).value);
        assert!(reason.contains("R3 changes the voltage"), "{reason}");
    }
    // 3.3 V over 0.1 Ω
    let entry = bench.entry("shunt", &[("bits", "12"), ("full_scale", "3.3")]);
    close(range(&entry), [0.0, 33.0]);
    close(found(&entry, "Current per ADC step"), [33.0 / 4096.0; 3]);
}

#[test]
fn an_adc_with_an_unknown_reference_voltage_is_named() {
    let pins = [
        Pin::power("4", "VDDA", "/VREF"),
        Pin::power("5", "VSSA", "GND"),
        Pin::io("7", "PA0", "/SENSE"),
    ];
    let bench = exact(Bench::new(), "R1", "0.1", ["/SENSE", "GND"])
        .part("U1", "MCU_ST_STM32G0:STM32G071KBTx", "STM32G071KBT6", &pins)
        .capacitor("C1", "100n", ["/VREF", "GND"]);
    let entry = entry(load(bench, "+12V", "/SENSE"));
    assert_eq!(entry.title, "R1 with U1.7");
    let highest = reason(&figure(&entry, "Highest measured current").value);
    assert!(highest.contains("/VREF"), "{highest}");
}

#[test]
fn a_monitor_without_an_output_needs_its_full_scale() {
    let pins = [
        Pin::input("10", "IN+", "+12V"),
        Pin::input("9", "IN-", "/LOAD"),
        Pin::input("8", "VBUS", "/LOAD"),
        Pin::power("7", "GND", "GND"),
        Pin::power("6", "VS", "+3V3"),
        Pin::input("5", "SCL", "/SCL"),
        Pin::io("4", "SDA", "/SDA"),
    ];
    let bench = exact(Bench::new(), "R1", "10m", ["+12V", "/LOAD"]).part(
        "U1",
        "Sensor_Energy:INA226",
        "INA226",
        &pins,
    );
    let bench = load(bench, "/LOAD", "GND").build();
    let entry = bench.entry("shunt", &[]);
    assert_eq!(entry.title, "R1 with U1");
    let highest = &figure(&entry, "Highest measured current").value;
    assert!(reason(highest).contains("full_scale"));
    // 81.92 mV over 10 mΩ both ways; 2.5 µV for each of the 32768 steps of a direction (SBOS547C p. 24)
    let entry = bench.entry("shunt", &[("full_scale", "0.08192"), ("bits", "16")]);
    close(found(&entry, "Highest measured current"), [8.192; 3]);
    close(range(&entry), [-8.192, 8.192]);
    close(found(&entry, "Current per ADC step"), [0.25e-3; 3]);
    assert!(has_note(&entry, "both directions"), "{:?}", entry.notes);
}

#[test]
fn a_shunt_with_four_terminals() {
    let pins = [
        Pin::passive("1", "~", "+12V"),
        Pin::passive("2", "~", "/S+"),
        Pin::passive("3", "~", "/S-"),
        Pin::passive("4", "~", "/LOAD"),
    ];
    for symbol in ["Device:R_Shunt", "Device:R_Shunt_US"] {
        let bench = Bench::new()
            .part("R1", symbol, "10m", &pins)
            .field("R1", "Tolerance", "0%")
            .current("/LOAD", 5.0);
        let bench = ina(bench, "U1", "INA181A1", ["/S+", "/S-", "GND", "/OUT"]);
        let entry = entry(load(bench, "/LOAD", "GND"));
        assert_eq!(entry.title, "R1 with U1", "{symbol}");
        close(found(&entry, "Shunt voltage"), [50e-3; 3]);
        close(found(&entry, "Output at the current"), [1.0; 3]);
    }
}

#[test]
fn filter_resistors_are_noted() {
    let bench = exact(Bench::new(), "R1", "10m", ["+12V", "/LOAD"])
        .resistor("R2", "10", ["+12V", "/P"])
        .resistor("R3", "10", ["/LOAD", "/N"])
        .capacitor("C1", "100n", ["/P", "/N"]);
    let bench = ina(bench, "U1", "INA181A1", ["/P", "/N", "GND", "/OUT"]);
    let entry = entry(load(bench, "/LOAD", "GND"));
    assert_eq!(entry.title, "R1 with U1");
    assert!(has_note(&entry, "can lower its gain"), "{:?}", entry.notes);
}

#[test]
fn a_shunt_that_nothing_reads_has_no_range() {
    let bench = exact(Bench::new(), "R1", "10m", ["+12V", "/LOAD"]).current("/LOAD", 5.0);
    let entry = entry(load(bench, "/LOAD", "GND"));
    assert_eq!(entry.title, "R1");
    close(found(&entry, "Power"), [0.25; 3]);
    assert!(entry.figure("Gain").is_none());
    assert!(entry.curves.is_empty());
    assert!(has_note(&entry, "No amplifier and no ADC"));
}

/// The op-amp holds the shunt voltage at its set point: it reads no current, and its output is a gate's voltage
#[test]
fn a_current_sink_has_no_measured_range() {
    let pins = [
        Pin::input("1", "G", "/GATE"),
        Pin::passive("2", "S", "/SENSE"),
        Pin::passive("3", "D", "/LOAD"),
    ];
    let bench = exact(Bench::new(), "R1", "0.5", ["/SENSE", "GND"]).part(
        "Q1",
        "Device:Q_NMOS_GSD",
        "NMOS",
        &pins,
    );
    let bench = op_amp(bench, "U1", ["/SET", "/SENSE", "/GATE"]);
    let answer = load(bench, "/LOAD", "/SET").build().run("shunt", &[]);
    for entry in &answer.entries {
        assert_eq!(entry.title, "R1");
        assert!(entry.figure("Measured range").is_none());
    }
}

#[test]
fn what_only_looks_like_a_shunt() {
    // Damping of a capacitor
    no_entry(
        Bench::new()
            .resistor("R1", "50m", ["+3V3", "/C"])
            .capacitor("C1", "100u", ["/C", "GND"]),
    );
    // A link, a resistor of 1 Ω, and a joint of two grounds
    for (value, nets) in [
        ("0", ["+12V", "/LOAD"]),
        ("1", ["+12V", "/LOAD"]),
        ("10m", ["GND", "AGND"]),
    ] {
        no_entry(load(
            Bench::new().resistor("R1", value, nets),
            nets[1],
            nets[0],
        ));
    }
    // A link across it takes the current
    let bridged =
        exact(Bench::new(), "R1", "10m", ["+12V", "/LOAD"]).resistor("R2", "0", ["+12V", "/LOAD"]);
    let bridged = ina(bridged, "U1", "INA181A1", ["+12V", "/LOAD", "GND", "/OUT"]);
    no_entry(load(bridged, "/LOAD", "GND"));
}

/// The loads of `ana-15_shunt_range`, as its project file states them
fn schematic() -> Built {
    Bench::schematic("ana-15_shunt_range")
        .current("/LOAD1", 1.0)
        .current("/LOAD2", 0.1)
        .current("/LOAD3", 1.0)
        .current("/LOAD4", 1.0)
        .current("/LOAD7", 0.1)
        .build()
}

#[test]
fn the_shunt_range_schematic() {
    let entries = schematic().run("shunt", &[]).entries;
    let output = |title| nominal(titled(&entries, title), "Output at the current");
    // The current, the shunt and the gain of 100, 20 and 50
    close([output("R1 with U1")], [1.0 * 50e-3 * 100.0]);
    close([output("R2 with U2")], [0.1 * 10e-3 * 20.0]);
    close([output("R3 with U3")], [1.0 * 50e-3 * 50.0]);
    // One shunt with a gain of 20 and of 200
    close([output("R4 with U4")], [1.0 * 10e-3 * 20.0]);
    close([output("R4 with U5")], [1.0 * 10e-3 * 200.0]);
    let clips = titled(&entries, "R1 with U1");
    assert!(has_note(clips, "the reading stops at"), "{:?}", clips.notes);
    let unstated = figure(titled(&entries, "R6 with U6"), "Current");
    assert!(reason(&unstated.value).contains("/LOAD6"));
}
