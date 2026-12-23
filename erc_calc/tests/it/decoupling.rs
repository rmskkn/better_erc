//! Decoupling (RPT-1)

use erc_calc::test_support::{Bench, Pin, close, figure, numbers, reason};
use erc_calc::{Cell, Entry, Item};

const LEFT: &str = "Capacitance at the rail voltage";
const AT_MOST: &str = "At most at the rail voltage";

/// An IC with its supply on `rail` and its ground on `GND`
fn load(bench: Bench, rail: &str) -> Bench {
    let pins = [Pin::power("1", "VDD", rail), Pin::power("2", "GND", "GND")];
    bench.part("U1", "Test:MCU", "MCU", &pins)
}

/// 10 µF for 10 V and 100 nF for 50 V on 5 V, 10 % each
fn two_ceramics() -> Bench {
    let bench = Bench::new()
        .capacitor("C1", "10u", ["+5V", "GND"])
        .field("C1", "Voltage", "10V")
        .field("C1", "Dielectric", "X5R")
        .field("C1", "Tolerance", "10%")
        .capacitor("C2", "100n", ["+5V", "GND"])
        .field("C2", "Voltage", "50V")
        .field("C2", "Dielectric", "X7R")
        .field("C2", "Tolerance", "10%");
    load(bench, "+5V")
}

fn found(entry: &Entry, name: &str) -> [f64; 3] {
    numbers(&figure(entry, name).value)
}

/// Whether one of the notes has all of these words
fn says(notes: &[String], words: &[&str]) -> bool {
    notes.iter().any(|n| words.iter().all(|w| n.contains(w)))
}

fn titles(entries: &[Entry]) -> Vec<&str> {
    entries.iter().map(|e| e.title.as_str()).collect()
}

#[test]
fn an_empty_board_has_no_entries_and_says_why() {
    let answer = Bench::new().build().run("decoupling", &[]);
    assert!(answer.entries.is_empty());
    assert!(!answer.notes.is_empty());
}

#[test]
fn two_ceramics_by_hand() {
    let bench = two_ceramics().build();
    let entry = bench.entry("decoupling", &[]);
    assert_eq!(entry.title, "+5V");
    close(found(&entry, "Capacitance"), [9.09e-6, 10.1e-6, 11.11e-6]);
    // 50 % at the rated voltage: 5 V of 10 V takes 25 %, 5 V of 50 V takes 5 %. 7.5 µF + 95 nF, 10 % each way
    close(found(&entry, LEFT), [6.8355e-6, 7.595e-6, 8.3545e-6]);
    close(found(&entry, AT_MOST), [9.09e-6, 10.1e-6, 11.11e-6]);
    let share = found(&entry, "Share left")[1];
    close([share], [100.0 * 7.595 / 10.1]);
    close(found(&entry, "Rail voltage"), [5.0; 3]);
    assert!(says(&entry.notes, &["C1", "C2", "estimate"]));

    let inputs = &figure(&entry, LEFT).inputs;
    for name in ["+5V", "Loss at the rated voltage", "C1", "C1 rated voltage"] {
        assert!(inputs.iter().any(|i| i.name == name), "{name}: {inputs:?}");
    }
    let cx = bench.circuit();
    let subjects = [
        Item::Net(cx.find_net("+5V").unwrap()),
        Item::Part(cx.find_part("C1").unwrap()),
        Item::Part(cx.find_part("C2").unwrap()),
    ];
    assert_eq!(entry.subjects, subjects);
}

#[test]
fn a_given_loss_replaces_the_assumed_one() {
    let bench = two_ceramics().build();
    let entry = bench.entry("decoupling", &[("bias_loss", "80")]);
    // 5 V of 10 V takes 40 %, 5 V of 50 V takes 8 %
    close([found(&entry, LEFT)[1]], [6.092e-6]);
}

#[test]
fn a_bias_curve_goes_before_the_estimate() {
    let bench = two_ceramics().field("C1", "MPN", "BENCH-C").part_file(
        "bench.toml",
        r#"
[docs]
TEST = "Made up for this test"

[[part]]
name = "BENCH-C"
match = ["BENCH-C"]

[part.bias]
left = [[0, 1.0], [4, 0.8], [6, 0.4], [10, 0.2]]
doc = "TEST p. 2"
"#,
    );
    let entry = bench.build().entry("decoupling", &[]);
    // C1 keeps 0.6 between 4 V and 6 V, C2 0.95 by the estimate and all of it at most
    close([found(&entry, LEFT)[1]], [6.095e-6]);
    close([found(&entry, AT_MOST)[1]], [6.1e-6]);
    assert!(!says(&entry.notes, &["C1", "estimate"]));
    let curve = &entry.curves[0];
    close(curve.marks[0].at, [5.0, 6.095e-6]);
    close(curve.lines[1].points[0], [0.0, 10.1e-6]);
}

