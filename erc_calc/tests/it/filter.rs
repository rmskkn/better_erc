//! Filters (RPT-9) and dividers with a capacitor (RPT-7)

use erc_calc::test_support::{Bench, Pin, close, figure, numbers, reason};
use erc_calc::{Answer, Entry, Item, Value};

/// `1 / (2π · 1 kΩ · 100 nF)`
const CORNER: f64 = 1591.549431;

/// A sensor's output through 1 kΩ, with 100 nF at the pin of a converter
fn low_pass() -> Bench {
    Bench::new()
        .part(
            "U1",
            "Test:SENSOR",
            "SENSOR",
            &[Pin::output("1", "OUT", "/SENSE")],
        )
        .resistor("R1", "1k", ["/SENSE", "/ADC"])
        .capacitor("C1", "100n", ["/ADC", "GND"])
        .part("U2", "Test:ADC", "ADC", &[Pin::input("1", "AIN0", "/ADC")])
}

fn found(entry: &Entry, name: &str) -> [f64; 3] {
    numbers(&figure(entry, name).value)
}

fn nominal(entry: &Entry, name: &str) -> f64 {
    found(entry, name)[1]
}

fn is_near(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-5, "{got} is not {want}");
}

fn titles(answer: &Answer) -> Vec<&str> {
    answer.entries.iter().map(|e| e.title.as_str()).collect()
}

fn titled<'a>(answer: &'a Answer, title: &str) -> &'a Entry {
    let entry = answer.entries.iter().find(|e| e.title == title);
    entry.unwrap_or_else(|| panic!("no `{title}` in {:?}", titles(answer)))
}

fn none(bench: Bench) {
    let answer = bench.build().run("filter", &[]);
    assert!(answer.entries.is_empty(), "{:?}", titles(&answer));
    assert!(!answer.notes.is_empty());
}

#[test]
fn an_empty_board_has_no_entries_and_says_why() {
    let answer = Bench::new().build().run("filter", &[]);
    assert!(answer.entries.is_empty());
    assert!(!answer.notes.is_empty());
}

#[test]
fn a_low_pass_by_hand() {
    let bench = low_pass()
        .field("R1", "Tolerance", "1%")
        .field("C1", "Tolerance", "10%")
        .build();
    let entry = bench.entry("filter", &[]);
    assert_eq!(entry.title, "/ADC from /SENSE");
    assert_eq!(figure(&entry, "Type").value, Value::text("low-pass"));
    // The ends of R C: 990 Ω · 90 nF is 0.891 of the nominal 100 µs, 1010 Ω · 110 nF is 1.111 of it
    close(
        found(&entry, "Corner"),
        [CORNER / 1.111, CORNER, CORNER / 0.891],
    );
    close(found(&entry, "Time constant"), [89.1e-6, 100e-6, 111.1e-6]);
    // ln 9 = 2.197224577
    close(
        found(&entry, "Rise time"),
        [195.7727098e-6, 219.7224577e-6, 244.1116505e-6],
    );
    is_near(nominal(&entry, "Pass-band gain"), 0.0);

    let cx = bench.circuit();
    for part in ["R1", "C1", "U2"] {
        let part = Item::Part(cx.find_part(part).unwrap());
        assert!(entry.subjects.contains(&part));
    }
    for net in ["/ADC", "/SENSE"] {
        let net = Item::Net(cx.find_net(net).unwrap());
        assert!(entry.subjects.contains(&net));
    }
    assert_eq!(entry.table("Parts").unwrap().rows.len(), 2);
}

#[test]
fn the_curves_meet_at_the_corner() {
    let entry = low_pass().build().entry("filter", &[]);
    let names: Vec<&str> = entry.curves.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Gain", "Phase"]);
    let gain = &entry.curves[0];
    assert_eq!(gain.lines.len(), 3);
    assert!((100..=200).contains(&gain.lines[0].points.len()));
    // 20 log10(1 / √2) = -3.0103 dB
    let [hertz, decibels] = gain.marks[0].at;
    assert!((hertz / CORNER - 1.0).abs() < 1e-6);
    is_near(decibels, -3.010299957);
    // From no lag to a quarter turn
    let phase = &entry.curves[1].lines[0].points;
    assert!(phase[0][1] > -1.0 && phase[phase.len() - 1][1] < -89.0);
}

#[test]
fn the_source_resistance_adds_to_the_resistor() {
    let entry = low_pass().build().entry("filter", &[("source", "1k")]);
    let corner = nominal(&entry, "Corner");
    assert!((corner / (CORNER / 2.0) - 1.0).abs() < 1e-6, "{corner}");
}

