//! Op-amp stages (RPT-10)

use erc_calc::test_support::{Bench, Built, Pin, close, figure, numbers, reason};
use erc_calc::{Cell, Entry, Item, Value};
use std::f64::consts::TAU;

/// An op-amp between +5V and GND, by its + input, − input and output
fn op_amp(bench: Bench, name: &str, [plus, minus, out]: [&str; 3]) -> Bench {
    let pins = [
        Pin::input("3", "+", plus),
        Pin::input("4", "-", minus),
        Pin::output("1", "~", out),
        Pin::power("5", "V+", "+5V"),
        Pin::power("2", "V-", "GND"),
    ];
    let bench = bench.part(name, "Amplifier_Operational:TLV9001", "BENCH-OPA", &pins);
    bench.field(name, "MPN", "BENCH-OPA")
}

fn exact(bench: Bench, name: &str, value: &str, nets: [&str; 2]) -> Bench {
    let bench = bench.resistor(name, value, nets);
    bench.field(name, "Tolerance", "0%")
}

fn exact_capacitor(bench: Bench, name: &str, value: &str, nets: [&str; 2]) -> Bench {
    let bench = bench.capacitor(name, value, nets);
    bench.field(name, "Tolerance", "0%")
}

/// A load, so that the output goes somewhere
fn load(bench: Bench, name: &str, net: &str) -> Bench {
    bench.part(name, "Test:MCU", "MCU", &[Pin::input("1", "PA0", net)])
}

/// Gain 10 with exact resistors: Rf 90 kΩ, Rg 10 kΩ
fn non_inverting() -> Bench {
    let bench = op_amp(Bench::new(), "U1", ["/IN", "/FB", "/OUT"]);
    let bench = exact(bench, "R1", "90k", ["/OUT", "/FB"]);
    exact(bench, "R2", "10k", ["/FB", "GND"])
}

/// Gain −10: Rin 10 kΩ, Rf 100 kΩ, + at the ground
fn inverting() -> Bench {
    let bench = op_amp(Bench::new(), "U1", ["GND", "/SUM", "/OUT"]);
    let bench = exact(bench, "R1", "10k", ["/IN", "/SUM"]);
    exact(bench, "R2", "100k", ["/SUM", "/OUT"])
}

/// The output comes within 20 mV and 50 mV of the supplies, the inputs within 0 V and 1 V
fn with_data(bench: Bench) -> Built {
    with_footroom(bench, "0.0")
}

/// The same, with the inputs no closer to the ground than `volts`
fn with_footroom(bench: Bench, volts: &str) -> Built {
    let data = r#"
[docs]
TEST = "Made up for this test"

[[part]]
name = "BENCH-OPA"
match = ["BENCH-OPA"]

[part.figures]
in_footroom = { max = FOOTROOM, doc = "TEST p. 1" }
in_headroom = { max = 1.0, doc = "TEST p. 1" }
out_footroom = { typ = 0.005, max = 0.02, doc = "TEST p. 1" }
out_headroom = { max = 0.05, doc = "TEST p. 1" }

[[part.pin]]
names = ["+", "-"]
leakage = 1e-9
doc = "TEST p. 1"
"#;
    let data = data.replace("FOOTROOM", volts);
    bench.part_file("bench.toml", &data).build()
}

fn found(entry: &Entry, name: &str) -> [f64; 3] {
    numbers(&figure(entry, name).value)
}

fn word(entry: &Entry, name: &str) -> String {
    match &figure(entry, name).value {
        Value::Text { text } => text.clone(),
        other => panic!("{name} is {other:?}"),
    }
}

/// No entry, and a note about `label` with `why`
fn is_none(bench: &Built, label: &str, why: &str) {
    let answer = bench.run("opamp", &[]);
    assert!(answer.entries.is_empty(), "{:#?}", answer.entries);
    let has = |note: &String| note.contains(label) && note.contains(why);
    assert!(answer.notes.iter().any(has), "{:?}", answer.notes);
}

