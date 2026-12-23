//! Passive calculators (RPT-26)

use erc_calc::test_support::{Bench, Built, Pin, close, figure, numbers, reason};
use erc_calc::{Answer, Entry, Item, Unit, Value};

/// Made up: an electrolytic, a polymer capacitor, a resistor and a thermistor
const PARTS: &str = r#"
[docs]
TEST = "Made up for this test"

[[part]]
name = "BENCH-WET"
match = ["BENCH-WET"]

[part.passive]
technology = { is = "al_wet", doc = "TEST p. 1" }
lifetime = { is = 2000.0, doc = "TEST p. 1" }
temperature_max = { is = 105.0, doc = "TEST p. 1" }
ripple_current = { is = 1.0, doc = "TEST p. 1" }
leakage_cv = { is = 0.1, doc = "TEST p. 1" }
leakage_floor = { is = 3e-6, doc = "TEST p. 1" }
leakage_x85 = { is = 10.0, doc = "TEST p. 1" }

[[part]]
name = "BENCH-POLY"
match = ["BENCH-POLY"]

[part.passive]
technology = { is = "al_polymer", doc = "TEST p. 2" }
lifetime = { is = 1000.0, doc = "TEST p. 2" }
temperature_max = { is = 105.0, doc = "TEST p. 2" }

[[part]]
name = "BENCH-HYBRID"
match = ["BENCH-HYBRID"]

[part.passive]
technology = { is = "al_hybrid", doc = "TEST p. 5" }
lifetime = { is = 1000.0, doc = "TEST p. 5" }
temperature_max = { is = 105.0, doc = "TEST p. 5" }
ripple_current = { is = 1.0, doc = "TEST p. 5" }

[[part]]
name = "BENCH-RES"
match = ["BENCH-RES"]

[part.passive]
stability = { is = 0.5, doc = "TEST p. 3" }
pulse_10ms = { is = 1.5, doc = "TEST p. 3" }
pulse_100ms = { is = 0.5, doc = "TEST p. 3" }

[[part]]
name = "BENCH-NTC"
match = ["BENCH-NTC"]

[part.passive]
ntc_b = { is = 3435.0, doc = "TEST p. 4" }
dissipation_constant = { is = 1e-3, doc = "TEST p. 4" }
"#;

fn bench() -> Bench {
    Bench::new().part_file("bench.toml", PARTS)
}

/// 100 µF of a made-up electrolytic at 5 V, from -10 to 45 °C
fn electrolytic(mpn: &str) -> Bench {
    bench()
        .capacitor("C1", "100u", ["+5V", "GND"])
        .field("C1", "MPN", mpn)
        .ambient(-10.0, 45.0)
}

/// 10 kΩ from 3.3 V and a thermistor of 10 kΩ to ground, 1 % each
fn thermistor() -> Bench {
    bench()
        .resistor("R1", "10k", ["+3V3", "/TEMP"])
        .field("R1", "Tolerance", "1%")
        .part(
            "TH1",
            "Device:Thermistor_NTC",
            "10k",
            &[Pin::passive("1", "", "/TEMP"), Pin::passive("2", "", "GND")],
        )
        .field("TH1", "Tolerance", "1%")
        .field("TH1", "MPN", "BENCH-NTC")
}

/// 100 Ω from 12 V to a transistor that empties 1000 µF
fn discharge() -> Bench {
    bench()
        .resistor("R1", "100", ["+12V", "/DISCHARGE"])
        .field("R1", "Tolerance", "1%")
        .field("R1", "MPN", "BENCH-RES")
        .capacitor("C1", "1000u", ["+12V", "GND"])
        .field("C1", "Tolerance", "10%")
        .part(
            "Q1",
            "Device:Q_NMOS_GSD",
            "NMOS",
            &[
                Pin::input("1", "G", "/OFF"),
                Pin::passive("2", "S", "GND"),
                Pin::passive("3", "D", "/DISCHARGE"),
            ],
        )
}

fn found(entry: &Entry, name: &str) -> [f64; 3] {
    numbers(&figure(entry, name).value)
}

