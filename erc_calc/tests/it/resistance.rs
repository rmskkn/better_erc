//! Resistance between nets (RPT-12)

use erc_calc::test_support::{Bench, Built, Pin, close, figure, numbers, reason};
use erc_calc::{Cell, Entry, Item, Value};

/// A MOSFET with 50 mΩ at most, made up
const FET: &str = r#"
[docs]
TEST = "Made up for this test"

[[part]]
name = "BENCH-FET"
match = ["BENCH-FET"]

[part.figures]
rds_on = { max = 0.05, doc = "TEST p. 1" }
rds_on_vgs = { min = 4.5, doc = "TEST p. 1" }
"#;

/// An inductor with a winding of 200 mΩ, made up
const COIL: &str = r#"
[docs]
TEST = "Made up for this test"

[[part]]
name = "BENCH-COIL"
match = ["BENCH-COIL"]

[part.passive]
dcr = { is = 0.2, doc = "TEST p. 1" }
"#;

/// Adds an exact resistor
fn exact(bench: Bench, name: &str, value: &str, nets: [&str; 2]) -> Bench {
    bench
        .resistor(name, value, nets)
        .field(name, "Tolerance", "0%")
}

/// Adds a MOSFET with the nets of its gate, source and drain; the part file gives its on-resistance
fn fet(bench: Bench, name: &str, symbol: &str, [gate, source, drain]: [&str; 3]) -> Bench {
    let pins = [
        Pin::input("1", "G", gate),
        Pin::passive("2", "S", source),
        Pin::passive("3", "D", drain),
    ];
    bench
        .part(name, symbol, "FET", &pins)
        .field(name, "MPN", "BENCH-FET")
}

const NMOS: &str = "Device:Q_NMOS_GSD";
const PMOS: &str = "Device:Q_PMOS_GSD";

fn between(bench: &Built, from: &str, to: &str) -> Entry {
    bench.entry("resistance", &[("from", from), ("to", to)])
}

/// The notes of an answer without an entry
fn none_between(bench: &Built, from: &str, to: &str) -> String {
    let answer = bench.run("resistance", &[("from", from), ("to", to)]);
    assert!(answer.entries.is_empty(), "{answer:#?}");
    answer.notes.join(" ")
}

fn found(entry: &Entry, name: &str) -> [f64; 3] {
    numbers(&figure(entry, name).value)
}

fn has_note(entry: &Entry, words: &str) -> bool {
    entry.notes.iter().any(|n| n.contains(words))
}

/// The share of the part in a row of the table, percent
fn share(entry: &Entry, row: usize) -> f64 {
    match &entry.table("Parts").unwrap().rows[row][4] {
        Cell::Value { value } => numbers(value)[1],
        other @ Cell::Item { .. } => panic!("{other:?} is no share"),
    }
}

#[test]
fn an_empty_board_has_no_entries_and_says_why() {
    let answer = Bench::new().build().run("resistance", &[]);
    assert!(answer.entries.is_empty());
    assert!(!answer.notes.is_empty());
}

#[test]
fn two_in_series_beside_a_third_by_hand() {
    let bench = Bench::new()
        .resistor("R1", "1k", ["/A", "/M"])
        .resistor("R2", "2k", ["/M", "/B"])
        .field("R1", "Tolerance", "1%")
        .field("R2", "Tolerance", "1%");
    let bench = exact(bench, "R3", "6k", ["/A", "/B"]).build();
    let entry = between(&bench, "/A", "/B");
    assert_eq!(entry.title, "/A to /B");
    // 3 kΩ within 1 % parallel to 6 kΩ
    close(
        found(&entry, "Resistance"),
        [2970.0 * 6e3 / 8970.0, 2e3, 3030.0 * 6e3 / 9030.0],
    );
    close(found(&entry, "Lowest way"), [2970.0, 3e3, 3030.0]);
    // Two thirds of the current through R1 and R2: 4/9 · 1 kΩ and 4/9 · 2 kΩ of 2 kΩ; 1/9 · 6 kΩ in R3
    close([share(&entry, 0)], [200.0 / 9.0]);
    close([share(&entry, 1)], [400.0 / 9.0]);
    close([share(&entry, 2)], [100.0 / 3.0]);
    let inputs = &figure(&entry, "Resistance").inputs;
    let names: Vec<&str> = inputs.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "R1",
            "R1 tolerance",
            "R2",
            "R2 tolerance",
            "R3",
            "R3 tolerance"
        ]
    );
    let cx = bench.circuit();
    for part in ["R1", "R2", "R3"] {
        let part = Item::Part(cx.find_part(part).unwrap());
        assert!(entry.subjects.contains(&part));
    }
    for net in ["/A", "/M", "/B"] {
        let net = Item::Net(cx.find_net(net).unwrap());
        assert!(entry.subjects.contains(&net));
    }
}

