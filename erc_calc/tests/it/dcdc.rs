//! DC-DC converters (RPT-3, RPT-4)

use erc_calc::test_support::{Bench, Pin, close, figure, numbers, reason};
use erc_calc::{Cell, Entry, Item, Value};

/// Converters at 500 kHz, an inductor, a MOSFET and a diode with round figures
const PARTS: &str = r#"
[docs]
TEST = "Made up for this test"

[[part]]
name = "BENCH-CONV"
match = ["BENCH-CONV"]
[part.figures]
frequency = { typ = 500e3, doc = "TEST p. 1" }

[[part]]
name = "BENCH-RATED"
match = ["BENCH-RATED"]
[part.figures]
frequency_resistor = { typ = 1e10, doc = "TEST p. 1" }
iout_max = { max = 4.0, doc = "TEST p. 1" }
ripple_ratio = { min = 0.2, max = 0.4, doc = "TEST p. 1" }
switch_limit = { min = 5.0, doc = "TEST p. 1" }

[[part]]
name = "BENCH-COIL"
match = ["BENCH-COIL"]
[part.passive]
isat = { is = 2.3, doc = "TEST p. 2" }
dcr = { is = 0.02, doc = "TEST p. 2" }

[[part]]
name = "BENCH-FET"
match = ["BENCH-FET"]
[part.figures]
rds_on = { max = 0.01, doc = "TEST p. 3" }
rds_on_vgs = { min = 4.5, doc = "TEST p. 3" }
gate_charge = { typ = 10e-9, doc = "TEST p. 3" }
theta_ja = { max = 50.0, doc = "TEST p. 3" }
junction_max = { max = 150.0, doc = "TEST p. 3" }

[[part]]
name = "BENCH-DIODE"
match = ["BENCH-DIODE"]
[part.figures]
forward_voltage = { typ = 0.5, doc = "TEST p. 4" }
"#;

const CONVERTER: &str = "Regulator_Switching:Converter";
const NMOS: &str = "Device:Q_NMOS_GSD";

fn found(entry: &Entry, name: &str) -> [f64; 3] {
    numbers(&figure(entry, name).value)
}

fn unknown<'e>(entry: &'e Entry, name: &str) -> &'e str {
    reason(&figure(entry, name).value)
}

fn nominal(entry: &Entry, name: &str) -> [f64; 1] {
    [found(entry, name)[1]]
}

/// The field of a table by its row and the title of its column
fn field<'e>(entry: &'e Entry, table: &str, row: usize, column: &str) -> &'e Value {
    let table = entry.table(table).expect("the table is there");
    let at = table.columns.iter().position(|c| c.title == column);
    match &table.rows[row][at.expect("the column is there")] {
        Cell::Value { value } => value,
        Cell::Item { item } => panic!("{column} is {item:?}"),
    }
}

fn has_note(notes: &[String], text: &str) -> bool {
    notes.iter().any(|n| n.contains(text))
}

/// A converter from `input` that switches `node`
fn converter(bench: Bench, designator: &str, mpn: &str, [input, node]: [&str; 2]) -> Bench {
    let feedback = format!("/{designator}_FB");
    let pins = [
        Pin::power("1", "VIN", input),
        Pin::power("2", "GND", "GND"),
        Pin::output("3", "SW", node),
        Pin::input("4", "FB", &feedback),
    ];
    bench
        .part(designator, CONVERTER, mpn, &pins)
        .field(designator, "MPN", mpn)
}

/// 10 V to 5 V with 10 µH ±20 %
fn step_down(mpn: &str) -> Bench {
    let bench = Bench::new().part_file("bench.toml", PARTS);
    converter(bench, "U1", mpn, ["+10V", "/SW"])
        .inductor("L1", "10uH", ["/SW", "+5V"])
        .field("L1", "MPN", "BENCH-COIL")
        .field("L1", "Tolerance", "20%")
        .volts("+10V", 10.0)
        .volts("+5V", 5.0)
}