/// The nominal value of a figure is `want`, to 1 %
fn near(entry: &Entry, name: &str, want: f64) {
    let [_, nominal, _] = found(entry, name);
    assert!(
        (nominal / want - 1.0).abs() < 0.01,
        "{} of {}: {nominal} for {want}",
        name,
        entry.title
    );
}

fn titles(answer: &Answer) -> Vec<&str> {
    answer.entries.iter().map(|e| e.title.as_str()).collect()
}

/// The entry with this title among all of a board
fn titled(board: &Built, title: &str, inputs: &[(&str, &str)]) -> Entry {
    let answer = board.run("passive", inputs);
    let entry = answer.entries.iter().find(|e| e.title == title);
    let all = titles(&answer);
    entry
        .unwrap_or_else(|| panic!("no {title} in {all:?}"))
        .clone()
}

#[test]
fn an_empty_board_has_no_entries_and_says_why() {
    let answer = Bench::new().build().run("passive", &[]);
    assert!(answer.entries.is_empty());
    assert!(!answer.notes.is_empty());
}

#[test]
fn the_life_of_an_electrolytic() {
    let board = electrolytic("BENCH-WET").life_years(20.0).build();
    let entry = titled(&board, "C1 life", &[]);
    // 60 K below 105 °C: 2⁶ times 2000 h
    close(found(&entry, "Hours of operation"), [128e3; 3]);
    close(found(&entry, "Life"), [128e3 / 8766.0; 3]);
    close(found(&entry, "Core temperature"), [45.0; 3]);
    let notes = entry.notes.join(" ");
    assert!(notes.contains("wear out"), "{notes}");
    assert!(notes.contains("ripple"), "{notes}");
    let c1 = board.circuit().find_part("C1").unwrap();
    assert!(entry.subjects.contains(&Item::Part(c1)));
}

#[test]
fn ripple_and_hours_change_the_life() {
    let board = electrolytic("BENCH-WET").build();
    // Twice the rated ripple current: 4 times 5 K, so 65 °C and 2⁴ times 2000 h
    let hot = titled(&board, "C1 life", &[("ripple", "2")]);
    close(found(&hot, "Heat by ripple"), [20.0; 3]);
    close(found(&hot, "Hours of operation"), [32e3; 3]);
    close(found(&hot, "Life"), [32e3 / 8766.0; 3]);
    // On for 4000 h in a year: 8 years
    let inputs = [("ripple", "2"), ("hours", "4000")];
    close(found(&titled(&board, "C1 life", &inputs), "Life"), [8.0; 3]);
    // At 85 °C: 2² times 2000 h
    let hot = titled(&board, "C1 life", &[("ambient", "85")]);
    close(found(&hot, "Hours of operation"), [8e3; 3]);
}

#[test]
fn a_polymer_lasts_longer_up_to_the_limit() {
    let board = electrolytic("BENCH-POLY").build();
    let entry = titled(&board, "C1 life", &[("ripple", "2")]);
    // 60 K below 105 °C: 10³ times 1000 h, and no heat by ripple
    close(found(&entry, "Hours of operation"), [1e6; 3]);
    close(found(&entry, "Life"), [15.0; 3]);
}

#[test]
fn a_hybrid_wears_out_as_a_wet_one() {
    let board = electrolytic("BENCH-HYBRID").build();
    // Twice the rated ripple current makes 85 °C to 105 °C, the temperature of the rated 1000 h
    let hot = titled(&board, "C1 life", &[("ambient", "85"), ("ripple", "2")]);
    close(found(&hot, "Heat by ripple"), [20.0; 3]);
    close(found(&hot, "Hours of operation"), [1000.0; 3]);
    let calm = titled(&board, "C1 life", &[("ambient", "85")]);
    close(found(&calm, "Hours of operation"), [4000.0; 3]);
    let notes = calm.notes.join(" ");
    assert!(
        notes.contains("1.7") && notes.contains("`ripple`"),
        "{notes}"
    );
}

