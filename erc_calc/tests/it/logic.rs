//! Logic truth tables (RPT-14)

use erc_calc::test_support::{Bench, Built, Pin, figure, numbers, reason, run};
use erc_calc::{Cell, Circuit, Entry, Item, Table, Value};

/// A two-input gate in a small package: A on pin 1, B on pin 2, Y on pin 4
fn gate2(bench: Bench, name: &str, value: &str, nets: [&str; 3]) -> Bench {
    let pins = [
        Pin::input("1", "A", nets[0]),
        Pin::input("2", "B", nets[1]),
        Pin::power("3", "GND", "GND"),
        Pin::output("4", "Y", nets[2]),
        Pin::power("5", "VCC", "+3V3"),
    ];
    bench.part(name, &format!("74xGxx:{value}"), value, &pins)
}

/// A buffer or inverter in a small package: A on pin 2, Y on pin 4
fn gate1(bench: Bench, name: &str, value: &str, nets: [&str; 2]) -> Bench {
    let pins = [
        Pin::input("2", "A", nets[0]),
        Pin::power("3", "GND", "GND"),
        Pin::output("4", "Y", nets[1]),
        Pin::power("5", "VCC", "+3V3"),
    ];
    bench.part(name, &format!("74xGxx:{value}"), value, &pins)
}

/// The tri-state buffer 74LVC1G125, whose enable is pin 1
fn tri_state(enable_name: &str, enable: &str) -> Bench {
    let pins = [
        Pin::input("1", enable_name, enable),
        Pin::input("2", "", "/A"),
        Pin::power("3", "GND", "GND"),
        Pin::output("4", "", "/Y"),
        Pin::power("5", "VCC", "+3V3"),
    ];
    Bench::new().part("U1", "74xGxx:74LVC1G125", "74LVC1G125", &pins)
}

fn table<'e>(entry: &'e Entry, name: &str) -> &'e Table {
    entry.table(name).expect("the entry has the table")
}

fn show(cell: &Cell) -> String {
    match cell {
        Cell::Value { value } => value.show(),
        Cell::Item { item } => format!("{item:?}"),
    }
}

/// The titles of the columns of the truth table
fn columns(entry: &Entry) -> Vec<&str> {
    let columns = &table(entry, "Truth table").columns;
    columns.iter().map(|c| c.title.as_str()).collect()
}

/// The rows of the truth table: `0 1 Z`
fn rows(entry: &Entry) -> Vec<String> {
    let row = |cells: &Vec<Cell>| cells.iter().map(show).collect::<Vec<String>>().join(" ");
    table(entry, "Truth table").rows.iter().map(row).collect()
}

fn function(entry: &Entry, net: &str) -> String {
    figure(entry, &format!("Function of {net}")).value.show()
}

fn titles(built: &Built) -> Vec<String> {
    let entries = built.run("logic", &[]).entries;
    entries.into_iter().map(|e| e.title).collect()
}

fn assert_note(notes: &[String], part: &str) {
    let has = notes.iter().any(|note| note.contains(part));
    assert!(has, "a note with `{part}` in {notes:?}");
}

#[test]
fn an_empty_board_has_no_entries_and_says_why() {
    let answer = Bench::new().build().run("logic", &[]);
    assert!(answer.entries.is_empty());
    assert!(!answer.notes.is_empty());
}

/// A NAND with an inverter behind it is an AND
fn nand_and_inverter() -> Bench {
    let bench = gate2(Bench::new(), "U1", "74LVC1G00", ["/A", "/B", "/N"]);
    gate1(bench, "U2", "74LVC1G04", ["/N", "/Y"])
}

#[test]
fn two_gates_by_hand() {
    let entry = nand_and_inverter().build().entry("logic", &[]);
    assert_eq!(entry.title, "/Y from /A, /B");
    assert_eq!(columns(&entry), ["/A", "/B", "/N", "/Y"]);
    // /N is low only with both high, and /Y is its inverse
    assert_eq!(rows(&entry), ["0 0 1 0", "0 1 1 0", "1 0 1 0", "1 1 0 1"]);
    assert_eq!(function(&entry, "/Y"), "/A and /B");
    assert_eq!(numbers(&figure(&entry, "Inputs").value), [2.0; 3]);
    assert_eq!(numbers(&figure(&entry, "Gates in series").value), [2.0; 3]);
    let sources = &figure(&entry, "Function of /Y").inputs;
    let names: Vec<&str> = sources.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["U1 function", "U2 function"]);
    let gates: Vec<String> = table(&entry, "Gates")
        .rows
        .iter()
        .map(|row| show(&row[2]))
        .collect();
    assert_eq!(gates, ["NAND", "inverter"]);
}