/// 5 V to 10 V with 10 µH and a diode
fn step_up() -> Bench {
    let bench = Bench::new().part_file("bench.toml", PARTS);
    converter(bench, "U1", "BENCH-CONV", ["+5V", "/SW"])
        .inductor("L1", "10uH", ["+5V", "/SW"])
        .part(
            "D1",
            "Device:D_Schottky",
            "BENCH-DIODE",
            &[
                Pin::passive("1", "K", "+10V"),
                Pin::passive("2", "A", "/SW"),
            ],
        )
        .field("D1", "MPN", "BENCH-DIODE")
        .capacitor("C1", "10uF", ["+10V", "GND"])
        .volts("+10V", 10.0)
        .volts("+5V", 5.0)
        .current("+10V", 1.0)
}

fn mosfet(bench: Bench, designator: &str, [gate, source, drain]: [&str; 3]) -> Bench {
    let pins = [
        Pin::input("1", "G", gate),
        Pin::passive("2", "S", source),
        Pin::passive("3", "D", drain),
    ];
    bench
        .part(designator, NMOS, "BENCH-FET", &pins)
        .field(designator, "MPN", "BENCH-FET")
}

/// A controller from 20 V to 5 V at 5 A with both MOSFETs outside
fn controller() -> Bench {
    let pins = [
        Pin::power("1", "VIN", "+20V"),
        Pin::power("2", "GND", "GND"),
        Pin::io("3", "SW", "/SW"),
        Pin::output("4", "HO", "/HG"),
        Pin::output("5", "LO", "/LG"),
        Pin::input("6", "FB", "/FB"),
    ];
    let bench = Bench::new()
        .part_file("bench.toml", PARTS)
        .part("U1", CONVERTER, "BENCH-CONV", &pins)
        .field("U1", "MPN", "BENCH-CONV");
    let bench = mosfet(bench, "Q1", ["/HG", "/SW", "+20V"]);
    mosfet(bench, "Q2", ["/LG", "GND", "/SW"])
        .inductor("L1", "10uH", ["/SW", "+5V"])
        .volts("+20V", 20.0)
        .volts("+5V", 5.0)
        .current("+5V", 5.0)
}

/// What no part data state of a MOSFET stage: 5 V at the gate, 20 ns edges and dead time, no rise of the resistance
const TIMES: [(&str, &str); 4] = [
    ("gate", "5"),
    ("edge", "20e-9"),
    ("dead", "20e-9"),
    ("hot", "1"),
];

#[test]
fn an_empty_board_has_no_entries_and_says_why() {
    let answer = Bench::new().build().run("dcdc", &[]);
    assert!(answer.entries.is_empty());
    assert!(!answer.notes.is_empty());
}

