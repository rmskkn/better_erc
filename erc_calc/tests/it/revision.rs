//! Revision resistors (RPT-19)

use erc_calc::test_support::{Bench, Pin, close, figure, numbers, reason};
use erc_calc::{Cell, Entry, Item, Value};

/// The title of the entry of [`board`] on `/BOARD_ID`
const TITLE: &str = "/BOARD_ID from +3V3";

/// Two resistors of 1 % from 3.3 V to the ground with a tap that an MCU reads
fn board(tap: &str, upper: &str, lower: &str) -> Bench {
    Bench::new()
        .resistor("R1", upper, ["+3V3", tap])
        .resistor("R2", lower, [tap, "GND"])
        .field("R1", "Tolerance", "1%")
        .field("R2", "Tolerance", "1%")
        .part("U1", "Test:MCU", "MCU", &[Pin::input("1", "PA0", tap)])
        .volts("+3V3", 3.3)
}

fn found(entry: &Entry, name: &str) -> [f64; 3] {
    numbers(&figure(entry, name).value)
}

fn text(entry: &Entry, name: &str) -> String {
    figure(entry, name).value.show()
}

/// A column of the table of revisions
fn column<'e>(entry: &'e Entry, title: &str) -> Vec<&'e Value> {
    let table = entry.table("Revisions").expect("a table of revisions");
    let at = table.columns.iter().position(|c| c.title == title);
    let at = at.unwrap_or_else(|| panic!("no column {title}"));
    let values = table.rows.iter().map(|row| match &row[at] {
        Cell::Value { value } => value,
        Cell::Item { item } => panic!("{item:?} is no value"),
    });
    values.collect()
}

fn words(entry: &Entry, title: &str) -> Vec<String> {
    column(entry, title).iter().map(|v| v.show()).collect()
}

fn nominal(entry: &Entry, title: &str) -> Vec<f64> {
    column(entry, title).iter().map(|v| numbers(v)[1]).collect()
}

fn has_note(entry: &Entry, part: &str) -> bool {
    entry.notes.iter().any(|n| n.contains(part))
}

#[test]
fn an_empty_board_has_no_entries_and_says_why() {
    let answer = Bench::new().build().run("revision", &[]);
    assert!(answer.entries.is_empty());
    assert!(!answer.notes.is_empty());
}

#[test]
fn a_board_by_hand() {
    let bench = board("/BOARD_ID", "10k", "7.87k").build();
    let entry = bench.entry("revision", &[]);
    assert_eq!(entry.title, TITLE);
    // 7.87 / 17.87 is 0.4404, between 3/8 and 4/8: the fourth window. The ends: 7.7913 kΩ under 10.1 kΩ, and
    // 7.9487 kΩ under 9.9 kΩ.
    assert_eq!(text(&entry, "Revision"), "D");
    let shares = [7.7913 / 17.8913, 7.87 / 17.87, 7.9487 / 17.8487];
    close(found(&entry, "Share of the top voltage"), shares);
    close(found(&entry, "Voltage"), shares.map(|s| 3.3 * s));
    close(found(&entry, "Top voltage"), [3.3; 3]);
    // 0.440403 · 4096 is 1803.9
    close([found(&entry, "ADC code")[1]], [1803.0]);
    close([found(&entry, "Source impedance")[1]], [78.7e6 / 17.87e3]);
    assert!(!has_note(&entry, "revision beside"));

    let cx = bench.circuit();
    for part in ["R1", "R2", "U1"] {
        let part = Item::Part(cx.find_part(part).unwrap());
        assert!(entry.subjects.contains(&part), "{part:?}");
    }
    for net in ["/BOARD_ID", "+3V3", "GND"] {
        let net = Item::Net(cx.find_net(net).unwrap());
        assert!(entry.subjects.contains(&net), "{net:?}");
    }
}