/// The modes of a board's entries by their titles
fn modes(bench: &Built) -> Vec<(String, String)> {
    let entries = bench.run("opamp", &[]).entries;
    let modes = entries.iter().map(|e| (e.title.clone(), word(e, "Mode")));
    let mut modes: Vec<(String, String)> = modes.collect();
    modes.sort();
    modes
}

#[test]
fn an_empty_board_has_no_entries_and_says_why() {
    let answer = Bench::new().build().run("opamp", &[]);
    assert!(answer.entries.is_empty());
    assert!(!answer.notes.is_empty());
}

#[test]
fn a_non_inverting_stage_by_hand() {
    let bench = op_amp(Bench::new(), "U1", ["/IN", "/FB", "/OUT"])
        .resistor("R1", "90k", ["/OUT", "/FB"])
        .field("R1", "Tolerance", "1%")
        .resistor("R2", "10k", ["/FB", "GND"])
        .field("R2", "Tolerance", "1%")
        .build();
    let entry = bench.entry("opamp", &[("offset", "0.001"), ("gbw", "1000000")]);
    assert_eq!(entry.title, "U1, /OUT");
    assert_eq!(word(&entry, "Mode"), "non-inverting amplifier");
    // 1 + Rf / Rg with 89.1 kΩ over 10.1 kΩ, and 90.9 kΩ over 9.9 kΩ
    let (low, high) = (1.0 + 89.1 / 10.1, 1.0 + 90.9 / 9.9);
    close(found(&entry, "Gain"), [low, 10.0, high]);
    close(found(&entry, "Noise gain"), [low, 10.0, high]);
    // 1 mV × the noise gain, and 1 MHz over it
    close(
        found(&entry, "Output offset"),
        [low * 1e-3, 10e-3, high * 1e-3],
    );
    close(found(&entry, "Bandwidth"), [1e6 / high, 1e5, 1e6 / low]);
    let cx = bench.circuit();
    for part in ["U1", "R1", "R2"] {
        let part = Item::Part(cx.find_part(part).unwrap());
        assert!(entry.subjects.contains(&part));
    }
    for net in ["/IN", "/FB", "/OUT", "GND"] {
        let net = Item::Net(cx.find_net(net).unwrap());
        assert!(entry.subjects.contains(&net), "{net:?}");
    }
}

#[test]
fn what_no_source_states_is_unknown_with_the_reason() {
    let entry = non_inverting().build().entry("opamp", &[]);
    for (name, part) in [
        ("Output offset", "`offset`"),
        ("Bandwidth", "`gbw`"),
        ("Shift by input current", "U1.3"),
        ("Highest output", "`out_headroom` of U1"),
        ("Rail-to-rail input", "`in_footroom` of U1"),
        ("Highest input", "U1"),
    ] {
        let why = reason(&figure(&entry, name).value);
        assert!(why.contains(part), "{name}: {why}");
    }
    assert!(entry.curves.is_empty(), "{:?}", entry.curves);
}

#[test]
fn a_resistor_without_a_value_leaves_the_gain_unknown() {
    let bench = op_amp(Bench::new(), "U1", ["/IN", "/FB", "/OUT"])
        .resistor("R1", "R", ["/OUT", "/FB"])
        .resistor("R2", "10k", ["/FB", "GND"]);
    let entry = bench.build().entry("opamp", &[]);
    assert!(reason(&figure(&entry, "Gain").value).contains("R1"));
    assert!(reason(&figure(&entry, "Bandwidth").value).contains("R1"));
}

#[test]
fn ranges_from_the_part_data() {
    let entry = with_data(non_inverting()).entry("opamp", &[]);
    close(found(&entry, "Lowest output"), [0.02; 3]);
    close(found(&entry, "Highest output"), [4.95; 3]);
    close(found(&entry, "Lowest voltage at the inputs"), [0.0; 3]);
    close(found(&entry, "Highest voltage at the inputs"), [4.0; 3]);
    assert_eq!(word(&entry, "Rail-to-rail output"), "yes");
    assert_eq!(word(&entry, "Rail-to-rail input"), "no");
    // The output ends first: 20 mV and 4.95 V over the gain of 10
    close(found(&entry, "Lowest input"), [0.002; 3]);
    close(found(&entry, "Highest input"), [0.495; 3]);
    // 1 nA through the 90 kΩ; the current of + flows from /IN, which has no resistance
    close(found(&entry, "Shift by input current"), [90e-6; 3]);
    let transfer = &entry.curves[0];
    assert_eq!(transfer.name, "Output over /IN");
}