#[test]
fn it_names_its_parts_and_nets() {
    let bench = nand_and_inverter().build();
    let cx = bench.circuit();
    let entry = bench.entry("logic", &[]);
    for part in ["U1", "U2"] {
        let item = Item::Part(cx.find_part(part).unwrap());
        assert!(entry.subjects.contains(&item), "{part} is a subject");
    }
    for net in ["/A", "/B", "/N", "/Y"] {
        let item = Item::Net(cx.find_net(net).unwrap());
        assert!(entry.subjects.contains(&item), "{net} is a subject");
    }
}

#[test]
fn type_numbers_name_the_function() {
    // Rows in the order 00, 01, 10, 11
    let cases = [
        ("74LVC1G00", "1110"),
        ("SN74AHCT1G02DBVR", "1000"),
        ("74AUP1G08", "0001"),
        ("74HC1G32", "0111"),
        ("MC74VHC1G86", "0110"),
        ("CD4001BE", "1000"),
        ("HEF4011B", "1110"),
        ("4070", "0110"),
        ("4077", "1001"),
        ("74LS386", "0110"),
        ("MC74VHC1GT08", "0001"),
        ("MC74VHC1GT32", "0111"),
    ];
    for (value, want) in cases {
        let bench = gate2(Bench::new(), "U1", value, ["/A", "/B", "/Y"]).build();
        let entry = bench.entry("logic", &[]);
        let found: String = rows(&entry)
            .iter()
            .filter_map(|r| r.chars().last())
            .collect();
        assert_eq!(found, want, "{value}");
    }
}

#[test]
fn the_1g16_is_a_plain_buffer() {
    // Nexperia 74LVC1G16, table 4: low gives low, high gives high
    let bench = gate1(Bench::new(), "U1", "74LVC1G16", ["/A", "/Y"]).build();
    assert_eq!(function(&bench.entry("logic", &[]), "/Y"), "/A");
}

#[test]
fn a_description_names_the_function() {
    let bench = gate2(Bench::new(), "U1", "GATE", ["/A", "/B", "/Y"]);
    let bench = bench.field("U1", "Description", "Single 2-input Exclusive OR gate");
    let entry = bench.build().entry("logic", &[]);
    assert_eq!(function(&entry, "/Y"), "/A xor /B");
}

#[test]
fn a_latch_is_unknown_where_it_holds() {
    let bench = gate2(Bench::new(), "U1", "74LVC1G00", ["/S", "/Q2", "/Q1"]);
    let bench = gate2(bench, "U2", "74LVC1G00", ["/R", "/Q1", "/Q2"]);
    let entry = bench.build().entry("logic", &[]);
    assert_eq!(columns(&entry), ["/S", "/R", "/Q1", "/Q2"]);
    // A low input sets its own output high; with both high each output depends on the other
    let want = ["0 0 1 1", "0 1 1 0", "1 0 0 1", "1 1 unknown unknown"];
    assert_eq!(rows(&entry), want);
    for name in ["Function of /Q1", "Gates in series"] {
        assert!(reason(&figure(&entry, name).value).contains("U1.4"));
    }
}

/// Two open-drain buffers on one net
fn wired_and() -> Bench {
    let bench = gate1(Bench::new(), "U1", "74LVC1G07", ["/A", "/Y"]);
    gate1(bench, "U2", "74LVC1G07", ["/B", "/Y"])
}

#[test]
fn open_drain_outputs_on_a_pull_up_are_an_and() {
    let bench = wired_and().resistor("R1", "10k", ["+3V3", "/Y"]).build();
    let entry = bench.entry("logic", &[]);
    assert_eq!(rows(&entry), ["0 0 0", "0 1 0", "1 0 0", "1 1 1"]);
    assert_eq!(function(&entry, "/Y"), "/A and /B");
    let pull = Item::Part(bench.circuit().find_part("R1").unwrap());
    assert!(entry.subjects.contains(&pull), "the pull-up is a subject");
}

#[test]
fn open_drain_outputs_without_a_pull_float() {
    let entry = wired_and().build().entry("logic", &[]);
    assert_eq!(rows(&entry), ["0 0 0", "0 1 0", "1 0 0", "1 1 Z"]);
    assert_eq!(function(&entry, "/Y"), "0 when not (/A and /B), else Z");
}