#[test]
fn the_load_makes_a_divider() {
    let entry = low_pass().build().entry("filter", &[("load", "1k")]);
    // 500 Ω at the capacitor, and half of the voltage: 20 log10(0.5) = -6.0206 dB
    let corner = nominal(&entry, "Corner");
    assert!((corner / (CORNER * 2.0) - 1.0).abs() < 1e-6, "{corner}");
    is_near(nominal(&entry, "Pass-band gain"), -6.020599913);
}

#[test]
fn the_gain_at_a_given_frequency() {
    let entry = low_pass().build().entry("filter", &[("at", "15915.49431")]);
    // A decade above the corner: -10 log10(1 + 100) = -20.0432 dB
    is_near(nominal(&entry, "Gain at the given frequency"), -20.04321374);
}

#[test]
fn a_divider_with_a_capacitor() {
    let bench = Bench::new()
        .resistor("R1", "30k", ["+12V", "/ADC"])
        .resistor("R2", "10k", ["/ADC", "GND"])
        .capacitor("C1", "10n", ["/ADC", "GND"])
        .part("U1", "Test:ADC", "ADC", &[Pin::input("1", "AIN0", "/ADC")]);
    let entry = bench.build().entry("filter", &[]);
    assert_eq!(entry.title, "/ADC from +12V");
    // 30 kΩ and 10 kΩ in parallel are 7.5 kΩ: 1 / (2π · 7.5 kΩ · 10 nF) = 2122.066 Hz, 20 log10(1 / 4) = -12.0412 dB
    let corner = nominal(&entry, "Corner");
    assert!((corner / 2122.065908 - 1.0).abs() < 1e-6, "{corner}");
    is_near(nominal(&entry, "Pass-band gain"), -12.04119983);
}

#[test]
fn two_stages_are_one_filter() {
    let bench = Bench::new()
        .part(
            "U1",
            "Test:SENSOR",
            "SENSOR",
            &[Pin::output("1", "OUT", "/SENSE")],
        )
        .resistor("R1", "1k", ["/SENSE", "/MID"])
        .capacitor("C1", "100n", ["/MID", "GND"])
        .resistor("R2", "1k", ["/MID", "/ADC"])
        // Two in parallel: 100 nF
        .capacitor("C2", "50n", ["/ADC", "GND"])
        .capacitor("C3", "50n", ["/ADC", "GND"])
        .part("U2", "Test:ADC", "ADC", &[Pin::input("1", "AIN0", "/ADC")]);
    let entry = bench.build().entry("filter", &[]);
    // H = 1 / (1 - x² + 3jx) with x = f / 1591.5 Hz. |H|² = 1/2 at x⁴ + 7x² - 1 = 0: x² = (√53 - 7) / 2
    let want = CORNER * ((53f64.sqrt() - 7.0) / 2.0).sqrt();
    let corner = nominal(&entry, "Corner");
    assert!((corner / want - 1.0).abs() < 1e-6, "{corner}");
    assert_eq!(entry.table("Parts").unwrap().rows.len(), 5);
}

#[test]
fn a_value_that_does_not_read_is_unknown_with_the_reason() {
    let bench = Bench::new()
        .part(
            "U1",
            "Test:SENSOR",
            "SENSOR",
            &[Pin::output("1", "OUT", "/SENSE")],
        )
        .resistor("R1", "TBD", ["/SENSE", "/ADC"])
        .capacitor("C1", "100n", ["/ADC", "GND"])
        .part("U2", "Test:ADC", "ADC", &[Pin::input("1", "AIN0", "/ADC")]);
    let entry = bench.build().entry("filter", &[]);
    assert_eq!(figure(&entry, "Type").value, Value::text("low-pass"));
    assert!(reason(&figure(&entry, "Corner").value).contains("R1"));
    assert!(entry.curves.is_empty());
}

/// 10 µH and 10 µF in front of an analog supply
fn supply_filter() -> Bench {
    Bench::new()
        .part(
            "U1",
            "Test:LDO",
            "LDO",
            &[Pin::power_out("1", "VOUT", "+5V")],
        )
        .inductor("L1", "10uH", ["+5V", "+5V_A"])
        .capacitor("C1", "10u", ["+5V_A", "GND"])
        .part("U2", "Test:ADC", "ADC", &[Pin::power("1", "VDD", "+5V_A")])
}