#[test]
fn the_table_of_two_revisions_by_hand() {
    let bench = board("/BOARD_ID", "10k", "3.32k").build();
    let entry = bench.entry("revision", &[("revisions", "2")]);
    // The middles of the windows are 1/4 and 3/4 of the range: 3.333 kΩ and 30 kΩ under 10 kΩ, in E96 3.32 kΩ and
    // 30.1 kΩ
    assert_eq!(words(&entry, "Revision"), ["A (this board)", "B"]);
    let [first, second] = nominal(&entry, "Resistor")[..] else {
        panic!("two rows");
    };
    close([first, second], [3320.0, 30.1e3]);
    let shares = [3.32 / 13.32, 30.1 / 40.1];
    let [first, second] = nominal(&entry, "Voltage")[..] else {
        panic!("two rows");
    };
    close([first, second], shares.map(|s| 3.3 * s));
    assert_eq!(words(&entry, "ADC codes"), ["0 to 2047", "2048 to 4095"]);
    // The nearest end of a window: A at its lowest, 3.2868 kΩ under 10.1 kΩ, is 24.55 % above 0. B at its highest,
    // 30.401 kΩ under 9.9 kΩ, is 24.57 % below 1.
    let margins = [3.2868 / 13.3868, 9.9 / 40.301].map(|m| 100.0 * m);
    let [first, second] = nominal(&entry, "Margin")[..] else {
        panic!("two rows");
    };
    close([first, second], margins);
    close(found(&entry, "Smallest margin"), [margins[0]; 3]);

    let curve = &entry.curves[0];
    let points = &curve.lines[0].points;
    close(points[0], [3320.0, 3.3 * shares[0]]);
    close(points[points.len() - 1], [30.1e3, 3.3 * shares[1]]);
    close(curve.marks[0].at, [3320.0, 3.3 * shares[0]]);
}

#[test]
fn the_table_follows_its_inputs() {
    let bench = board("/BOARD_ID", "10k", "7.87k").build();
    let run = |inputs: &[(&str, &str)]| bench.entry("revision", inputs);

    let numeric = run(&[("names", "numeric")]);
    assert_eq!(text(&numeric, "Revision"), "4");
    assert_eq!(words(&numeric, "Revision")[7], "8");

    // 3.333 kΩ and 30 kΩ: 33 kΩ is nearer to 30 kΩ than 27 kΩ as a ratio
    let coarse = run(&[("revisions", "2"), ("series", "e12")]);
    assert_eq!(words(&coarse, "Resistor").len(), 2);
    let ohms = nominal(&coarse, "Resistor");
    close([ohms[0], ohms[1]], [3300.0, 33e3]);
    let ohms = nominal(&run(&[("revisions", "2"), ("series", "e24")]), "Resistor");
    close([ohms[0], ohms[1]], [3300.0, 30e3]);

    let ends = run(&[("revisions", "2"), ("tolerance", "5")]);
    close(
        numbers(column(&ends, "Resistor")[0]),
        [3154.0, 3320.0, 3486.0],
    );

    // 0.440403 · 1024 is 450.97; the fourth of eight windows of 128 codes
    let bits = run(&[("bits", "10")]);
    close([found(&bits, "ADC code")[1]], [450.0]);
    assert_eq!(words(&bits, "ADC codes")[3], "384 to 511");

    let top = run(&[("top", "2.5")]);
    close([found(&top, "Voltage")[1]], [2.5 * 7.87 / 17.87]);
}

#[test]
fn the_upper_resistor_can_vary() {
    let bench = board("/BOARD_ID", "30.1k", "10k").build();
    let entry = bench.entry("revision", &[("varies", "top"), ("revisions", "2")]);
    // A quarter of the range has three times the lower resistor on top, three quarters a third of it
    let ohms = nominal(&entry, "Resistor");
    close([ohms[0], ohms[1]], [30.1e3, 3320.0]);
    assert_eq!(words(&entry, "Revision"), ["A (this board)", "B"]);
    assert!(has_note(&entry, "R1 varies"));
    let points = &entry.curves[0].lines[0].points;
    assert!(points[0][0] < points[1][0] && points[0][1] > points[1][1]);

    // The open value is the one that varies
    let open = board("/BOARD_ID", "see table", "10k").build();
    let entry = open.entry("revision", &[]);
    assert!(has_note(&entry, "R1 varies"));
    let given = open.entry("revision", &[("varies", "bottom")]);
    assert!(given.tables.is_empty() && has_note(&given, "There is no table"));
}