#[test]
fn a_step_down_converter() {
    let board = step_down("BENCH-CONV")
        .capacitor("C1", "10uF", ["+5V", "GND"])
        .field("C1", "Tolerance", "20%")
        .capacitor("C2", "20uF", ["+10V", "GND"])
        .field("C2", "Tolerance", "20%")
        .current("+5V", 2.0)
        .build();
    let entry = board.entry("dcdc", &[]);
    assert_eq!(entry.title, "+5V from +10V by U1");
    close(found(&entry, "Duty cycle"), [0.5; 3]);
    // (10 V - 5 V) · 0.5 / (500 kHz · 10 µH) = 0.5 A; at 12 µH and 8 µH 0.5 / 1.2 and 0.5 / 0.8
    close(found(&entry, "Ripple current"), [0.5 / 1.2, 0.5, 0.625]);
    close(found(&entry, "Ripple share"), [25.0 / 1.2, 25.0, 31.25]);
    // 2 A and half the ripple
    close(
        found(&entry, "Peak inductor current"),
        [2.0 + 0.25 / 1.2, 2.25, 2.3125],
    );
    // 2.3 A of saturation current against the peak
    let margin = |peak: f64| 100.0 * (2.3 / peak - 1.0);
    close(
        found(&entry, "Saturation margin"),
        [margin(2.3125), margin(2.25), margin(2.0 + 0.25 / 1.2)],
    );
    assert!(
        has_note(&entry.notes, "saturation current of L1"),
        "{:?}",
        entry.notes
    );
    // sqrt(2² + 0.5² / 12), and its square through 20 mΩ
    close(
        nominal(&entry, "Inductor RMS current"),
        [(4.0 + 0.25 / 12.0_f64).sqrt()],
    );
    close(
        nominal(&entry, "Inductor copper loss"),
        [(4.0 + 0.25 / 12.0) * 0.02],
    );
    // 0.5 A / (8 · 500 kHz · 10 µF) = 12.5 mV; L and C both 20 % up or down
    close(
        found(&entry, "Output ripple"),
        [12.5e-3 / 1.44, 12.5e-3, 12.5e-3 / 0.64],
    );
    // 2 A · 0.5 · 0.5 / (500 kHz · 20 µF) = 50 mV, whatever the inductor
    close(
        found(&entry, "Input ripple"),
        [0.05 / 1.2, 0.05, 0.05 / 0.8],
    );
    // 0.5 A / sqrt(12); sqrt(2² · 0.5 · 0.5 + 0.5 · 0.5² / 12)
    close(
        nominal(&entry, "Output capacitor current"),
        [0.5 / 12.0_f64.sqrt()],
    );
    close(
        nominal(&entry, "Input capacitor current"),
        [(1.0 + 0.125 / 12.0_f64).sqrt()],
    );
    // 5 V · 0.5 / (500 kHz · 0.3 · 2 A)
    close(
        found(&entry, "Inductance for the usual ripple"),
        [2.5 / 300e3; 3],
    );
    // The series resistance and the DC bias curve have no source
    assert!(unknown(&entry, "Output ripple by resistance").contains("C1"));
    assert!(has_note(&entry.notes, "from C1, C2"), "{:?}", entry.notes);
    // Nothing is outside: no table of MOSFETs, and a note
    assert!(entry.table("MOSFETs").is_none());
    assert!(
        has_note(&entry.notes, "no MOSFET losses"),
        "{:?}",
        entry.notes
    );

    let circuit = board.circuit();
    for part in ["U1", "L1", "C1", "C2"] {
        let part = circuit.find_part(part).expect("the part is on the board");
        assert!(entry.subjects.contains(&Item::Part(part)));
    }
    assert_eq!(entry.curves.len(), 2);
    for curve in &entry.curves {
        assert_eq!(curve.marks.len(), 1, "{}", curve.name);
        assert!(
            curve.lines.iter().all(|l| l.points.len() >= 100),
            "{}",
            curve.name
        );
    }
}

#[test]
fn a_step_up_converter() {
    let entry = step_up().build().entry("dcdc", &[]);
    assert_eq!(entry.title, "+10V from +5V by U1");
    close(found(&entry, "Duty cycle"), [0.5; 3]);
    // 5 V · 0.5 / (500 kHz · 10 µH) = 0.5 A on a mean of 1 A / 0.5
    close(nominal(&entry, "Ripple current"), [0.5]);
    close(nominal(&entry, "Peak inductor current"), [2.25]);
    // 1 A · 0.5 / (500 kHz · 10 µF)
    close(nominal(&entry, "Output ripple"), [0.1]);
    // 0.5 V · 2 A for half of the time
    close(found(&entry, "Diode loss"), [0.5; 3]);
    assert!(unknown(&entry, "Input capacitance").contains("No capacitor"));
    assert!(
        has_note(&entry.notes, "without losses"),
        "{:?}",
        entry.notes
    );
}

#[test]
fn a_controller_with_two_mosfets() {
    let entry = controller().build().entry("dcdc", &TIMES);
    // D = 0.25, ripple 15 V · 0.25 / (500 kHz · 10 µH) = 0.75 A, I² + ΔI² / 12 = 25.046875 A²
    assert_eq!(
        field(&entry, "MOSFETs", 0, "Role"),
        &Value::text("main switch")
    );
    let at = |row: usize, column: &str| [numbers(field(&entry, "MOSFETs", row, column))[1]];
    close(at(0, "Conduction"), [25.046875 * 0.25 * 0.01]);
    // 20 V · 5 A · 20 ns · 500 kHz
    close(at(0, "Switching"), [1.0]);
    // 10 nC · 5 V · 500 kHz
    close(at(0, "Gate"), [0.025]);
    close(at(0, "Total"), [0.0626171875 + 1.025]);
    // 25 °C and 50 °C/W
    close(at(0, "Junction"), [25.0 + 50.0 * 1.0876171875]);
    assert_eq!(
        field(&entry, "MOSFETs", 1, "Role"),
        &Value::text("rectifier")
    );
    close(at(1, "Conduction"), [25.046875 * 0.75 * 0.01]);
    // 2 · 1 V · 5 A · 20 ns · 500 kHz
    close(at(1, "Dead time"), [0.1]);
    assert_eq!(
        field(&entry, "MOSFETs", 1, "Switching"),
        &Value::text("none")
    );
    close(at(1, "Total"), [0.1878515625 + 0.125]);
    close(
        nominal(&entry, "MOSFET losses"),
        [1.0876171875 + 0.3128515625],
    );
    // The part data have the charge at one gate voltage only
    assert!(
        has_note(&entry.notes, "gate loss is higher"),
        "{:?}",
        entry.notes
    );
}