#[test]
fn a_disabled_buffer_floats() {
    // By the name of the enable, and by its number where the pins have no names
    for name in ["~{OE}", ""] {
        let entry = tri_state(name, "/EN").build().entry("logic", &[]);
        assert_eq!(columns(&entry), ["/A", "/EN", "/Y"]);
        // Enabled by low
        assert_eq!(rows(&entry), ["0 0 0", "0 1 Z", "1 0 1", "1 1 Z"]);
        assert_eq!(function(&entry, "/Y"), "/A when not /EN, else Z");
    }
}

#[test]
fn an_input_on_a_supply_is_no_input_of_the_table() {
    let entry = tri_state("~{OE}", "GND").build().entry("logic", &[]);
    assert_eq!(rows(&entry), ["0 0", "1 1"]);
    assert_eq!(function(&entry, "/Y"), "/A");
    assert_note(&entry.notes, "GND is always 0");
    let entry = tri_state("~{OE}", "+3V3").build().entry("logic", &[]);
    assert_eq!(rows(&entry), ["0 Z", "1 Z"]);
    assert_eq!(function(&entry, "/Y"), "always Z");
}

#[test]
fn a_pull_with_nothing_against_it_sets_the_level() {
    let bench = gate2(Bench::new(), "U1", "74LVC1G08", ["/A", "/B", "/Y"]);
    let entry = bench
        .resistor("R1", "10k", ["+3V3", "/B"])
        .build()
        .entry("logic", &[]);
    assert_eq!(entry.title, "/Y from /A");
    assert_eq!(rows(&entry), ["0 0", "1 1"]);
    assert_note(&entry.notes, "R1");
}

#[test]
fn an_open_input_is_unknown_where_it_matters() {
    let bench = gate2(Bench::new(), "U1", "74LVC1G08", ["/A", "", "/Y"]);
    let entry = bench.build().entry("logic", &[]);
    // A low input decides an AND alone
    assert_eq!(rows(&entry), ["0 0", "1 unknown"]);
    assert!(reason(&figure(&entry, "Function of /Y").value).contains("U1.2"));
}

#[test]
fn a_series_resistor_passes_the_signal() {
    let bench = Bench::new()
        .part(
            "J1",
            "Connector:Conn_01x01",
            "Conn",
            &[Pin::passive("1", "Pin_1", "/IN")],
        )
        .resistor("R1", "33", ["/IN", "/IN_R"]);
    let bench = gate1(bench, "U1", "74LVC1G04", ["/IN_R", "/Y"]).build();
    let entry = bench.entry("logic", &[]);
    assert_eq!(entry.title, "/Y from /IN");
    assert_eq!(rows(&entry), ["0 1", "1 0"]);
    let resistor = Item::Part(bench.circuit().find_part("R1").unwrap());
    assert!(entry.subjects.contains(&resistor), "R1 is a subject");
}

#[test]
fn gates_with_a_common_input_only_are_circuits_of_their_own() {
    let pins = [
        Pin::input("1", "1A", "/A"),
        Pin::input("2", "1B", "/B"),
        Pin::output("7", "1Y", "/Y1"),
        Pin::input("5", "2A", "/A"),
        Pin::input("6", "2B", "/C"),
        Pin::output("3", "2Y", "/Y2"),
        Pin::power("4", "GND", "GND"),
        Pin::power("8", "VCC", "+3V3"),
    ];
    let bench = Bench::new().part("U1", "74xGxx:74LVC2G08", "74LVC2G08", &pins);
    let want = ["/Y1 from /A, /B", "/Y2 from /A, /C"];
    assert_eq!(titles(&bench.build()), want);
}

#[test]
fn outputs_against_each_other_have_no_level() {
    let bench = gate1(Bench::new(), "U1", "74LVC1G34", ["/A", "/Y"]);
    let bench = gate1(bench, "U2", "74LVC1G34", ["/B", "/Y"]);
    let entry = bench.build().entry("logic", &[]);
    assert_eq!(
        rows(&entry),
        ["0 0 0", "0 1 unknown", "1 0 unknown", "1 1 1"]
    );
    let Cell::Value { value } = &table(&entry, "Truth table").rows[1][2] else {
        panic!("a level is a value");
    };
    assert!(reason(value).contains("against each other"));
}