#[test]
fn an_electrolytic_without_data_says_what_is_missing() {
    let board = Bench::schematic("rate-26_electrolytic_life")
        .ambient(-10.0, 45.0)
        .build();
    // 1000 h and 2000 h at 105 °C
    near(&titled(&board, "C1 life", &[]), "Life", 7.3);
    near(&titled(&board, "C3 life", &[]), "Life", 14.6);
    // A ceramic does not wear out
    let answer = board.run("passive", &[]);
    assert!(!titles(&answer).contains(&"C5 life"), "{answer:#?}");

    let file = PARTS.replace("lifetime = { is = 2000.0, doc = \"TEST p. 1\" }", "");
    let board = Bench::new()
        .capacitor("C1", "100u", ["+5V", "GND"])
        .field("C1", "MPN", "BENCH-WET")
        .part_file("bench.toml", &file)
        .build();
    let entry = titled(&board, "C1 life", &[]);
    let why = reason(&figure(&entry, "Life").value);
    assert!(why.contains("rated life of C1"), "{why}");
}

#[test]
fn the_leakage_of_an_electrolytic() {
    let board = electrolytic("BENCH-WET").build();
    // 0.1·100 µF·5 V are 50 µA, ten times that at 85 °C: 10 kΩ
    let hot = titled(&board, "C1 leakage", &[("ambient", "85")]);
    close(found(&hot, "Leakage current"), [500e-6; 3]);
    close(found(&hot, "Resistance"), [10e3; 3]);
    let cold = titled(&board, "C1 leakage", &[("ambient", "25")]);
    close(found(&cold, "Leakage current"), [50e-6; 3]);
    // 0.1·100 µF·0.1 V are 1 µA, below the maker's lowest limit
    let inputs = [("ambient", "25"), ("volts", "0.1")];
    let low = titled(&board, "C1 leakage", &inputs);
    close(found(&low, "Leakage current"), [3e-6; 3]);
    assert_eq!(hot.curves.len(), 1);
    // The maker states no more than 85 °C
    let is_beyond = |entry: &Entry| entry.notes.iter().any(|n| n.contains("above 85 °C"));
    assert!(!is_beyond(&hot), "{:?}", hot.notes);
    let beyond = titled(&board, "C1 leakage", &[("ambient", "125")]);
    close(found(&beyond, "Leakage current"), [500e-6; 3]);
    assert!(is_beyond(&beyond), "{:?}", beyond.notes);
}

#[test]
fn a_decoupling_ceramic_only_when_asked_for() {
    let board = Bench::new().capacitor("C1", "100n", ["+5V", "GND"]).build();
    assert!(board.run("passive", &[]).entries.is_empty());
    let entry = board.entry("passive", &[("part", "C1")]);
    assert_eq!(entry.title, "C1 leakage");
    let why = reason(&figure(&entry, "Leakage current").value);
    assert!(why.contains("leakage current of C1"), "{why}");
}

#[test]
fn the_drift_of_a_resistor() {
    let board = bench()
        .resistor("R1", "10k", ["+3V3", "/SDA"])
        .field("R1", "MPN", "BENCH-RES")
        .field("R1", "Tolerance", "1%")
        .field("R1", "TCR", "25ppm/K")
        .part("U1", "Test:MCU", "MCU", &[Pin::io("1", "SDA", "/SDA")])
        .ambient(-20.0, 85.0)
        .build();
    // The value of a pull-up does not count
    assert!(board.run("passive", &[]).entries.is_empty());
    let entry = board.entry("passive", &[("part", "R1")]);
    // 60 K at 25 ppm/K are 0.15 %, and 0.5 % by age
    close(found(&entry, "Drift by temperature"), [0.15; 3]);
    close(found(&entry, "Drift"), [0.65; 3]);
    // A range without a nominal value: 9.9 kΩ less 0.65 % to 10.1 kΩ and 0.65 %
    let Value::Range { low, high, unit } = figure(&entry, "Resistance over life").value else {
        panic!("{entry:#?} has no range");
    };
    assert_eq!(unit, Unit::Ohm);
    close([low, low, high], [9835.65, 9835.65, 10165.65]);
}