#[test]
fn the_inputs_end_the_range_of_a_follower() {
    let bench = op_amp(Bench::new(), "U1", ["/IN", "/OUT", "/OUT"]);
    let entry = with_data(load(bench, "U2", "/OUT")).entry("opamp", &[]);
    assert_eq!(word(&entry, "Mode"), "follower");
    close(found(&entry, "Gain"), [1.0; 3]);
    // The output would go to 4.95 V, the inputs only to 4 V
    close(found(&entry, "Highest input"), [4.0; 3]);
}

#[test]
fn an_inverting_stage_by_hand() {
    let bias = [("bias", "0.000001")];
    let entry = inverting().build().entry("opamp", &bias);
    assert_eq!(word(&entry, "Mode"), "inverting amplifier");
    close(found(&entry, "Gain"), [-10.0; 3]);
    close(found(&entry, "Noise gain"), [11.0; 3]);
    // 1 µA × 100 kΩ
    close(found(&entry, "Shift by input current"), [0.1; 3]);
}

#[test]
fn an_inverting_stage_on_one_supply_has_no_room_for_positive_inputs() {
    let entry = with_data(inverting()).entry("opamp", &[]);
    // −4.95 V / 10 and −20 mV / 10
    close(found(&entry, "Lowest input"), [-0.495; 3]);
    close(found(&entry, "Highest input"), [-0.002; 3]);
}

#[test]
fn an_input_pin_held_outside_its_range_leaves_no_input() {
    // + is at the ground, 1 V below where the inputs start to work, and /IN does not move it
    let entry = with_footroom(inverting(), "1.0").entry("opamp", &[]);
    for name in ["Lowest input", "Highest input"] {
        assert!(reason(&figure(&entry, name).value).contains("No input works"));
    }
    let has = |note: &String| note.contains("No input works");
    assert!(entry.notes.iter().any(has), "{:?}", entry.notes);
}

#[test]
fn a_summing_stage_has_a_gain_for_each_input() {
    let bench = exact(inverting(), "R3", "50k", ["/IN2", "/SUM"]).build();
    let entry = bench.entry("opamp", &[]);
    assert_eq!(word(&entry, "Mode"), "summing amplifier");
    close(found(&entry, "Gain from /IN"), [-10.0; 3]);
    close(found(&entry, "Gain from /IN2"), [-2.0; 3]);
    // 1 + 100 kΩ over 10 kΩ and 50 kΩ in parallel
    close(found(&entry, "Noise gain"), [13.0; 3]);
}

#[test]
fn a_difference_amplifier_by_hand() {
    let bench = op_amp(Bench::new(), "U1", ["/P", "/N", "/OUT"]);
    let bench = exact(bench, "R1", "10k", ["/IN-", "/N"]);
    let bench = exact(bench, "R2", "100k", ["/N", "/OUT"]);
    let bench = exact(bench, "R3", "10k", ["/IN+", "/P"]);
    let bench = exact(bench, "R4", "90k", ["/P", "GND"]);
    let entry = bench.build().entry("opamp", &[]);
    assert_eq!(word(&entry, "Mode"), "difference amplifier");
    // 11 × 90 / 100 on the + side against −10: 90 kΩ is no match for 100 kΩ
    close(found(&entry, "Gain from /IN+"), [9.9; 3]);
    close(found(&entry, "Gain from /IN-"), [-10.0; 3]);
    let [low, both, high] = found(&entry, "Common-mode gain");
    assert!([low, both, high].iter().all(|g| (g + 0.1).abs() < 1e-9));
}