/// Three dividers that a pin of the MCU switches on, the lower resistors without a value
#[test]
fn open_values_on_a_switched_net_give_the_table() {
    let taps = ["/RID_PRODUCT", "/RID_REV", "/RID_BOM"];
    let mut bench = Bench::new();
    for (i, tap) in taps.into_iter().enumerate() {
        let name = tap.trim_start_matches('/');
        bench = bench
            .resistor(&format!("R{}", 2 * i + 1), "100k", ["/RID_EN", tap])
            .resistor(&format!("R{}", 2 * i + 2), name, [tap, "GND"]);
    }
    let pins = [
        Pin::power("1", "VDD", "+3V3"),
        Pin::power("2", "GND", "GND"),
        Pin::io("3", "PB1", "/RID_EN"),
        Pin::io("4", "PA0", taps[0]),
        Pin::io("5", "PA1", taps[1]),
        Pin::io("6", "PA2", taps[2]),
    ];
    let bench = bench
        .part("U1", "Test:MCU", "MCU", &pins)
        .volts("+3V3", 3.3)
        .build();
    let answer = bench.run("revision", &[]);
    let mut titles: Vec<&str> = answer.entries.iter().map(|e| e.title.as_str()).collect();
    titles.sort_unstable();
    assert_eq!(
        titles,
        [
            "/RID_BOM from /RID_EN",
            "/RID_PRODUCT from /RID_EN",
            "/RID_REV from /RID_EN",
        ]
    );
    let entry = bench.entry("revision", &[("net", "RID_REV")]);
    for name in [
        "Revision",
        "Voltage",
        "Share of the top voltage",
        "ADC code",
    ] {
        let why = reason(&figure(&entry, name).value);
        assert!(why.contains("R4"), "{name}: {why}");
    }
    close(found(&entry, "Top voltage"), [3.3; 3]);
    assert!(has_note(&entry, "drives /RID_EN"), "{:?}", entry.notes);
    // The middle of the first window is 1/16: 100 kΩ / 15 is 6.667 kΩ
    let ohms = nominal(&entry, "Resistor");
    assert_eq!(ohms.len(), 8);
    close([ohms[0]], [6650.0]);
    close([nominal(&entry, "Voltage")[0]], [3.3 * 6.65 / 106.65]);
    assert!(entry.curves[0].marks.is_empty());
}

#[test]
fn a_voltage_at_the_end_of_a_window_is_said() {
    // One half of the range is where the fourth window ends and the fifth starts
    let bench = board("/BOARD_ID", "10k", "10k").build();
    let entry = bench.entry("revision", &[]);
    assert_eq!(text(&entry, "Revision"), "E");
    assert!(has_note(&entry, "revision beside E"), "{:?}", entry.notes);
}

#[test]
fn too_many_revisions_are_said() {
    let bench = board("/BOARD_ID", "10k", "7.87k").build();
    let few = bench.entry("revision", &[]);
    assert!(found(&few, "Smallest margin")[1] > 0.0);
    assert!(!has_note(&few, "leave their windows"));
    // The windows are 3.8 % wide, 1.9 % to each side. In the middle of the range, 5 % of both resistors move the share
    // by 2.5 %.
    let bench = bench_with_loose_top();
    let many = bench.entry("revision", &[("revisions", "26"), ("tolerance", "5")]);
    assert_eq!(words(&many, "Revision")[25], "Z");
    assert!(found(&many, "Smallest margin")[1] < 0.0);
    assert!(has_note(&many, "leave their windows"));
}

#[test]
fn the_revision_goes_by_the_code() {
    // A share of 0.33336 is past the first third, but its code of 12 bits is the last one of A
    let bench = board("/BOARD_ID", "19.998k", "10k").build();
    let entry = bench.entry("revision", &[("revisions", "3")]);
    assert!(found(&entry, "Share of the top voltage")[1] > 1.0 / 3.0);
    close([found(&entry, "ADC code")[1]], [1365.0]);
    assert_eq!(words(&entry, "ADC codes")[0], "0 to 1365");
    assert_eq!(text(&entry, "Revision"), "A");
    assert!(has_note(&entry, "revision beside A"));
}

#[test]
fn an_adc_with_fewer_codes_than_revisions_is_said() {
    let bench = board("/BOARD_ID", "10k", "7.87k").build();
    let entry = bench.entry("revision", &[("revisions", "26"), ("bits", "4")]);
    let codes = column(&entry, "ADC codes");
    assert_eq!(codes[0].show(), "0 to 0");
    assert!(reason(codes[2]).contains("4 bits"));
    assert_eq!(codes[25], &Value::unknown(reason(codes[2])));
    assert!(has_note(&entry, "cannot tell 26 revisions apart"));
    let fine = bench.entry("revision", &[("revisions", "26")]);
    assert!(!has_note(&fine, "revisions apart"));
}

fn bench_with_loose_top() -> erc_calc::test_support::Built {
    Bench::new()
        .resistor("R1", "10k", ["+3V3", "/HW_REV"])
        .resistor("R2", "3.32k", ["/HW_REV", "GND"])
        .field("R1", "Tolerance", "5%")
        .part(
            "U1",
            "Test:MCU",
            "MCU",
            &[Pin::input("1", "PA0", "/HW_REV")],
        )
        .volts("+3V3", 3.3)
        .build()
}