#[test]
fn resistors_that_set_something_drift() {
    let board = Bench::schematic("pas-22_resistor_drift")
        .ambient(-20.0, 85.0)
        .build();
    let answer = board.run("passive", &[]);
    let titles = titles(&answer);
    // At a SET pin, on a feedback pin and in front of an ADC
    for title in ["R1 drift", "R3 drift", "R9 drift"] {
        assert!(titles.contains(&title), "no {title} in {titles:?}");
    }
}

#[test]
fn a_thermistor_warms_itself() {
    let board = thermistor().ambient(-40.0, 100.0).build();
    let entry = board.entry("passive", &[("part", "TH1")]);
    assert_eq!(entry.title, "TH1 self-heating");
    // Both are 10 kΩ at 25 °C, where the power V²·R/(R + r)² is highest. It is lowest with 9.9 kΩ under 10.1 kΩ and
    // highest with 9.9 kΩ under 9.9 kΩ.
    let kelvin = |ohms: f64, partner: f64| 3.3 * 3.3 * ohms / (ohms + partner).powi(2) / 1e-3;
    let ends = [
        kelvin(9900.0, 10100.0),
        kelvin(10e3, 10e3),
        kelvin(9900.0, 9900.0),
    ];
    close(found(&entry, "Self-heating at 25 °C"), ends);
    close(found(&entry, "Highest self-heating"), ends);
    let [_, celsius, _] = found(&entry, "Temperature of the highest self-heating");
    assert!((celsius - 25.0).abs() < 1e-6, "{celsius}");

    // Up to 15 °C the thermistor stays above 10 kΩ: the warm end is the worst
    let board = thermistor().ambient(-40.0, 15.0).build();
    let entry = board.entry("passive", &[("part", "TH1")]);
    let name = "Temperature of the highest self-heating";
    close(found(&entry, name), [15.0; 3]);
}

#[test]
fn thermistors_on_a_sheet() {
    let board = Bench::schematic("pas-28_ntc_self_heating").build();
    let at_room = "Self-heating at 25 °C";
    // 1 kΩ and 1 kΩ from 5 V: 6.25 mW at an assumed 1 mW/K
    let th1 = titled(&board, "TH1 self-heating", &[]);
    near(&th1, at_room, 6.25);
    let why = reason(&figure(&th1, "Highest self-heating").value);
    assert!(why.contains("ntc b of TH1"), "{why}");
    near(&titled(&board, "TH3 self-heating", &[]), at_room, 0.272);
    // With 1 kΩ across it: 2.5 V behind 500 Ω, 2.78 mW
    near(&titled(&board, "TH6 self-heating", &[]), at_room, 2.778);
    // A leaded part, of which no source states the constant
    let th4 = titled(&board, "TH4 self-heating", &[]);
    let why = reason(&figure(&th4, at_room).value);
    assert!(why.contains("dissipation constant of TH4"), "{why}");
}

#[test]
fn a_thermistor_in_a_supply_measures_nothing() {
    let pins = [
        Pin::passive("1", "", "+12V"),
        Pin::passive("2", "", "+12V_SW"),
    ];
    let board = Bench::new()
        .part("TH1", "Device:Thermistor_NTC", "10", &pins)
        .volts("+12V_SW", 12.0)
        .build();
    let answer = board.run("passive", &[("part", "TH1")]);
    assert!(answer.entries.is_empty(), "{answer:#?}");
    assert!(answer.notes[0].contains("TH1"), "{:?}", answer.notes);
}

#[test]
fn a_resistor_that_empties_a_rail() {
    let board = discharge().build();
    let entry = board.entry("passive", &[]);
    assert_eq!(entry.title, "R1 discharges +12V");
    // C·V²/2 of 900, 1000 and 1100 µF; V²/R of 101, 100 and 99 Ω; R·C/2
    close(found(&entry, "Pulse energy"), [64.8e-3, 72e-3, 79.2e-3]);
    close(
        found(&entry, "Peak power"),
        [144.0 / 101.0, 1.44, 144.0 / 99.0],
    );
    close(
        found(&entry, "Pulse length"),
        [99.0 * 450e-6, 50e-3, 101.0 * 550e-6],
    );
    // Between 1.5 W at 10 ms and 0.5 W at 100 ms: 1.5·3^-log10(5) = 0.696 W
    near(&entry, "Allowed power", 0.696);
    near(&entry, "Share of the allowed power", 206.9);
    assert_eq!(entry.curves.len(), 1);
    let cx = board.circuit();
    for part in ["R1", "C1", "Q1"] {
        let part = cx.find_part(part).unwrap();
        assert!(entry.subjects.contains(&Item::Part(part)));
    }

    // Two banks add up, and another voltage counts squared
    let board = discharge()
        .capacitor("C2", "1000u", ["+12V", "GND"])
        .field("C2", "Tolerance", "10%")
        .build();
    let entry = board.entry("passive", &[("volts", "24")]);
    close(found(&entry, "Pulse energy"), [0.5184, 0.576, 0.6336]);
}