#[test]
fn a_loss_without_its_source_is_unknown() {
    let board = controller().build();
    let entry = board.entry("dcdc", &[("gate", "5")]);
    assert!(reason(field(&entry, "MOSFETs", 0, "Switching")).contains("`edge`"));
    assert!(reason(field(&entry, "MOSFETs", 1, "Dead time")).contains("`dead`"));
    assert!(unknown(&entry, "MOSFET losses").contains("switching time"));
    // The resistance is assumed 1.5 times as high when hot
    let conduction = numbers(field(&entry, "MOSFETs", 0, "Conduction"))[1];
    close([conduction], [25.046875 * 0.25 * 0.015]);
    // 3 V are less than the 4.5 V for which the resistance is stated
    let entry = board.entry("dcdc", &[("gate", "3")]);
    assert!(reason(field(&entry, "MOSFETs", 0, "On-resistance")).contains("4.5 V"));
    let entry = board.entry("dcdc", &[]);
    assert!(reason(field(&entry, "MOSFETs", 0, "Gate")).contains("`gate`"));
}

#[test]
fn parallel_mosfets_share_the_current() {
    let board = mosfet(controller(), "Q3", ["/HG", "/SW", "+20V"]).build();
    let entry = board.entry("dcdc", &TIMES);
    let rows = &entry.table("MOSFETs").expect("three MOSFETs").rows;
    assert_eq!(rows.len(), 3);
    // Half the current through each: a quarter of the heat
    let conduction = numbers(field(&entry, "MOSFETs", 0, "Conduction"))[1];
    close([conduction], [25.046875 / 4.0 * 0.25 * 0.01]);
    assert!(has_note(
        &entry.notes,
        "Q3 has another transistor in parallel"
    ));
}

#[test]
fn a_controller_without_a_pin_on_the_switching_node() {
    let pins = [
        Pin::power("1", "VIN", "+5V"),
        Pin::power("2", "GND", "GND"),
        Pin::output("3", "GATE", "/DRV"),
        Pin::input("4", "FB", "/FB"),
    ];
    let bench = Bench::new()
        .part_file("bench.toml", PARTS)
        .part("U1", CONVERTER, "BENCH-CONV", &pins)
        .field("U1", "MPN", "BENCH-CONV")
        .resistor("R1", "10", ["/DRV", "/G"]);
    // The source goes through a current-sense resistor
    let entry = mosfet(bench, "Q1", ["/G", "/CS", "/D"])
        .resistor("R2", "0.01", ["/CS", "GND"])
        .inductor("L1", "10uH", ["+5V", "/D"])
        .part(
            "D1",
            "Device:D_Schottky",
            "BENCH-DIODE",
            &[Pin::passive("1", "K", "+10V"), Pin::passive("2", "A", "/D")],
        )
        .volts("+10V", 10.0)
        .volts("+5V", 5.0)
        .current("+10V", 1.0)
        .build()
        .entry("dcdc", &TIMES);
    assert_eq!(entry.title, "+10V from +5V by U1");
    // 2 A of mean inductor current against the output voltage: 10 V · 2 A · 20 ns · 500 kHz
    close(
        [numbers(field(&entry, "MOSFETs", 0, "Switching"))[1]],
        [0.2],
    );
}