#[test]
fn the_way_over_ground_counts_beside_the_direct_one() {
    let bench = exact(Bench::new(), "R1", "10k", ["/A", "/B"]);
    let bench = exact(bench, "R2", "10k", ["/A", "GND"]);
    let bench = exact(bench, "R3", "10k", ["/B", "GND"]).build();
    // 10 kΩ parallel to 20 kΩ
    let entry = between(&bench, "/A", "/B");
    close(found(&entry, "Resistance"), [20e3 / 3.0; 3]);
    assert!(!has_note(&entry, "GND"));
}

#[test]
fn a_way_only_over_ground_says_so() {
    let bench = exact(Bench::new(), "R1", "1k", ["/A", "GND"]);
    let bench = exact(bench, "R2", "2k", ["/B", "GND"]).build();
    let entry = between(&bench, "/A", "/B");
    close(found(&entry, "Resistance"), [3e3; 3]);
    assert!(has_note(&entry, "GND"));
}

#[test]
fn a_link_of_zero_ohms_leaves_nothing_of_the_rest() {
    let bench = exact(Bench::new(), "R1", "1k", ["/A", "/B"])
        .resistor("R2", "0R", ["/A", "/B"])
        .build();
    let entry = between(&bench, "/A", "/B");
    close(found(&entry, "Resistance"), [0.0; 3]);
    assert!(has_note(&entry, "copper"));
}

#[test]
fn a_load_with_its_low_side_switch() {
    let bench = exact(Bench::new(), "R1", "10", ["+12V", "/LOAD"]);
    let bench = exact(bench, "R2", "1k", ["/LOAD", "GND"]);
    let bench = fet(bench, "Q1", NMOS, ["/EN", "GND", "/LOAD"]);
    let bench = bench.part_file("bench.toml", FET).build();
    let entry = between(&bench, "+12V", "GND");
    // 10 Ω, then 50 mΩ parallel to 1 kΩ
    let on = 10.0 + 0.05 * 1e3 / 1000.05;
    // The datasheet gives no lowest on-resistance
    close(found(&entry, "Resistance"), [10.0, on, on]);
    close(found(&entry, "Lowest way"), [10.0, 10.05, 10.05]);
    close(found(&entry, "With every switch off"), [1010.0; 3]);
    assert!(has_note(&entry, "Taken as on: Q1,"));
    assert!(has_note(&entry, "4.5 V from gate to source"));
}

#[test]
fn a_switch_without_data_is_unknown_with_the_reason() {
    let bench = exact(Bench::new(), "R1", "10", ["+12V", "/LOAD"]);
    let bench = fet(bench, "Q1", NMOS, ["/EN", "GND", "/LOAD"]).build();
    let entry = between(&bench, "+12V", "GND");
    let why = reason(&figure(&entry, "Resistance").value);
    assert!(why.contains("Q1") && why.contains("rds_on"), "{why}");
    close(found(&entry, "At least"), [10.0; 3]);
    let off = &figure(&entry, "With every switch off").value;
    assert_eq!(*off, Value::text("no connection"));
}

#[test]
fn every_unknown_part_on_the_way_is_named() {
    let bench = Bench::new()
        .part(
            "F1",
            "Device:Fuse",
            "1A",
            &[
                Pin::passive("1", "~", "+12V"),
                Pin::passive("2", "~", "/FUSED"),
            ],
        )
        .inductor("L1", "10u", ["/FUSED", "/OUT"])
        .build();
    let entry = between(&bench, "+12V", "/OUT");
    let why = reason(&figure(&entry, "Resistance").value);
    assert!(why.contains("F1") && why.contains("L1"), "{why}");
}