#[test]
fn an_lc_filter_without_a_known_resistance() {
    let entry = supply_filter().build().entry("filter", &[]);
    assert_eq!(entry.title, "+5V_A from +5V");
    // 1 / (2π √(10 µH · 10 µF)) = 15915.494 Hz, √(10 µH / 10 µF) = 1 Ω
    let f0 = 15915.49431;
    assert!((nominal(&entry, "Resonance") / f0 - 1.0).abs() < 1e-6);
    assert!((nominal(&entry, "Characteristic impedance") - 1.0).abs() < 1e-6);
    // |H| = 1 / |1 - y| with y = (f / f0)²: 1 / √2 at y = 1 + √2
    let want = f0 * (1.0 + 2f64.sqrt()).sqrt();
    assert!((nominal(&entry, "Corner") / want - 1.0).abs() < 1e-6);
    assert!(reason(&figure(&entry, "Peak").value).contains("L1"));
}

#[test]
fn the_dc_resistance_damps_an_lc_filter() {
    let data = r#"
[docs]
TEST = "Made up for this test"

[[part]]
name = "BENCH-L"
match = ["BENCH-L"]

[part.passive]
dcr = { is = 0.1, doc = "TEST p. 1" }
"#;
    let bench = supply_filter()
        .field("L1", "MPN", "BENCH-L")
        .part_file("bench.toml", data);
    let entry = bench.build().entry("filter", &[]);
    // Q = 1 Ω / 0.1 Ω = 10, the peak is Q / √(1 - 1 / 4Q²) = 10 / √0.9975
    let want = 20.0 * (10.0 / 0.9975f64.sqrt()).log10();
    is_near(nominal(&entry, "Peak"), want);
}

#[test]
fn a_pull_up_with_a_capacitor_is_no_filter() {
    none(
        Bench::new()
            .resistor("R1", "10k", ["+3V3", "/NRST"])
            .capacitor("C1", "100n", ["/NRST", "GND"])
            .part("U1", "Test:MCU", "MCU", &[Pin::input("1", "NRST", "/NRST")]),
    );
}

#[test]
fn the_capacitor_at_a_gate_is_no_filter() {
    none(
        Bench::new()
            .part(
                "U1",
                "Test:MCU",
                "MCU",
                &[Pin::output("1", "PA0", "/DRIVE")],
            )
            .resistor("R1", "100", ["/DRIVE", "/GATE"])
            .capacitor("C1", "1n", ["/GATE", "GND"])
            .part(
                "Q1",
                "Device:Q_NMOS_GSD",
                "NMOS",
                &[
                    Pin::input("1", "G", "/GATE"),
                    Pin::passive("2", "S", "GND"),
                    Pin::passive("3", "D", "/LOAD"),
                ],
            ),
    );
}

#[test]
fn the_feedback_of_an_amplifier_is_no_filter() {
    none(
        Bench::new()
            .part(
                "J1",
                "Connector:Conn_01x01",
                "IN",
                &[Pin::passive("1", "Pin_1", "/IN")],
            )
            .resistor("R1", "1k", ["/IN", "/INN"])
            .resistor("R2", "10k", ["/INN", "/OUT"])
            .capacitor("C1", "1n", ["/INN", "/OUT"])
            .part(
                "U1",
                "Amplifier_Operational:OPA340NA",
                "OPA340NA",
                &[
                    Pin::output("1", "~", "/OUT"),
                    Pin::power("2", "V-", "GND"),
                    Pin::input("3", "+", "GND"),
                    Pin::input("4", "-", "/INN"),
                    Pin::power("5", "V+", "+5V"),
                ],
            ),
    );
}

#[test]
fn a_net_with_two_drivers_is_no_filter() {
    none(low_pass().resistor("R2", "1k", ["/OTHER", "/ADC"]).part(
        "U3",
        "Test:SENSOR",
        "SENSOR",
        &[Pin::output("1", "OUT", "/OTHER")],
    ));
}

#[test]
fn resistors_and_links_without_a_reactive_part_are_no_filter() {
    none(
        Bench::new()
            .part(
                "U1",
                "Test:SENSOR",
                "SENSOR",
                &[Pin::output("1", "OUT", "/SENSE")],
            )
            .resistor("R1", "1k", ["/SENSE", "/ADC"])
            .part("U2", "Test:ADC", "ADC", &[Pin::input("1", "AIN0", "/ADC")]),
    );
    // The capacitor is right at the output: nothing is in series
    none(
        Bench::new()
            .part(
                "U1",
                "Test:SENSOR",
                "SENSOR",
                &[Pin::output("1", "OUT", "/SENSE")],
            )
            .resistor("R1", "0R", ["/SENSE", "/ADC"])
            .capacitor("C1", "100n", ["/ADC", "GND"])
            .part("U2", "Test:ADC", "ADC", &[Pin::input("1", "AIN0", "/ADC")]),
    );
}