#[test]
fn a_reference_shifts_the_output() {
    // /MID is 2.5 V: gain 2 from there and −1 from /IN, whose source is a net without a voltage
    let bench = op_amp(Bench::new(), "U1", ["/MID", "/FB", "/OUT"]);
    let bench = exact(bench, "R1", "10k", ["+5V", "/MID"]);
    let bench = exact(bench, "R2", "10k", ["/MID", "GND"]);
    let bench = exact(bench, "R3", "10k", ["/IN", "/FB"]);
    let bench = exact(bench, "R4", "10k", ["/FB", "/OUT"]);
    let entry = with_data(bench).entry("opamp", &[]);
    assert_eq!(word(&entry, "Mode"), "inverting amplifier");
    close(found(&entry, "Gain"), [-1.0; 3]);
    // Out = 5 V − in: 4.95 V at 0.05 V, and 20 mV at 4.98 V
    close(found(&entry, "Lowest input"), [0.05; 3]);
    close(found(&entry, "Highest input"), [4.98; 3]);
    let sources = entry.table("Sources").unwrap();
    assert_eq!(sources.rows.len(), 3);
    // +5V counts by half, times the gain of 2
    assert!(has_source(&entry, "+", 1.0), "{:?}", sources.rows);
}

/// Whether the table of sources has a row for this input with this gain
fn has_source(entry: &Entry, input: &str, gain: f64) -> bool {
    let rows = &entry.table("Sources").unwrap().rows;
    let is_gain = |cell: &Cell| match cell {
        Cell::Value { value } => (numbers(value)[1] - gain).abs() < 1e-9,
        _ => false,
    };
    rows.iter()
        .any(|row| row[1] == Cell::text(input) && is_gain(&row[2]))
}

#[test]
fn a_capacitor_in_the_feedback_sets_the_upper_corner() {
    let bench = exact_capacitor(inverting(), "C1", "100p", ["/SUM", "/OUT"]);
    let entry = bench.build().entry("opamp", &[]);
    // 1 / (2π × 100 kΩ × 100 pF)
    close(found(&entry, "Upper corner"), [1.0 / (TAU * 1e-5); 3]);
    assert!(entry.figure("Lower corner").is_none());
    assert!(entry.figure("Largest gain").is_none());
    assert_eq!(entry.curves[0].name, "Gain over frequency");
}

/// A band-pass with multiple feedback: 1 kHz, Q 10
fn band_pass(tolerance: &str) -> Entry {
    let bench = op_amp(Bench::new(), "U1", ["GND", "/S", "/OUT"]);
    let bench = exact(bench, "R1", "159k", ["/IN", "/N"]);
    let bench = exact(bench, "R2", "800", ["/N", "GND"]);
    let bench = exact(bench, "R3", "318k", ["/S", "/OUT"]);
    let bench = bench
        .capacitor("C1", "10n", ["/N", "/OUT"])
        .field("C1", "Tolerance", tolerance)
        .capacitor("C2", "10n", ["/N", "/S"])
        .field("C2", "Tolerance", tolerance);
    bench.build().entry("opamp", &[])
}

#[test]
fn a_narrow_band_pass_has_both_corners() {
    let entry = band_pass("0%");
    // f0² = 1 / ((2πC)² R3 (R1 || R2)), the band is 1 / (πC R3) wide, and f1, f2 = √(f0² + B²/4) ∓ B/2
    let shunt = 159e3 * 800.0 / 159.8e3;
    let square = 1.0 / ((TAU * 10e-9).powi(2) * 318e3 * shunt);
    let half = 1.0 / (TAU * 10e-9 * 318e3);
    let middle = (square + half * half).sqrt();
    close(found(&entry, "Lower corner"), [middle - half; 3]);
    close(found(&entry, "Upper corner"), [middle + half; 3]);
    // R3 / (R1 (1 + C1 / C2))
    close(found(&entry, "Largest gain"), [1.0; 3]);
}

#[test]
fn the_largest_gain_is_that_of_the_moved_peak() {
    // R3 / (R1 (1 + C ratio)) with the capacitors 5 % apart from their values in opposite ways
    let (low, high) = (2.0 / (1.0 + 1.05 / 0.95), 2.0 / (1.0 + 0.95 / 1.05));
    close(found(&band_pass("5%"), "Largest gain"), [low, 1.0, high]);
}