#[test]
fn the_order_code_that_keeps_the_least_counts() {
    let part = |name: &str, end: f64| {
        format!(
            "[[part]]\nname = \"{name}\"\nmatch = [\"{name}\"]\n\n[part.bias]\nleft = [[0, 1.0], [10, {end}]]\ndoc = \"TEST p. 2\"\n\n"
        )
    };
    let file = format!(
        "[docs]\nTEST = \"Made up for this test\"\n\n{}{}",
        part("BENCH-STRONG", 0.8),
        part("BENCH-WEAK", 0.4)
    );
    let run = |codes: [&str; 2]| {
        let bench = Bench::new()
            .capacitor("C1", "10u", ["+5V", "GND"])
            .field("C1", "MPN", codes[0])
            .field("C1", "MPN2", codes[1])
            .part_file("bench.toml", &file);
        bench.build().entry("decoupling", &[])
    };
    // At 5 V: half way from 1.0 to 0.4, and at most half way from 1.0 to 0.8
    let both = run(["BENCH-STRONG", "BENCH-WEAK"]);
    close([found(&both, LEFT)[1]], [7e-6]);
    close([found(&both, AT_MOST)[1]], [9e-6]);
    // One without a curve may keep all of it
    let one = run(["BENCH-WEAK", "BENCH-OTHER"]);
    close([found(&one, LEFT)[1]], [7e-6]);
    close([found(&one, AT_MOST)[1]], [10e-6]);
    assert!(says(&one.notes, &["C1", "BENCH-OTHER"]));
    assert!(!says(&one.notes, &["BENCH-WEAK"]));
}

#[test]
fn the_curves_of_the_built_in_parts_count() {
    let bench = Bench::schematic("rate-16_dc_bias").build();
    let answer = bench.run("decoupling", &[]);
    let of = |title: &str| {
        let entry = answer.entries.iter().find(|e| e.title == title);
        entry.unwrap_or_else(|| panic!("{title}: {:?}", titles(&answer.entries)))
    };
    // 0.48 at 10 V and 0.38 at 12.5 V make 0.4 at 12 V
    close([found(of("+12V_A"), LEFT)[1]], [4e-6]);
    close([found(of("+12V_B"), LEFT)[1]], [8e-6]);
    assert!(reason(&figure(of("+12V_C"), LEFT).value).contains("C4"));
    close([found(of("+12V_C"), AT_MOST)[1]], [10e-6]);
}

#[test]
fn a_ceramic_without_a_rated_voltage_is_unknown() {
    let bench = Bench::new()
        .capacitor("C1", "10u", ["+5V", "GND"])
        .capacitor("C2", "100n", ["+5V", "GND"]);
    let entry = bench.build().entry("decoupling", &[]);
    assert!(reason(&figure(&entry, LEFT).value).contains("C1"));
    assert!(reason(&figure(&entry, "Share left").value).contains("C1"));
    close([found(&entry, AT_MOST)[1]], [10.1e-6]);
    assert!(entry.curves.is_empty());
    // The small one counts in full, and the entry says so
    assert!(says(&entry.notes, &["C2", "rated voltage"]));
    let left = |row: usize| match &entry.table("Capacitors").unwrap().rows[row][5] {
        Cell::Value { value } => value.clone(),
        other => panic!("{other:?}"),
    };
    assert!(reason(&left(0)).contains("C1"));
    close([numbers(&left(1))[1]], [100e-9]);
}

#[test]
fn a_rail_without_a_voltage_is_unknown_only_where_it_counts() {
    let rail = |dielectric: &str| {
        let bench = Bench::new()
            .capacitor("C1", "10u", ["VDD", "GND"])
            .field("C1", "Voltage", "10V")
            .field("C1", "Dielectric", dielectric);
        load(bench, "VDD").build().entry("decoupling", &[])
    };
    assert!(reason(&figure(&rail("X7R"), LEFT).value).contains("VDD"));
    close([found(&rail("C0G"), LEFT)[1]], [10e-6]);
}