#[test]
fn an_unknown_part_that_hardly_matters_widens_the_ends() {
    let bench = exact(Bench::new(), "R1", "1k", ["/A", "/B"]);
    let bench = exact(bench, "R2", "1M", ["/X", "/B"]);
    let ends = [Pin::passive("1", "~", "/A"), Pin::passive("2", "~", "/X")];
    let bench = bench.part("F1", "Device:Fuse", "1A", &ends).build();
    let entry = between(&bench, "/A", "/B");
    // 1 kΩ alone, or parallel to 1 MΩ
    let low = 1e9 / 1.001e6;
    close(
        found(&entry, "Resistance"),
        [low, f64::midpoint(low, 1e3), 1e3],
    );
    assert!(has_note(&entry, "F1"));
}

#[test]
fn what_has_no_resistance_gives_no_entry() {
    let diode = [Pin::passive("1", "K", "/B"), Pin::passive("2", "A", "/A")];
    let bench = Bench::new()
        .part("D1", "Device:D_Zener", "5V1", &diode)
        .capacitor("C1", "100n", ["/A", "/C"])
        .resistor("R1", "1k", ["/D", "GND"])
        .build();
    assert!(none_between(&bench, "/A", "/B").contains("D1 (a Zener diode)"));
    assert!(none_between(&bench, "/A", "/C").contains("C1 (a capacitor)"));
    assert!(none_between(&bench, "/A", "/D").contains("No resistor"));
}

#[test]
fn a_diode_across_the_way_is_named_and_not_counted() {
    let diode = [Pin::passive("1", "K", "/B"), Pin::passive("2", "A", "/A")];
    let bench = exact(Bench::new(), "R1", "1k", ["/A", "/B"]);
    let bench = bench.part("D1", "Device:D", "1N4148", &diode).build();
    let entry = between(&bench, "/A", "/B");
    close(found(&entry, "Resistance"), [1e3; 3]);
    assert!(has_note(&entry, "D1"));
}

#[test]
fn the_low_side_of_a_half_bridge_stays_off() {
    let bench = fet(Bench::new(), "Q1", NMOS, ["/HI", "/SW", "+12V"]);
    let bench = fet(bench, "Q2", NMOS, ["/LO", "GND", "/SW"]);
    let bench = exact(bench, "R1", "0.05", ["+12V", "GND"]);
    let bench = bench.part_file("bench.toml", FET).build();
    // With Q2 on, R1 and Q2 would be a second way of 0.1 Ω
    let entry = between(&bench, "+12V", "/SW");
    close(found(&entry, "Resistance"), [0.0, 0.05, 0.05]);
    assert!(has_note(&entry, "Taken as on: Q1,"));
}

#[test]
fn a_pair_of_both_types_on_one_gate_is_not_on_together() {
    let bench = fet(Bench::new(), "Q1", PMOS, ["/IN", "+3V3", "/OUT"]);
    let bench = fet(bench, "Q2", NMOS, ["/IN", "GND", "/OUT"]);
    let bench = bench.part_file("bench.toml", FET).build();
    let entry = between(&bench, "+3V3", "/OUT");
    assert!(has_note(&entry, "Taken as on: Q1,"));
}

#[test]
fn parallel_mosfets_share_and_those_on_one_gate_go_together() {
    let bench = fet(Bench::new(), "Q1", NMOS, ["/G1", "/OUT", "/IN"]);
    let bench = fet(bench, "Q2", NMOS, ["/G2", "/OUT", "/IN"]);
    let bench = fet(bench, "Q3", NMOS, ["/G1", "GND", "/X"]);
    let bench = bench.part_file("bench.toml", FET).build();
    let entry = between(&bench, "/IN", "/OUT");
    close(found(&entry, "Resistance"), [0.0, 0.025, 0.025]);
    assert!(has_note(&entry, "Taken as on: Q1, Q2, Q3,"));
}