#[test]
fn parallel_resistors_and_a_series_one_to_the_pin() {
    let bench = Bench::new()
        .resistor("R1", "10k", ["+3V3", "/HW_REV"])
        .resistor("R2", "15.74k", ["/HW_REV", "GND"])
        .resistor("R3", "15.74k", ["/HW_REV", "GND"])
        .resistor("R4", "1k", ["/HW_REV", "/PIN"])
        .part("U1", "Test:MCU", "MCU", &[Pin::input("1", "PA0", "/PIN")])
        .volts("+3V3", 3.3)
        .build();
    let entry = bench.entry("revision", &[]);
    close([found(&entry, "Voltage")[1]], [3.3 * 7.87 / 17.87]);
    assert!(has_note(&entry, "R2, R3 varies"), "{:?}", entry.notes);
}

#[test]
fn look_alikes_are_none() {
    let none = |bench: Bench, what: &str| {
        let answer = bench.build().run("revision", &[]);
        assert!(answer.entries.is_empty(), "{what}: {:?}", answer.entries);
        assert_eq!(answer.notes.len(), 1, "{what}");
    };
    for net in [
        "/VIN_REV",
        "/MOTOR_REV",
        "/USB_ID",
        "/ADC",
        "/REV_DET",
        "/REV_SEL",
    ] {
        none(board(net, "10k", "7.87k"), net);
    }
    let mcu = [Pin::input("1", "PA0", "/BOARD_ID")];
    let strap = Bench::new()
        .resistor("R1", "10k", ["+3V3", "/BOARD_ID"])
        .part("U1", "Test:MCU", "MCU", &mcu);
    none(strap, "a strap with one resistor");
    let unread = Bench::new()
        .resistor("R1", "10k", ["+3V3", "/BOARD_ID"])
        .resistor("R2", "10k", ["/BOARD_ID", "GND"]);
    none(unread, "no IC reads it");
    let opamp = Bench::new()
        .resistor("R1", "10k", ["+3V3", "/BOARD_ID"])
        .resistor("R2", "10k", ["/BOARD_ID", "GND"])
        .part(
            "U1",
            "Amplifier_Operational:OPA340NA",
            "OPA340NA",
            &[Pin::input("3", "+", "/BOARD_ID")],
        );
    none(opamp, "an op-amp reads it");
    none(from_outside(), "a signal of a connector");
}

/// A wire called `REV` from a connector, divided down for the MCU
fn from_outside() -> Bench {
    Bench::new()
        .resistor("R1", "30k", ["/REV_IN", "/REV"])
        .resistor("R2", "10k", ["/REV", "GND"])
        .part(
            "J1",
            "Connector:Conn_01x02",
            "Lamp",
            &[
                Pin::passive("1", "Pin_1", "/REV_IN"),
                Pin::passive("2", "Pin_2", "GND"),
            ],
        )
        .part("U1", "Test:MCU", "MCU", &[Pin::input("1", "PA0", "/REV")])
}

#[test]
fn a_named_net_needs_no_name_of_the_kind() {
    let bench = from_outside().build();
    let entry = bench.entry("revision", &[("net", "/REV")]);
    // 1/4 is where the third of eight windows starts
    assert_eq!(text(&entry, "Revision"), "C");
    close([found(&entry, "Share of the top voltage")[1]], [0.25]);
    for name in ["Voltage", "Top voltage"] {
        let why = reason(&figure(&entry, name).value);
        assert!(why.contains("/REV_IN"), "{name}: {why}");
    }
    // Without a top voltage the curve shows the share
    close(entry.curves[0].marks[0].at, [10e3, 0.25]);
    let given = bench.entry("revision", &[("net", "/REV"), ("top", "12")]);
    close([found(&given, "Voltage")[1]], [3.0]);

    let answer = bench.run("revision", &[("net", "GND")]);
    assert!(answer.entries.is_empty());
    assert!(answer.notes[0].contains("GND"));
}

#[test]
fn the_board_id_of_a_schematic() {
    let bench = Bench::schematic("bom-16_precision_tolerance").build();
    let answer = bench.run("revision", &[]);
    let entry = answer.entries.iter().find(|e| e.title.contains("BOARD_ID"));
    let entry = entry.unwrap_or_else(|| panic!("no entry for BOARD_ID: {answer:#?}"));
    // 10 kΩ twice
    close([found(entry, "Share of the top voltage")[1]], [0.5]);
    // The regulator makes +3V3: 0.6 V at its feedback pin under 45.3 kΩ and 10 kΩ is 3.318 V
    close([found(entry, "Voltage")[1]], [0.6 * 55.3 / 10.0 / 2.0]);
}