#[test]
fn a_configurable_gate_selects_by_its_third_input() {
    let pins = [
        Pin::input("1", "In1", "/B"),
        Pin::power("2", "GND", "GND"),
        Pin::input("3", "In0", "/A"),
        Pin::output("4", "Y", "/Y"),
        Pin::power("5", "VCC", "+3V3"),
        Pin::input("6", "In2", "/C"),
    ];
    let bench = Bench::new().part("U1", "74xGxx:74LVC1G97", "74LVC1G97", &pins);
    let entry = bench.build().entry("logic", &[]);
    assert_eq!(columns(&entry), ["/A", "/B", "/C", "/Y"]);
    // SN74LVC1G97, table 7-1: /C low gives /B, /C high gives /A
    let want = [
        "0 0 0 0", "0 0 1 0", "0 1 0 1", "0 1 1 0", "1 0 0 0", "1 0 1 1", "1 1 0 1", "1 1 1 1",
    ];
    assert_eq!(rows(&entry), want);
}

#[test]
fn many_inputs_give_the_formula_without_the_table() {
    let nets = ["/I1", "/I2", "/I3", "/I4", "/I5", "/I6", "/I7", "/I8"];
    let numbers = ["1", "2", "3", "4", "5", "6", "11", "12"];
    let mut pins: Vec<Pin> = numbers
        .iter()
        .zip(nets)
        .map(|(number, net)| Pin::input(number, "", net))
        .collect();
    pins.push(Pin::output("8", "", "/Y"));
    let bench = Bench::new().part("U1", "74xx:74HC30", "74HC30", &pins);
    let entry = bench.build().entry("logic", &[]);
    assert!(entry.table("Truth table").is_none());
    assert_note(&entry.notes, "8 inputs");
    let want = format!("not ({})", nets.join(" and "));
    assert_eq!(function(&entry, "/Y"), want);
}

/// The value says AND and the symbol says OR
fn two_types() -> Bench {
    let pins = [
        Pin::input("1", "A", "/A"),
        Pin::input("2", "B", "/B"),
        Pin::output("4", "Y", "/Y"),
    ];
    Bench::new().part("U1", "74xGxx:74LVC1G32", "74LVC1G08", &pins)
}

#[test]
fn two_types_of_one_part_are_unknown_until_the_mpn_decides() {
    let entry = two_types().build().entry("logic", &[]);
    let why = figure(&entry, "Function of /Y");
    assert!(reason(&why.value).contains("U1"));
    assert!(reason(&why.value).contains("MPN"));
    assert_eq!(rows(&entry)[3], "1 1 unknown");

    let bench = two_types().field("U1", "MPN", "SN74LVC1G08DBVR").build();
    let answer = bench.run("logic", &[]);
    assert_eq!(function(&answer.entries[0], "/Y"), "/A and /B");
    assert_note(&answer.notes, "74LVC1G32");
}

#[test]
fn pins_without_gate_numbers_give_a_note() {
    let pins = [
        Pin::input("1", "", "/A"),
        Pin::output("2", "", "/B"),
        Pin::input("3", "", "/C"),
        Pin::output("4", "", "/D"),
    ];
    let bench = Bench::new().part("U1", "74xx:74HC04", "74HC04", &pins);
    let answer = bench.build().run("logic", &[]);
    assert!(answer.entries.is_empty(), "{:?}", answer.entries);
    assert_note(&answer.notes, "U1");
}

#[test]
fn other_parts_with_like_names_are_no_gates() {
    let cases = [
        ("74xx:74HC595", "74HC595", "8-bit shift register"),
        ("74xx:74HC74", "74HC74", "Dual D flip-flop"),
        ("74xGxx:74LVC1T45", "74LVC1T45", "Single-bit transceiver"),
        (
            "Power_Management:LM74700",
            "LM74700",
            "Ideal diode controller",
        ),
        ("Driver_FET:TC4420", "TC4420", "MOSFET driver"),
        ("Driver_FET:X1", "X1", "2-input high-side and gate driver"),
        (
            "Power_Management:X2",
            "X2",
            "Switch with drain and gate clamp",
        ),
        ("Interface:X3", "X3", "Inverting line driver"),
    ];
    for (symbol, value, description) in cases {
        let pins = [Pin::input("1", "A", "/A"), Pin::output("2", "Y", "/Y")];
        let bench =
            Bench::new()
                .part("U1", symbol, value, &pins)
                .field("U1", "Description", description);
        assert_eq!(titles(&bench.build()), Vec::<String>::new(), "{value}");
    }
}

#[test]
fn an_unknown_logic_part_is_named_in_a_note() {
    let pins = [Pin::input("14", "SER", "/A"), Pin::output("15", "QA", "/Y")];
    let bench = Bench::new().part("U1", "74xx:74HC595", "74HC595", &pins);
    assert_note(&bench.build().run("logic", &[]).notes, "U1");
}