#[test]
fn the_filters_behind_current_shunts() {
    let answer = Bench::schematic("ana-3_shunt_filters")
        .build()
        .run("filter", &[]);
    assert_eq!(answer.entries.len(), 2, "{:?}", titles(&answer));
    let single = titled(&answer, "/ADC3 from /ISENSE3");
    assert!((nominal(single, "Corner") / CORNER - 1.0).abs() < 1e-6);
    // 10 Ω in each line and 1 µF between them: 1 / (2π · 20 Ω · 1 µF) = 7957.747 Hz
    let pair = titled(&answer, "/S2P and /S2N from /SH2_P and /SH2_N");
    assert!((nominal(pair, "Corner") / 7957.747155 - 1.0).abs() < 1e-6);
    is_near(nominal(pair, "Pass-band gain"), 0.0);
}

#[test]
fn signals_coupled_into_a_bias_divider() {
    let answer = Bench::schematic("ana-22_bias_divider_caps")
        .build()
        .run("filter", &[]);
    // 1 µF into 100 kΩ and 100 kΩ in parallel: 1 / (2π · 50 kΩ · 1 µF) = 3.183 Hz
    let open = titled(&answer, "/BIAS from /IN1");
    assert_eq!(figure(open, "Type").value, Value::text("high-pass"));
    assert!((nominal(open, "Corner") / 3.183098862 - 1.0).abs() < 1e-6);
    // The 10 µF to ground leave 1 / 11 of the signal: -20.8279 dB from 1 / (2π · 50 kΩ · 11 µF) = 0.28937 Hz on
    let held = titled(&answer, "/BIAS2 from /IN2");
    assert!((nominal(held, "Corner") / 0.2893726238 - 1.0).abs() < 1e-6);
    is_near(nominal(held, "Pass-band gain"), -20.82785370);
}

#[test]
fn the_filters_of_analog_supplies() {
    let answer = Bench::schematic("rail-19_unfiltered_analog_supply")
        .build()
        .run("filter", &[]);
    // 1 / (2π · 33 Ω · 4.7 µF) = 1026.144 Hz
    let resistor = titled(&answer, "+3V3_AN from +3V3");
    let want = 1.0 / (std::f64::consts::TAU * 33.0 * 4.7e-6);
    assert!((nominal(resistor, "Corner") / want - 1.0).abs() < 1e-6);
    // 600 Ω at 100 MHz are 0.955 µH, with 1 µF: 1 / (2π √(L C))
    let bead = titled(&answer, "+3V3_A from +3V3");
    let want =
        1.0 / (std::f64::consts::TAU * (600.0 / (std::f64::consts::TAU * 1e8) * 1e-6).sqrt());
    assert!((nominal(bead, "Resonance") / want - 1.0).abs() < 1e-6);
    assert!(
        bead.notes
            .iter()
            .any(|n| n.contains("FB1") && n.contains("estimate"))
    );
    // A 0 Ω link is no filter
    assert!(!titles(&answer).iter().any(|t| t.starts_with("+3V3_VDDA")));
}

/// An output pin on `/SRC` and an input pin on `/ADC`
fn between() -> Bench {
    let source = [Pin::output("1", "OUT", "/SRC")];
    Bench::new()
        .part("U1", "Test:SENSOR", "SENSOR", &source)
        .part("U2", "Test:ADC", "ADC", &[Pin::input("1", "AIN0", "/ADC")])
}

fn is_about(got: f64, want: f64) {
    assert!((got / want - 1.0).abs() < 1e-3, "{got} is not {want}");
}

#[test]
fn a_narrow_band_pass() {
    let entry = between()
        .resistor("R1", "1k", ["/SRC", "/ADC"])
        .inductor("L1", "10uH", ["/ADC", "GND"])
        .capacitor("C1", "1.2n", ["/ADC", "GND"])
        .build()
        .entry("filter", &[]);
    assert_eq!(figure(&entry, "Type").value, Value::text("band-pass"));
    is_about(nominal(&entry, "Lower corner"), 1_388_080.0);
    is_about(nominal(&entry, "Upper corner"), 1_520_710.0);
    assert!(entry.figure("Peak").is_none());
}