#[test]
fn a_bleeder_and_a_pull_up_take_no_pulse() {
    // Always across the rail
    let bleeder = Bench::new()
        .resistor("R1", "10k", ["+12V", "GND"])
        .capacitor("C1", "1000u", ["+12V", "GND"])
        .build();
    let answer = bleeder.run("passive", &[]);
    assert!(titles(&answer).iter().all(|t| !t.starts_with("R1")));
    // The same as a discharge, with a pin that reads the node
    let pull_up = discharge()
        .part(
            "U1",
            "Test:MCU",
            "MCU",
            &[Pin::input("1", "PA0", "/DISCHARGE")],
        )
        .build();
    let answer = pull_up.run("passive", &[]);
    assert!(answer.entries.is_empty(), "{answer:#?}");
}

#[test]
fn pulses_on_a_sheet() {
    let board = Bench::schematic("rate-27_resistor_pulses").build();
    let r1 = titled(&board, "R1 charges +48V_AF", &[]);
    // 470 µF to 48 V through 100 Ω in an 0603
    near(&r1, "Pulse energy", 0.5414);
    near(&r1, "Peak power", 23.04);
    near(&r1, "Pulse length", 23.5e-3);
    // Between 0.9 W at 10 ms and 0.34 W at 100 ms
    near(&r1, "Allowed power", 0.627);
    let r3 = titled(&board, "R3 discharges +12V_C", &[]);
    near(&r3, "Allowed power", 0.696);
    // R1's circuit without an order code
    let answer = board.run("passive", &[("part", "R7")]);
    let r7 = answer.entries.iter().find(|e| e.title.contains("charges"));
    let r7 = r7.expect("R7 charges or empties capacitors");
    let why = reason(&figure(r7, "Allowed power").value);
    assert!(why.contains("single-pulse power of R7"), "{why}");
}

#[test]
fn the_heat_in_a_snubber() {
    let board = Bench::schematic("rate-27_resistor_pulses").build();
    // 86 mW in an 0603 for 100 mW
    let r5 = titled(&board, "R5 snubber", &[]);
    near(&r5, "Power", 86.4e-3);
    near(&r5, "Rated power", 0.1);
    // Twice the frequency, twice the heat
    let fast = titled(&board, "R5 snubber", &[("frequency", "300k")]);
    near(&fast, "Power", 172.8e-3);
}

#[test]
fn the_node_of_an_inverting_converter_swings_over_both_voltages() {
    let pins = [
        Pin::power("1", "VIN", "+12V"),
        Pin::output("2", "SW", "/SW"),
        Pin::power("3", "GND", "-12V"),
        Pin::input("4", "FB", "/FB"),
    ];
    let board = Bench::new()
        .part("U1", "Regulator_Switching:Buck", "BUCK", &pins)
        .resistor("R2", "110k", ["GND", "/FB"])
        .resistor("R3", "10k", ["/FB", "-12V"])
        .inductor("L1", "33u", ["/SW", "GND"])
        .capacitor("C1", "1n", ["/SW", "/SNUB"])
        .resistor("R1", "10", ["/SNUB", "-12V"])
        .volts("+12V", 12.0)
        .volts("-12V", -12.0)
        .build();
    let entry = titled(&board, "R1 snubber", &[("frequency", "150k")]);
    close(found(&entry, "Voltage"), [24.0; 3]);
    // 1 nF at 24 V and 150 kHz
    near(&entry, "Power", 86.4e-3);
}