#[test]
fn a_part_rating_stands_in_for_the_current() {
    let board = step_down("BENCH-RATED").build();
    let entry = board.entry("dcdc", &[]);
    close(found(&entry, "Output current"), [4.0; 3]);
    assert!(
        has_note(&entry.notes, "states no current of +5V"),
        "{:?}",
        entry.notes
    );
    // No resistor at a timing pin
    assert!(unknown(&entry, "Switching frequency").contains("`frequency`"));
    assert!(unknown(&entry, "Ripple current").contains("`frequency`"));
    // 20 % to 40 % of the rated 4 A, whatever the load: 2.5 V / (500 kHz · 1.2 A), and 1.6 A and 0.8 A at the ends
    let entry = board.entry("dcdc", &[("frequency", "500k"), ("current", "1")]);
    close(
        found(&entry, "Inductance for the usual ripple"),
        [2.5 / 800e3, 2.5 / 600e3, 2.5 / 400e3],
    );
    let entry = board.entry("dcdc", &[("frequency", "500k"), ("current", "5")]);
    assert!(
        has_note(&entry.notes, "above the current limit of U1"),
        "{:?}",
        entry.notes
    );
}

#[test]
fn a_resistor_sets_the_frequency() {
    let pins = [
        Pin::power("1", "VIN", "+10V"),
        Pin::power("2", "GND", "GND"),
        Pin::output("3", "SW", "/SW"),
        Pin::input("4", "FB", "/FB"),
        Pin::passive("5", "RT", "/RT"),
    ];
    let entry = Bench::new()
        .part_file("bench.toml", PARTS)
        .part("U1", CONVERTER, "BENCH-RATED", &pins)
        .field("U1", "MPN", "BENCH-RATED")
        .inductor("L1", "10uH", ["/SW", "+5V"])
        .resistor("R1", "20k", ["/RT", "GND"])
        .field("R1", "Tolerance", "1%")
        .volts("+10V", 10.0)
        .volts("+5V", 5.0)
        .build()
        .entry("dcdc", &[]);
    // 1e10 Hz·Ω / 20 kΩ
    close(
        found(&entry, "Switching frequency"),
        [500e3 / 1.01, 500e3, 500e3 / 0.99],
    );
}

#[test]
fn an_unknown_current_leaves_the_ripple() {
    let entry = step_down("BENCH-CONV").build().entry("dcdc", &[]);
    assert!(unknown(&entry, "Output current").contains("+5V"));
    assert!(unknown(&entry, "Peak inductor current").contains("`current`"));
    // The ripple needs no load
    close(nominal(&entry, "Ripple current"), [0.5]);
}

#[test]
fn the_inputs_of_a_person() {
    let board = step_down("BENCH-CONV").current("+5V", 2.0).build();
    // D = 0.25: 15 V · 0.25 / 5 V·s/A
    let entry = board.entry("dcdc", &[("input", "20")]);
    close(nominal(&entry, "Ripple current"), [0.75]);
    // D = 0.2: 8 V · 0.2 / 5
    let entry = board.entry("dcdc", &[("output", "2")]);
    close(nominal(&entry, "Ripple current"), [0.32]);
    let entry = board.entry("dcdc", &[("current", "3")]);
    close(nominal(&entry, "Peak inductor current"), [3.25]);
    let entry = board.entry("dcdc", &[("frequency", "1M")]);
    close(nominal(&entry, "Ripple current"), [0.25]);
    // The inputs of the MOSFETs
    let conduction = |hot: &str| {
        let entry = controller()
            .build()
            .entry("dcdc", &[("gate", "5"), ("hot", hot)]);
        numbers(field(&entry, "MOSFETs", 0, "Conduction"))[1]
    };
    close([conduction("2")], [2.0 * conduction("1")]);
}

#[test]
fn an_input_below_the_output_is_no_working_point() {
    let board = step_down("BENCH-CONV").current("+5V", 2.0).build();
    let entry = board.entry("dcdc", &[("input", "4")]);
    assert!(unknown(&entry, "Ripple current").contains("not above the output"));
    assert!(unknown(&entry, "Duty cycle").contains("not above the output"));
    assert!(entry.curves.is_empty());
    let entry = step_up().build().entry("dcdc", &[("input", "12")]);
    assert!(unknown(&entry, "Ripple current").contains("not below the output"));
}