#[test]
fn a_pin_that_only_reads_the_input_filter_does_not_drive_it() {
    let filtered = || {
        let bench = op_amp(Bench::new(), "U1", ["/F", "/OUT", "/OUT"]);
        let bench = load(bench, "U2", "/OUT");
        let bench = exact(bench, "R1", "10k", ["/IN", "/F"]);
        exact_capacitor(bench, "C1", "10n", ["/F", "GND"])
    };
    let comparator = [
        Pin::input("1", "+", "/REF"),
        Pin::power("2", "V-", "GND"),
        Pin::input("3", "-", "/F"),
        Pin::output("4", "~", "/TRIP"),
        Pin::power("5", "V+", "+5V"),
    ];
    let compared = filtered().part("U3", "Comparator:LMV331", "LMV331", &comparator);
    for bench in [filtered(), compared, load(filtered(), "U3", "/F")] {
        let entry = bench.build().entry("opamp", &[]);
        // 1 / (2π × 10 kΩ × 10 nF)
        close(found(&entry, "Upper corner"), [1.0 / (TAU * 1e-4); 3]);
        assert!(has_source(&entry, "+", 1.0));
    }
}

#[test]
fn an_input_through_a_capacitor_has_no_gain_at_0_hz() {
    // A follower with /MIC through 1 µF on a divider of 2.5 V with 100 kΩ
    let bench = op_amp(Bench::new(), "U1", ["/AC", "/OUT", "/OUT"]);
    let bench = load(bench, "U2", "/OUT");
    let bench = exact_capacitor(bench, "C1", "1u", ["/MIC", "/AC"]);
    let bench = exact(bench, "R1", "200k", ["/AC", "+5V"]);
    let bench = exact(bench, "R2", "200k", ["/AC", "GND"]);
    let entry = bench.build().entry("opamp", &[]);
    close(found(&entry, "Gain"), [0.0; 3]);
    close(found(&entry, "Output voltage"), [2.5; 3]);
    let [low, corner, high] = found(&entry, "Lower corner");
    // 1 / (2π × 100 kΩ × 1 µF); the gain nears its largest value without reaching it, so not to the last digit
    for found in [low, corner, high] {
        assert!((found * TAU * 0.1 - 1.0).abs() < 1e-3, "{found}");
    }
    let has = |note: &String| note.contains("/MIC comes through a capacitor");
    assert!(entry.notes.iter().any(has), "{:?}", entry.notes);
}

#[test]
fn an_input_without_a_path_for_a_direct_current_is_unknown() {
    let bench = op_amp(Bench::new(), "U1", ["/AC", "/OUT", "/OUT"]);
    let bench = load(bench, "U2", "/OUT").capacitor("C1", "1u", ["/MIC", "/AC"]);
    let entry = bench.build().entry("opamp", &[]);
    assert!(reason(&figure(&entry, "Gain").value).contains("no path for a direct current"));
}

#[test]
fn an_integrator_has_a_unity_gain_frequency() {
    let bench = op_amp(Bench::new(), "U1", ["GND", "/SUM", "/OUT"]);
    let bench = exact(bench, "R1", "10k", ["/IN", "/SUM"]);
    let bench = exact_capacitor(bench, "C1", "10n", ["/SUM", "/OUT"]);
    let entry = bench.build().entry("opamp", &[]);
    assert_eq!(word(&entry, "Mode"), "integrator");
    assert!(reason(&figure(&entry, "Gain").value).contains("no resistor"));
    // 1 / (2π × 10 kΩ × 10 nF)
    close(
        found(&entry, "Unity-gain frequency"),
        [1.0 / (TAU * 1e-4); 3],
    );
}