#[test]
fn an_electrolytic_keeps_its_value() {
    let pins = [Pin::passive("1", "+", "+5V"), Pin::passive("2", "-", "GND")];
    let bench = Bench::new().part("C1", "Device:C_Polarized", "100u", &pins);
    let entry = bench.build().entry("decoupling", &[]);
    close(found(&entry, LEFT), [80e-6, 100e-6, 120e-6]);
    assert!(entry.curves.is_empty());
    assert!(entry.notes.is_empty(), "{:?}", entry.notes);
}

#[test]
fn a_negative_rail_loses_as_much() {
    let bench = Bench::new()
        .capacitor("C1", "10u", ["/VNEG", "GND"])
        .field("C1", "Voltage", "10V")
        .volts("/VNEG", -5.0);
    let entry = bench.build().entry("decoupling", &[]);
    close([found(&entry, LEFT)[1]], [7.5e-6]);
}

#[test]
fn a_zero_ohm_link_makes_one_rail() {
    let bench = Bench::new()
        .capacitor("C1", "100n", ["+3V3", "GND"])
        .resistor("R1", "0R", ["+3V3", "/VDD_MCU"])
        .capacitor("C2", "220n", ["/VDD_MCU", "GND"]);
    let entry = load(bench, "/VDD_MCU").build().entry("decoupling", &[]);
    assert_eq!(entry.title, "+3V3");
    close([found(&entry, "Capacitance")[1]], [320e-9]);
    assert!(says(&entry.notes, &["/VDD_MCU", "R1"]));
}

#[test]
fn a_bead_parts_two_rails() {
    let bead = [
        Pin::passive("1", "~", "+3V3"),
        Pin::passive("2", "~", "+3V3A"),
    ];
    let bench = Bench::new()
        .capacitor("C1", "100n", ["+3V3", "GND"])
        .part("FB1", "Device:FerriteBead", "600R", &bead)
        .capacitor("C2", "220n", ["+3V3A", "GND"]);
    let entries = bench.build().run("decoupling", &[]).entries;
    assert_eq!(titles(&entries), ["+3V3", "+3V3A"]);
    close([found(&entries[0], "Capacitance")[1]], [100e-9]);
    close([found(&entries[1], "Capacitance")[1]], [220e-9]);
    assert!(says(&entries[0].notes, &["FB1", "+3V3A"]));
}

#[test]
fn an_open_solder_jumper_joins_nothing() {
    let pads = [
        Pin::passive("1", "A", "+3V3"),
        Pin::passive("2", "B", "+5V"),
    ];
    let bench = Bench::new()
        .capacitor("C1", "100n", ["+3V3", "GND"])
        .part(
            "JP1",
            "Jumper:SolderJumper_2_Open",
            "SolderJumper_2_Open",
            &pads,
        )
        .capacitor("C2", "220n", ["+5V", "GND"]);
    let entries = bench.build().run("decoupling", &[]).entries;
    assert_eq!(titles(&entries), ["+3V3", "+5V"]);
}

#[test]
fn capacitors_that_decouple_no_rail_give_no_entry() {
    // An RC filter on a signal, a capacitor between two rails, and an RC damping network across a rail
    let bench = Bench::new()
        .resistor("R1", "10k", ["+5V", "/ADC"])
        .capacitor("C1", "100n", ["/ADC", "GND"])
        .capacitor("C2", "100n", ["+5V", "+3V3"])
        .resistor("R2", "1R", ["+5V", "/DAMP"])
        .capacitor("C3", "10u", ["/DAMP", "GND"]);
    let answer = bench.build().run("decoupling", &[]);
    assert_eq!(titles(&answer.entries), [""; 0]);
    assert!(says(&answer.notes, &["no rail with a capacitor"]));
}

#[test]
fn a_capacitor_to_another_ground_does_not_count() {
    let bench = Bench::new()
        .capacitor("C1", "100n", ["+5V", "GND"])
        .capacitor("C2", "10n", ["+5V", "CHASSIS"])
        .capacitor("C3", "1n", ["+5V", "GND_ISO"]);
    let entry = load(bench, "+5V").build().entry("decoupling", &[]);
    close([found(&entry, "Capacitance")[1]], [100e-9]);
    assert!(says(&entry.notes, &["C2", "CHASSIS"]));
    assert!(says(&entry.notes, &["C3", "GND_ISO"]));
}

#[test]
fn a_rail_with_a_load_and_no_capacitor_is_named() {
    let answer = load(Bench::new(), "+3V3").build().run("decoupling", &[]);
    assert!(answer.entries.is_empty());
    assert!(says(&answer.notes, &["+3V3", "U1"]));
}