#[test]
fn a_contact_counts_and_two_throws_never_conduct_together() {
    let pins = [
        Pin::passive("1", "A", "/A"),
        Pin::passive("2", "B", "/COM"),
        Pin::passive("3", "C", "/C"),
    ];
    let bench = Bench::new()
        .part("SW1", "Switch:SW_SPDT", "SW_SPDT", &pins)
        .build();
    let entry = between(&bench, "/A", "/COM");
    close(found(&entry, "Resistance"), [0.0, 0.05, 0.1]);
    let given = [("from", "/A"), ("to", "/COM"), ("contact", "0.02")];
    let entry = bench.entry("resistance", &given);
    close(found(&entry, "Resistance"), [0.02; 3]);
    assert!(none_between(&bench, "/A", "/C").contains("No resistor"));
}

#[test]
fn mated_connectors_are_named() {
    let joined = "/3V3_EXT = module@A/+3V3";
    let bench = exact(Bench::new(), "R1", "10", ["/IN", joined]);
    let bench = exact(bench, "R2", "20", [joined, "/OUT"]).build();
    let entry = between(&bench, "/IN", "/OUT");
    close(found(&entry, "Resistance"), [30.0; 3]);
    assert!(has_note(&entry, "Mated connectors"));
}

#[test]
fn an_ic_on_the_way_is_named_and_not_counted() {
    let bench = exact(Bench::new(), "R1", "10k", ["/A", "/B"]);
    let pin = [Pin::io("1", "PA0", "/B")];
    let bench = bench
        .part("U1", "MCU_ST_STM32G0:STM32G071KBTx", "STM32G071KBT6", &pin)
        .build();
    let entry = between(&bench, "/A", "/B");
    close(found(&entry, "Resistance"), [10e3; 3]);
    assert!(has_note(&entry, "U1"));
}

#[test]
fn both_nets_are_needed_and_differ() {
    let bench = exact(Bench::new(), "R1", "10k", ["/A", "/B"]).build();
    for given in [&[("from", "/A")][..], &[("to", "/A")]] {
        let answer = bench.run("resistance", given);
        assert!(answer.entries.is_empty());
        assert!(answer.notes[0].contains("`from` and `to`"));
    }
    assert!(none_between(&bench, "/A", "/A").contains("same net"));
}

#[test]
fn a_high_side_switch_of_a_real_schematic() {
    let bench = Bench::schematic("rate-5_mosfet_heat").build();
    let entry = between(&bench, "+5V", "+5V_A");
    // The AO3401A has 85 mΩ at most with 2.5 V at the gate
    close(found(&entry, "Lowest way"), [0.0, 0.085, 0.085]);
    assert!(has_note(&entry, "Taken as on: Q1,"));
}

#[test]
fn a_highest_or_typical_value_is_no_lower_limit() {
    let typical = FET.replace("{ max = 0.05", "{ typ = 0.03, max = 0.05");
    for (file, nominal) in [(FET, 0.05), (typical.as_str(), 0.03)] {
        let ends = [Pin::passive("1", "~", "/A"), Pin::passive("2", "~", "/M")];
        let bench = Bench::new().part("F1", "Device:Fuse", "1A", &ends);
        let bench = fet(bench, "Q1", NMOS, ["/EN", "/B", "/M"]);
        let bench = bench.part_file("bench.toml", file).build();
        let entry = between(&bench, "/A", "/B");
        assert!(entry.figures.iter().all(|f| f.name != "At least"));
        let entry = between(&bench, "/M", "/B");
        close(found(&entry, "Resistance"), [0.0, nominal, 0.05]);
    }
}