#[test]
fn a_trap_is_a_band_stop() {
    let entry = between()
        .resistor("R1", "1k", ["/SRC", "/ADC"])
        .inductor("L1", "10uH", ["/ADC", "/T"])
        .capacitor("C1", "1n", ["/T", "GND"])
        .build()
        .entry("filter", &[]);
    assert_eq!(figure(&entry, "Type").value, Value::text("band-stop"));
    // 1 / (2π √(10 µH · 1 nF))
    is_about(nominal(&entry, "Notch"), 1_591_549.0);
    assert!(nominal(&entry, "Lower corner") < nominal(&entry, "Upper corner"));
}

#[test]
fn a_twin_t_is_a_band_stop() {
    let entry = between()
        .resistor("R1", "10k", ["/SRC", "/A"])
        .resistor("R2", "10k", ["/A", "/ADC"])
        .capacitor("C1", "20n", ["/A", "GND"])
        .capacitor("C2", "10n", ["/SRC", "/B"])
        .capacitor("C3", "10n", ["/B", "/ADC"])
        .resistor("R3", "5k", ["/B", "GND"])
        .build()
        .entry("filter", &[]);
    assert_eq!(figure(&entry, "Type").value, Value::text("band-stop"));
    // 1 / (2π · 10 kΩ · 10 nF), and the corners at f0 (√5 ∓ 2)
    is_about(nominal(&entry, "Notch"), CORNER);
    is_about(
        nominal(&entry, "Lower corner"),
        CORNER * (5f64.sqrt() - 2.0),
    );
    is_about(
        nominal(&entry, "Upper corner"),
        CORNER * (5f64.sqrt() + 2.0),
    );
}

#[test]
fn the_gain_at_a_frequency_near_a_resonance() {
    let entry = supply_filter()
        .field("L1", "Tolerance", "0%")
        .field("C1", "Tolerance", "20%")
        .build()
        .entry("filter", &[("at", "17000"), ("load", "10")]);
    let [_, _, high] = numbers(&figure(&entry, "Gain at the given frequency").value);
    // At 17 kHz L1 resonates with 8.765 µF, inside the tolerance: there the gain is R / (ω L) = 10 / 1.0681
    let want = 20.0 * (10.0 / (std::f64::consts::TAU * 17e3 * 10e-6)).log10();
    assert!((high - want).abs() < 1e-3, "{high} is not {want}");
}

#[test]
fn unread_capacitors_beside_equal_resistors_stay_a_filter() {
    let entry = between()
        .resistor("R1", "10k", ["/SRC", "/ADC"])
        .capacitor("C1", "TBD", ["/SRC", "/ADC"])
        .resistor("R2", "10k", ["/ADC", "GND"])
        .capacitor("C2", "TBD", ["/ADC", "GND"])
        .build()
        .entry("filter", &[]);
    for name in ["Type", "Pass-band gain"] {
        let why = reason(&figure(&entry, name).value);
        assert!(why.contains("C1") || why.contains("C2"), "{name}: {why}");
    }
}

#[test]
fn a_balanced_divider_is_no_filter_and_a_note_says_so() {
    let answer = between()
        .resistor("R1", "10k", ["/SRC", "/ADC"])
        .capacitor("C1", "1n", ["/SRC", "/ADC"])
        .resistor("R2", "10k", ["/ADC", "GND"])
        .capacitor("C2", "1n", ["/ADC", "GND"])
        .build()
        .run("filter", &[]);
    assert!(answer.entries.is_empty(), "{:?}", titles(&answer));
    let has = |note: &String| note.contains("/ADC") && note.contains("change nothing");
    assert!(answer.notes.iter().any(has), "{:?}", answer.notes);
}

#[test]
fn a_filter_between_two_pins_that_may_drive_has_no_direction() {
    let answer = Bench::new()
        .part("U1", "Test:MCU", "MCU", &[Pin::io("1", "PA0", "/SRC")])
        .part("U2", "Test:MCU", "MCU", &[Pin::io("1", "PA1", "/ADC")])
        .capacitor("C1", "1n", ["/SRC", "GND"])
        .resistor("R1", "1k", ["/SRC", "/ADC"])
        .capacitor("C2", "100n", ["/ADC", "GND"])
        .build()
        .run("filter", &[]);
    assert!(answer.entries.is_empty(), "{:?}", titles(&answer));
    let has = |note: &String| note.contains("which way");
    assert!(answer.notes.iter().any(has), "{:?}", answer.notes);
}