#[test]
fn a_spare_gate_is_no_circuit() {
    let bench = gate1(Bench::new(), "U1", "74LVC1G04", ["GND", ""]);
    assert!(titles(&bench.build()).is_empty());
}

#[test]
fn a_drawn_gate_in_front_of_a_boot_pin() {
    let bench = Bench::schematic("boot-1_floating_boot_pin").build();
    let answer = bench.run("logic", &[]);
    let mut entries = answer.entries.iter();
    let entry = entries
        .find(|e| e.title.starts_with("/BOOT_GATE from"))
        .expect("the AND gate gives an entry");
    assert_eq!(function(entry, "/BOOT_GATE"), "/REQUEST and /ENABLE");
}

#[test]
fn five_drawn_open_drain_buffers_share_a_net() {
    let bench = Bench::schematic("io-17_pull_window").build();
    let answer = bench.run("logic", &[]);
    assert_eq!(answer.entries.len(), 3, "{:?}", titles(&bench));
    let mut entries = answer.entries.iter();
    let entry = entries
        .find(|e| e.title.starts_with("/OUT from"))
        .expect("the buffers on /OUT give an entry");
    // High only when all five let go
    let rows = rows(entry);
    assert_eq!(rows.len(), 32);
    let high: Vec<&String> = rows.iter().filter(|r| r.ends_with('1')).collect();
    assert_eq!(high, ["1 1 1 1 1 1"]);
}

#[test]
fn a_drawn_dual_gate_with_a_spare_one() {
    let bench = Bench::schematic("lib-4_pin_types").build();
    let want = ["/OUT4 from /IN1, /IN2", "/OUT5 from /IN1, /IN2"];
    assert_eq!(titles(&bench), want);
}

/// Two buffers with R1 between them and R2 from the input of the second to `to`
fn divided(series: &str, pull: &str, to: &str) -> Entry {
    let bench = gate1(Bench::new(), "U1", "74LVC1G34", ["/A", "/M"]);
    let bench = gate1(bench, "U2", "74LVC1G34", ["/N", "/Y"]);
    let bench = bench.resistor("R1", series, ["/M", "/N"]);
    let answer = bench
        .resistor("R2", pull, ["/N", to])
        .build()
        .run("logic", &[]);
    let mut entries = answer.entries.into_iter();
    entries
        .find(|e| e.title.starts_with("/Y"))
        .expect("the second buffer gives an entry")
}

#[test]
fn a_pull_behind_a_series_resistor_divides_the_level() {
    // 1 kΩ to 3.3 V against 100 kΩ to 0 V: 3.27 V, high whatever U1 does
    assert_eq!(function(&divided("100k", "1k", "+3V3"), "/Y"), "always 1");
    assert_eq!(function(&divided("100k", "1k", "GND"), "/Y"), "always 0");
    // 1.65 V at the high level of U1 is no level
    let entry = divided("10k", "10k", "GND");
    let why = reason(&figure(&entry, "Function of /Y").value);
    assert!(why.contains("R1") && why.contains("R2"), "{why}");
    // A fifth of the pull passes the signal: a sixth of the rail is still low
    assert_eq!(function(&divided("2k", "10k", "+3V3"), "/Y"), "/A");
    assert_eq!(function(&divided("33", "10k", "GND"), "/Y"), "/A");
}

/// A solder jumper of two pins
fn jumper(bench: Bench, state: &str, nets: [&str; 2]) -> Bench {
    let pins = [
        Pin::passive("1", "A", nets[0]),
        Pin::passive("2", "B", nets[1]),
    ];
    let symbol = format!("Jumper:SolderJumper_2_{state}");
    bench.part("JP1", &symbol, &format!("SolderJumper_2_{state}"), &pins)
}

#[test]
fn an_open_jumper_joins_nothing() {
    let gate = || gate2(Bench::new(), "U1", "74LVC1G08", ["/A", "/B", "/Y"]);
    let pulled = |state: &str| {
        let bench = jumper(gate(), state, ["/B", "GND"]);
        let bench = bench.resistor("R1", "10k", ["/B", "+3V3"]);
        bench.build().entry("logic", &[])
    };
    let open = pulled("Open");
    assert_eq!(function(&open, "/Y"), "/A");
    assert_note(&open.notes, "JP1");
    assert_eq!(function(&pulled("Bridged"), "/Y"), "always 0");

    let between = |state: &str| {
        jumper(gate(), state, ["/A", "/B"])
            .build()
            .entry("logic", &[])
    };
    assert_eq!(function(&between("Open"), "/Y"), "/A and /B");
    assert_eq!(function(&between("Bridged"), "/Y"), "/A");
}