#[test]
fn parallel_elements_of_one_part_are_not_taken_for_one() {
    let names = ["R1.1", "R1.2", "R2.1", "R2.2"];
    let array = |nets: [&str; 4]| {
        let numbers = ["1", "2", "3", "4"];
        let pins: Vec<Pin> = (0..4)
            .map(|i| Pin::passive(numbers[i], names[i], nets[i]))
            .collect();
        Bench::new()
            .part("RN1", "Device:R_Pack02", "1k", &pins)
            .field("RN1", "Tolerance", "0%")
            .build()
    };
    let entry = between(&array(["/A", "/B", "/A", "/B"]), "/A", "/B");
    let why = reason(&figure(&entry, "Resistance").value);
    assert!(why.contains("Several elements of RN1"), "{why}");
    let entry = between(&array(["/A", "/M", "/M", "/B"]), "/A", "/B");
    close(found(&entry, "Resistance"), [2e3; 3]);

    let pins = [
        Pin::passive("1", "S1", "/B"),
        Pin::input("2", "G1", "/EN"),
        Pin::passive("3", "S2", "/B"),
        Pin::input("4", "G2", "/EN"),
        Pin::passive("5", "D2", "/A"),
        Pin::passive("6", "D1", "/A"),
    ];
    let bench = Bench::new()
        .part("Q1", "Device:Q_Dual_NMOS_S1G1S2G2D2D1", "FET", &pins)
        .field("Q1", "MPN", "BENCH-FET")
        .part_file("bench.toml", FET)
        .build();
    let entry = between(&bench, "/A", "/B");
    let why = reason(&figure(&entry, "Resistance").value);
    assert!(why.contains("Several elements of Q1"), "{why}");
}

#[test]
fn a_mosfet_with_several_pins_per_net_is_one_element() {
    let pins = [
        Pin::passive("1", "S", "/B"),
        Pin::passive("2", "S", "/B"),
        Pin::passive("3", "S", "/B"),
        Pin::input("4", "G", "/EN"),
        Pin::passive("5", "D", "/A"),
        Pin::passive("6", "D", "/A"),
    ];
    let bench = Bench::new()
        .part("Q1", "Transistor_FET:BENCH_NMOS", "NMOS", &pins)
        .field("Q1", "MPN", "BENCH-FET")
        .part_file("bench.toml", FET)
        .build();
    let entry = between(&bench, "/A", "/B");
    close(found(&entry, "Resistance"), [0.0, 0.05, 0.05]);
}

#[test]
fn a_transistor_of_no_stated_kind_with_a_base_is_bipolar() {
    let pins = [
        Pin::input("1", "B", "/EN"),
        Pin::passive("2", "E", "/B"),
        Pin::passive("3", "C", "/A"),
    ];
    let bench = Bench::new().part("Q1", "Vendor:Q_X", "X", &pins).build();
    assert!(none_between(&bench, "/A", "/B").contains("Q1 (a bipolar transistor)"));
}

#[test]
fn a_shunt_with_four_terminals_counts_between_its_current_pins() {
    let pins = [
        Pin::passive("1", "1", "/A"),
        Pin::passive("2", "2", "/SA"),
        Pin::passive("3", "3", "/SB"),
        Pin::passive("4", "4", "/B"),
    ];
    let bench = Bench::new()
        .part("R1", "Device:R_Shunt", "10m", &pins)
        .field("R1", "Tolerance", "0%")
        .build();
    for (from, to) in [("/A", "/B"), ("/SA", "/SB"), ("/SA", "/B")] {
        let entry = between(&bench, from, to);
        close(found(&entry, "Resistance"), [0.01; 3]);
    }
    close(found(&between(&bench, "/A", "/SA"), "Resistance"), [0.0; 3]);
}

#[test]
fn a_winding_counts_with_its_stated_resistance_as_the_highest() {
    let bench = Bench::new()
        .inductor("L1", "10u", ["/A", "/B"])
        .field("L1", "MPN", "BENCH-COIL")
        .part_file("bench.toml", COIL)
        .build();
    let entry = between(&bench, "/A", "/B");
    close(found(&entry, "Resistance"), [0.0, 0.2, 0.2]);
    assert!(has_note(&entry, "L1 counts as the highest"));
}

#[test]
fn a_bussed_array_with_two_elements_on_one_net_is_unknown() {
    let array = |last: &str| {
        let pins = [
            Pin::passive("1", "common", "/A"),
            Pin::passive("2", "R1", "/B"),
            Pin::passive("3", "R2", last),
            Pin::passive("4", "R3", "/D"),
        ];
        Bench::new()
            .part("RN1", "Device:R_Network03", "1k", &pins)
            .field("RN1", "Tolerance", "0%")
            .build()
    };
    close(
        found(&between(&array("/C"), "/A", "/B"), "Resistance"),
        [1e3; 3],
    );
    let entry = between(&array("/B"), "/A", "/B");
    let why = reason(&figure(&entry, "Resistance").value);
    assert!(why.contains("Several elements of RN1"), "{why}");
}