#[test]
fn capacitors_share_the_ripple_current() {
    let bench = || step_down("BENCH-CONV").current("+5V", 2.0);
    let entry = bench()
        .capacitor("C1", "10uF", ["+5V", "GND"])
        .capacitor("C2", "10uF", ["+5V", "GND"])
        .capacitor("C3", "100nF", ["+5V", "GND"])
        .build()
        .entry("dcdc", &[]);
    // The small one carries next to nothing and is left out
    assert_eq!(entry.table("Capacitors").expect("the table").rows.len(), 2);
    let amps = numbers(field(&entry, "Capacitors", 0, "Ripple current"))[1];
    close([amps], [0.5 / 12.0_f64.sqrt() / 2.0]);
    // Unlike ones need their series resistance
    let entry = bench()
        .capacitor("C1", "10uF", ["+5V", "GND"])
        .capacitor("C2", "22uF", ["+5V", "GND"])
        .build()
        .entry("dcdc", &[]);
    let why = reason(field(&entry, "Capacitors", 0, "Ripple current"));
    assert!(why.contains("esr") && why.contains("C1"), "{why}");
}

fn bead(bench: Bench, designator: &str, [from, to]: [&str; 2]) -> Bench {
    let pins = [Pin::passive("1", "~", from), Pin::passive("2", "~", to)];
    bench.part(designator, "Device:FerriteBead", "600R", &pins)
}

#[test]
fn the_current_of_a_branch_is_not_the_output_current() {
    let load = |bench: Bench| {
        let pins = [
            Pin::passive("1", "Pin_1", "+5V"),
            Pin::passive("2", "Pin_2", "GND"),
        ];
        bench.part("J1", "Connector:Conn_01x02_Pin", "Load", &pins)
    };
    let branch = |mpn| bead(load(step_down(mpn)), "FB1", ["+5V", "+5V_A"]).current("+5V_A", 0.1);
    let entry = branch("BENCH-CONV").build().entry("dcdc", &[]);
    assert!(unknown(&entry, "Output current").contains("+5V:"));
    // The rating counts where the part has one
    let entry = branch("BENCH-RATED").build().entry("dcdc", &[]);
    close(found(&entry, "Output current"), [4.0; 3]);
    let entry = branch("BENCH-CONV")
        .current("+5V", 2.0)
        .build()
        .entry("dcdc", &[]);
    close(found(&entry, "Output current"), [2.0; 3]);
    // With nothing else at the output, all of it goes through the current-sense resistor
    let entry = step_down("BENCH-CONV")
        .capacitor("C1", "10uF", ["+5V", "GND"])
        .resistor("R1", "0.01", ["+5V", "+5V_OUT"])
        .current("+5V_OUT", 3.0)
        .build()
        .entry("dcdc", &[]);
    close(found(&entry, "Output current"), [3.0; 3]);
}

#[test]
fn a_capacitor_without_a_value_leaves_the_sum_unknown() {
    let entry = step_down("BENCH-CONV")
        .capacitor("C1", "10uF", ["+5V", "GND"])
        .capacitor("C2", "TBD", ["+5V", "GND"])
        .current("+5V", 2.0)
        .build()
        .entry("dcdc", &[]);
    assert!(unknown(&entry, "Output capacitance").contains("C2"));
    assert!(unknown(&entry, "Output ripple").contains("C2"));
    assert_eq!(entry.table("Capacitors").expect("the table").rows.len(), 2);
}

#[test]
fn linked_converters_have_an_entry_each() {
    let bench = converter(step_down("BENCH-CONV"), "U2", "BENCH-CONV", ["+5V", "/SW2"])
        .inductor("L2", "10uH", ["/SW2", "+2V5"])
        .volts("+2V5", 2.5);
    let board = bench.build();
    let answer = board.run("dcdc", &[]);
    let titles: Vec<&str> = answer.entries.iter().map(|e| e.title.as_str()).collect();
    assert_eq!(titles, ["+5V from +10V by U1", "+2V5 from +5V by U2"]);
    let entry = board.entry("dcdc", &[("converter", "U2")]);
    assert_eq!(entry.title, "+2V5 from +5V by U2");
}