#[test]
fn a_pull_through_an_open_jumper_holds_nothing() {
    let bench = gate2(Bench::new(), "U1", "74LVC1G08", ["/A", "/B", "/Y"]);
    let bench = jumper(bench, "Open", ["/B", "/P"]);
    let bench = bench.resistor("R1", "10k", ["/P", "+3V3"]).build();
    assert_eq!(function(&bench.entry("logic", &[]), "/Y"), "/A and /B");
}

/// A supply of two pins from outside
fn supply(bench: Bench, name: &str, rail: &str) -> Bench {
    let pins = [
        Pin::passive("1", "Pin_1", rail),
        Pin::passive("2", "Pin_2", "GND"),
    ];
    bench.part(name, "Connector:Conn_01x02", "Conn", &pins)
}

/// The function of /Y with every supply on and without the one from J1
fn without_j1(bench: Bench) -> [Value; 2] {
    let bench = supply(supply(bench, "J1", "+12V"), "J2", "+3V3").build();
    let of = |cx: &Circuit| {
        let answer = run(cx, "logic", &[]);
        figure(&answer.entries[0], "Function of /Y").value.clone()
    };
    [of(&bench.circuit()), of(&bench.circuit_in("J1 absent"))]
}

#[test]
fn a_pull_to_a_rail_that_is_off_sets_no_level() {
    let bench = gate1(Bench::new(), "U1", "74LVC1G34", ["/N", "/Y"]);
    let [on, off] = without_j1(bench.resistor("R1", "10k", ["+12V", "/N"]));
    assert_eq!(on.show(), "always 1");
    assert!(reason(&off).contains("+12V"), "{off:?}");
}

#[test]
fn a_gate_without_its_supply_has_no_function() {
    let pins = [
        Pin::input("2", "A", "/A"),
        Pin::power("3", "GND", "GND"),
        Pin::output("4", "Y", "/Y"),
        Pin::power("5", "VCC", "+12V"),
    ];
    let bench = Bench::new().part("U1", "74xx:CD4050B", "CD4050B", &pins);
    let [on, off] = without_j1(bench);
    assert_eq!(on.show(), "/A");
    assert!(reason(&off).contains("no supply"), "{off:?}");
}

#[test]
fn a_gate_that_its_fixed_inputs_decide_has_that_function() {
    let bench = gate2(Bench::new(), "U1", "74LVC1G08", ["", "GND", "/Y"]);
    let entry = bench.build().entry("logic", &[]);
    assert_eq!(rows(&entry), ["0"]);
    assert_eq!(function(&entry, "/Y"), "always 0");
    // The level of a loop that an input holds goes on to the next gate
    let bench = gate2(Bench::new(), "U1", "74LVC1G00", ["GND", "/Q2", "/Q1"]);
    let bench = gate2(bench, "U2", "74LVC1G00", ["/R", "/Q1", "/Q2"]);
    let entry = bench.build().entry("logic", &[]);
    assert_eq!(rows(&entry), ["0 1 1", "1 1 0"]);
    assert_eq!(function(&entry, "/Q1"), "always 1");
}

#[test]
fn many_inputs_with_a_loop_do_not_promise_formulas() {
    let mut bench = gate2(Bench::new(), "U1", "74LVC1G02", ["/R", "/Q2", "/Q1"]);
    bench = gate2(bench, "U2", "74LVC1G02", ["/S", "/Q1", "/Q2"]);
    bench = gate2(bench, "U3", "74LVC1G08", ["/Q1", "/I3", "/N3"]);
    bench = gate2(bench, "U4", "74LVC1G08", ["/N3", "/I4", "/N4"]);
    bench = gate2(bench, "U5", "74LVC1G08", ["/N4", "/I5", "/N5"]);
    bench = gate2(bench, "U6", "74LVC1G08", ["/N5", "/I6", "/N6"]);
    bench = gate2(bench, "U7", "74LVC1G08", ["/N6", "/I7", "/Y"]);
    let entry = bench.build().entry("logic", &[]);
    assert_note(&entry.notes, "7 inputs");
    assert_note(&entry.notes, "no formula");
    let promises = entry.notes.iter().any(|n| n.contains("say the same"));
    assert!(!promises, "{:?}", entry.notes);
}