#[test]
fn a_photodiode_drives_a_transimpedance_amplifier() {
    let bench = op_amp(Bench::new(), "U1", ["GND", "/SUM", "/OUT"]);
    let diode = [
        Pin::passive("1", "K", "/SUM"),
        Pin::passive("2", "A", "GND"),
    ];
    let bench = bench.part("D1", "Device:D_Photo", "BPW34", &diode);
    let bench = exact(bench, "R1", "1M", ["/SUM", "/OUT"]).build();
    let entry = bench.entry("opamp", &[("offset", "0.001")]);
    let diode = bench.circuit().find_part("D1").unwrap();
    assert!(entry.subjects.contains(&Item::Part(diode)));
    assert_eq!(word(&entry, "Mode"), "transimpedance amplifier");
    // Into the inverting input 1 µA makes −1 V
    close(found(&entry, "Gain"), [-1e6; 3]);
    close(found(&entry, "Noise gain"), [1.0; 3]);
    close(found(&entry, "Output offset"), [1e-3; 3]);
    close(found(&entry, "Output voltage"), [0.0; 3]);
}

#[test]
fn the_source_capacitance_sets_the_bandwidth_of_a_transimpedance_amplifier() {
    let bench = op_amp(Bench::new(), "U1", ["GND", "/SUM", "/OUT"]);
    let diode = [
        Pin::passive("1", "K", "/SUM"),
        Pin::passive("2", "A", "GND"),
    ];
    let bench = bench.part("D1", "Device:D_Photo", "BPW34", &diode);
    let bench = exact(bench, "R1", "1M", ["/SUM", "/OUT"]).build();
    let gbw = ("gbw", "1000000");
    let entry = bench.entry("opamp", &[gbw]);
    let why = reason(&figure(&entry, "Bandwidth").value).to_owned();
    assert!(why.contains("`capacitance`"), "{why}");
    assert!(entry.curves.iter().all(|c| c.name != "Gain over frequency"));

    let entry = bench.entry("opamp", &[gbw, ("capacitance", "72p")]);
    // Z = -R / (1 + (jf / GBW)(1 + j2πf R C)) = -R / (1 - y + jf / GBW) with y = f² 2πRC / GBW.
    // |Z|² = R² / 2 at 1 = y² - 2y + f² / GBW², next to its peak it is the level that counts
    let square = 1e6 / (TAU * 1e6 * 72e-12);
    let damping = square / 1e12;
    // The peak is at y = 1 - d / 2 with |1 / Z|² = d - d² / 4, and 3 dB lower that is twice as large
    let half = damping / 2.0;
    let y = 1.0 - half + (damping - half * half).sqrt();
    close(found(&entry, "Bandwidth"), [(y * square).sqrt(); 3]);
}

#[test]
fn a_clamp_on_the_inverting_input_of_a_follower_drives_nothing() {
    let bench = op_amp(Bench::new(), "U1", ["/IN", "/FB", "/OUT"]);
    let bench = exact(load(bench, "U2", "/OUT"), "R1", "10k", ["/FB", "/OUT"]);
    let clamp = [Pin::passive("1", "K", "+5V"), Pin::passive("2", "A", "/FB")];
    let bench = bench.part("D1", "Device:D_Schottky", "BAT54", &clamp);
    let entry = bench.build().entry("opamp", &[]);
    assert_eq!(word(&entry, "Mode"), "follower");
    close(found(&entry, "Gain"), [1.0; 3]);
    let has = |note: &String| note.contains("clamp D1");
    assert!(entry.notes.iter().any(has), "{:?}", entry.notes);
}

#[test]
fn two_stages_in_a_row_are_two_entries() {
    let bench = op_amp(non_inverting(), "U2", ["GND", "/SUM2", "/OUT2"]);
    let bench = exact(bench, "R3", "10k", ["/OUT", "/SUM2"]);
    let bench = exact(bench, "R4", "20k", ["/SUM2", "/OUT2"]).build();
    let modes = modes(&bench);
    let modes: Vec<(&str, &str)> = modes.iter().map(|(t, m)| (&t[..], &m[..])).collect();
    assert_eq!(
        modes,
        [
            ("U1, /OUT", "non-inverting amplifier"),
            ("U2, /OUT2", "inverting amplifier"),
        ]
    );
    let entry = bench.entry("opamp", &[("part", "U2")]);
    close(found(&entry, "Gain"), [-2.0; 3]);
}