#[test]
fn two_phases_share_the_load() {
    let pins = [
        Pin::power("1", "VIN", "+10V"),
        Pin::power("2", "GND", "GND"),
        Pin::output("3", "SW1", "/SW_A"),
        Pin::output("4", "SW2", "/SW_B"),
        Pin::input("5", "FB", "/FB"),
    ];
    let entry = Bench::new()
        .part_file("bench.toml", PARTS)
        .part("U1", CONVERTER, "BENCH-CONV", &pins)
        .field("U1", "MPN", "BENCH-CONV")
        .inductor("L1", "10uH", ["/SW_A", "+5V"])
        .inductor("L2", "10uH", ["/SW_B", "+5V"])
        .capacitor("C1", "10uF", ["+5V", "GND"])
        .volts("+10V", 10.0)
        .volts("+5V", 5.0)
        .current("+5V", 4.0)
        .build()
        .entry("dcdc", &[]);
    // 2 A in each, and half of 0.5 A
    close(nominal(&entry, "Peak inductor current"), [2.25]);
    assert!(unknown(&entry, "Output ripple").contains("2 phases"));
    assert!(has_note(&entry.notes, "2 phases"));
}

#[test]
fn what_is_no_such_converter() {
    // A filter: an inductor between two rails, with no part that switches
    let filter = Bench::new()
        .inductor("L1", "10uH", ["+5V", "+5V_A"])
        .capacitor("C1", "10uF", ["+5V_A", "GND"])
        .volts("+5V", 5.0);
    let answer = filter.build().run("dcdc", &[]);
    assert!(answer.entries.is_empty(), "{answer:#?}");

    // An inductor to the ground makes a negative output
    let bench = Bench::new().part_file("bench.toml", PARTS);
    let inverting = converter(bench, "U1", "BENCH-CONV", ["+10V", "/SW"])
        .inductor("L1", "10uH", ["/SW", "GND"])
        .volts("+10V", 10.0);
    let answer = inverting.build().run("dcdc", &[]);
    assert!(answer.entries.is_empty(), "{answer:#?}");
    assert!(
        has_note(&answer.notes, "U1 is left out"),
        "{:?}",
        answer.notes
    );

    // A SEPIC: a capacitor couples the switching node to a second inductor
    let bench = Bench::new().part_file("bench.toml", PARTS);
    let sepic = converter(bench, "U1", "BENCH-CONV", ["+5V", "/SW"])
        .inductor("L1", "10uH", ["+5V", "/SW"])
        .capacitor("C1", "1uF", ["/SW", "/X"])
        .inductor("L2", "10uH", ["/X", "GND"])
        .part(
            "D1",
            "Device:D_Schottky",
            "BENCH-DIODE",
            &[Pin::passive("1", "K", "+3V3"), Pin::passive("2", "A", "/X")],
        )
        .volts("+5V", 5.0)
        .volts("+3V3", 3.3);
    let answer = sepic.build().run("dcdc", &[]);
    assert!(answer.entries.is_empty(), "{answer:#?}");
    assert!(
        has_note(&answer.notes, "U1 is left out"),
        "{:?}",
        answer.notes
    );
}

#[test]
fn a_motor_bridge_is_no_converter() {
    let answer = Bench::schematic("drv-7_half_bridge_snubber")
        .build()
        .run("dcdc", &[]);
    assert!(!answer.entries.is_empty(), "its two step-down converters");
    for entry in &answer.entries {
        assert!(entry.table("MOSFETs").is_none(), "{}", entry.title);
        assert!(!entry.title.contains("PHASE"), "{}", entry.title);
    }
}

#[test]
fn the_inductor_losses_of_a_real_schematic() {
    let mut bench = Bench::schematic("pas-31_core_loss").volts("+12V", 12.0);
    for net in ["+3V3_A", "+3V3_B", "+3V3_C"] {
        bench = bench.volts(net, 3.3);
    }
    let board = bench.build();
    assert_eq!(board.run("dcdc", &[]).entries.len(), 3);
    let entry = board.entry("dcdc", &[("converter", "U1")]);
    // 1.328e10 Hz·Ω / 26.7 kΩ = 497.4 kHz
    close(nominal(&entry, "Switching frequency"), [1.328e10 / 26.7e3]);
    // 8.7 V · 0.275 / (497.4 kHz · 1 µH) = 4.810 A
    let ripple = found(&entry, "Ripple current")[1];
    assert!((ripple - 4.810).abs() < 0.001, "{ripple}");
    // 0.311 W · 0.4974^1.026 · (0.0374 · 4.81 / 0.1)^2.38 = 0.311 · 0.4885 · 4.045
    let core = found(&entry, "Inductor core loss")[1];
    assert!((core - 0.614).abs() < 0.01, "{core}");
}