#[test]
fn an_op_amp_without_feedback_is_a_comparator() {
    let bench = op_amp(Bench::new(), "U1", ["/IN", "/REF", "/OUT"]);
    let bench = exact(bench, "R1", "10k", ["+5V", "/REF"]);
    let bench = exact(bench, "R2", "10k", ["/REF", "GND"]);
    is_none(&bench.build(), "U1", "comparator");
}

#[test]
fn positive_feedback_that_wins_is_no_amplifier() {
    // A relaxation oscillator: half of the output on +, the output over a capacitor on −
    let bench = op_amp(Bench::new(), "U1", ["/P", "/N", "/OUT"]);
    let bench = exact(bench, "R1", "10k", ["/OUT", "/N"]);
    let bench = exact(bench, "R2", "10k", ["/OUT", "/P"]);
    let bench = exact(bench, "R3", "10k", ["/P", "GND"]);
    let bench = exact_capacitor(bench, "C1", "10n", ["/N", "GND"]);
    is_none(&bench.build(), "U1", "positive feedback");
}

#[test]
fn a_loop_through_a_transistor_is_no_stage() {
    // A current sink: the transistor's source comes back to − through a resistor, with a capacitor across the loop
    let pins = [
        Pin::input("1", "G", "/GATE"),
        Pin::passive("2", "S", "/SENSE"),
        Pin::passive("3", "D", "/LOAD"),
    ];
    let bench = op_amp(Bench::new(), "U1", ["/IN", "/FB", "/GATE"]);
    let bench = bench.part("Q1", "Device:Q_NMOS_GSD", "2N7002", &pins);
    let bench = exact(bench, "R1", "1", ["/SENSE", "GND"]);
    let bench = exact(bench, "R2", "10k", ["/SENSE", "/FB"]);
    let bench = exact_capacitor(bench, "C1", "1n", ["/FB", "/GATE"]);
    is_none(&bench.build(), "U1", "Q1");
}

#[test]
fn a_parked_channel_is_no_stage() {
    let bench = op_amp(Bench::new(), "U1", ["GND", "/SPARE", "/SPARE"]);
    is_none(&bench.build(), "U1", "nothing on its output");
}

#[test]
fn gains_of_a_real_schematic() {
    let bench = Bench::schematic("ana-16_gain_resistor_range").build();
    for (part, gain) in [("U1", 11.0), ("U2", 11.0), ("U3", 11.0)] {
        let entry = bench.entry("opamp", &[("part", part)]);
        assert_eq!(word(&entry, "Mode"), "non-inverting amplifier", "{part}");
        close([found(&entry, "Gain")[1]], [gain]);
    }
    // The capacitor across 100 kΩ: 1 / (2π × 100 kΩ × 4.7 pF) is the pole, and the gain ends at 1
    let entry = bench.entry("opamp", &[("part", "U3")]);
    let corner = found(&entry, "Upper corner")[1];
    let pole = 1.0 / (TAU * 1e5 * 4.7e-12);
    assert!(corner > pole && corner < 1.02 * pole, "{corner}");
}

#[test]
fn a_real_schematic_with_loops_of_every_kind() {
    let bench = Bench::schematic("ana-10_opamp_feedback").build();
    let modes = modes(&bench);
    let modes: Vec<(&str, &str)> = modes.iter().map(|(t, m)| (&t[..], &m[..])).collect();
    // Both channels of U1 are comparators, and the loop of U4 runs through a transistor
    assert_eq!(
        modes,
        [
            ("U2, /OUT2", "inverting amplifier"),
            ("U3, /BUF", "follower"),
        ]
    );
}

#[test]
fn real_filters_and_a_load_behind_a_resistor() {
    let bench = Bench::schematic("pas-6_timing_capacitors").build();
    let mode = |part: &str| word(&bench.entry("opamp", &[("part", part)]), "Mode");
    // Two Sallen-Key filters. U9 takes its feedback behind 49.9 Ω, where a connector and a capacitor are its load.
    assert_eq!(mode("U7"), "follower");
    assert_eq!(mode("U8"), "follower");
    assert_eq!(mode("U9"), "follower");
    // Its feedback is a capacitor, and a resistor and a capacitor in series
    assert_eq!(mode("U10"), "integrator");
}
