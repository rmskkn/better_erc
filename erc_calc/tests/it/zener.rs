//! Zeners across dividers (RPT-8)

use erc_calc::test_support::{Bench, Pin, close, figure, numbers, reason};
use erc_calc::{Entry, Item};

/// The diode of the tests: 1 µA at 2 V and 1 mA at 5 V, a decade of current for each volt between them
const DIODE: &[(&str, &str)] = &[
    ("zener", "5"),
    ("test_current", "1m"),
    ("leakage", "1u"),
    ("leakage_volts", "2"),
];

fn found(entry: &Entry, name: &str) -> [f64; 3] {
    numbers(&figure(entry, name).value)
}

/// Two equal resistors from `/IN` with a tap that an MCU reads
fn divider(ohms: &str, tolerance: &str) -> Bench {
    Bench::new()
        .resistor("R1", ohms, ["/IN", "/ADC"])
        .resistor("R2", ohms, ["/ADC", "GND"])
        .field("R1", "Tolerance", tolerance)
        .field("R2", "Tolerance", tolerance)
        .part("U1", "Test:MCU", "MCU", &[Pin::input("1", "PA0", "/ADC")])
}

/// Adds a zener with its cathode and its anode on these nets
fn zener(bench: Bench, designator: &str, value: &str, [cathode, anode]: [&str; 2]) -> Bench {
    let pins = [
        Pin::passive("1", "K", cathode),
        Pin::passive("2", "A", anode),
    ];
    bench.part(designator, "Device:D_Zener", value, &pins)
}

/// [`DIODE`] with some inputs added
fn with<'a>(more: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    DIODE.iter().chain(more).copied().collect()
}

#[test]
fn an_empty_board_has_no_entries_and_says_why() {
    let answer = Bench::new().build().run("zener", &[]);
    assert!(answer.entries.is_empty());
    assert!(!answer.notes.is_empty());
}

#[test]
fn leakage_shifts_a_divider_by_hand() {
    let bench = zener(divider("1M", "1%"), "D1", "BENCH", ["/ADC", "GND"]).build();
    let entry = bench.entry("zener", &with(&[("top", "4")]));
    assert_eq!(entry.title, "D1 across /ADC");
    // Below 2 V the diode is 0.5 µA/V. The tap is at 4 V · R2 / (R1 + R2 + R1 · R2 · 0.5 µA/V), which is 4 V / 2.5 with
    // 1 MΩ twice. The ends: 0.99 MΩ under 1.01 MΩ, and the other way round.
    let sum = 2.0 + 1.01 * 0.99 * 0.5;
    let (low, high) = (4.0 * 0.99 / sum, 4.0 * 1.01 / sum);
    close(found(&entry, "Voltage with the diode"), [low, 1.6, high]);
    close(
        found(&entry, "Voltage without the diode"),
        [1.98, 2.0, 2.02],
    );
    close([found(&entry, "Shift")[1]], [-0.4]);
    close([found(&entry, "Shift in percent")[1]], [-20.0]);
    // A datasheet states the most that the diode leaks
    assert!(entry.notes.iter().any(|n| n.contains("worst diode")));
    // 0.4 V across 500 kΩ
    close([found(&entry, "Diode current")[1]], [0.8e-6]);
    close([found(&entry, "Source impedance")[1]], [500e3]);
    // 2 V at the diode, with 0.99 MΩ over 1.01 MΩ
    let safe = 2.0 / (1.01 / 2.0);
    close(
        found(&entry, "Highest top voltage, leakage only"),
        [safe; 3],
    );
}

#[test]
fn above_the_knee_the_diode_holds_the_tap() {
    let bench = zener(divider("20k", "0%"), "D1", "BENCH", ["/ADC", "GND"]).build();
    // 5 V at the diode takes 1 mA, 10 V across the 10 kΩ of the source: 15 V at the tap without it, 30 V on top
    let entry = bench.entry("zener", &with(&[("top", "30")]));
    close(found(&entry, "Voltage with the diode"), [5.0; 3]);
    close(found(&entry, "Shift"), [-10.0; 3]);
    close(found(&entry, "Diode current"), [1e-3; 3]);
    close(found(&entry, "Top voltage at the zener voltage"), [30.0; 3]);

    let entry = bench.entry("zener", &with(&[("top", "40")]));
    assert!(entry.notes.iter().any(|n| n.contains("no longer follows")));

    // 3 V takes 10 µA, 0.1 V across 10 kΩ: 3.1 V at the tap without it
    let entry = bench.entry("zener", &with(&[("top", "6.2")]));
    close(found(&entry, "Shift"), [-0.1; 3]);
    assert!(!entry.notes.iter().any(|n| n.contains("no longer follows")));
}

#[test]
fn the_curves_show_the_shift_over_the_top_voltage() {
    let bench = zener(divider("20k", "0%"), "D1", "BENCH", ["/ADC", "GND"]).build();
    let entry = bench.entry("zener", &with(&[("top", "6.2")]));
    let names: Vec<&str> = entry.curves.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Shift", "Voltage"]);
    let shift = &entry.curves[0];
    // The zener voltage is given as an exact number, so there is one line. It goes to 1.25 · 30 V.
    assert_eq!(shift.lines.len(), 1);
    let points = &shift.lines[0].points;
    assert_eq!(points.len(), 151);
    close(points[0], [0.0, 0.0]);
    close([points[150][0]], [37.5]);
    // Point 120 is at 30 V
    close(points[120], [30.0, -10.0]);
    assert!(points.windows(2).all(|p| p[1][1] <= p[0][1]));
    close(shift.marks[0].at, [6.2, -0.1]);
}

/// The zener voltage of the diode with the MPN `BENCH-Z`, and the standoff voltage of `BENCH-TVS`
const DATA: &str = r#"
[docs]
TEST = "Made up for this test"

[[part]]
name = "BENCH-Z"
match = ["BENCH-Z"]

[part.figures]
zener_voltage = { min = 4.8, typ = 5.1, max = 5.4, doc = "TEST p. 1" }

[[part]]
name = "BENCH-TVS"
match = ["BENCH-TVS"]

[part.figures]
standoff = { max = 5.0, doc = "TEST p. 2" }
"#;

#[test]
fn part_data_gives_the_zener_voltage() {
    let bench = zener(divider("10k", "1%"), "D1", "BENCH-Z", ["/ADC", "GND"])
        .field("D1", "MPN", "BENCH-Z")
        .part_file("bench.toml", DATA)
        .build();
    let entry = bench.entry("zener", &[]);
    close(found(&entry, "Zener voltage"), [4.8, 5.1, 5.4]);
    // (Vz + 5 mA · R1 ∥ R2) / ratio is Vz · (1 + R1 / R2) + 5 mA · R1: 10.2 V + 50 V. The ends: the lowest zener
    // voltage with 9.9 kΩ over 10.1 kΩ, and the highest with 10.1 kΩ over 9.9 kΩ.
    let low = 4.8 * (1.0 + 9.9 / 10.1) + 49.5;
    let high = 5.4 * (1.0 + 10.1 / 9.9) + 50.5;
    let turn_on = figure(&entry, "Top voltage at the zener voltage");
    close(numbers(&turn_on.value), [low, 60.2, high]);
    let assumed = turn_on.inputs.iter().find(|i| i.name == "D1 test current");
    assert!(assumed.is_some());
    assert_eq!(entry.curves[0].lines.len(), 3);
}

#[test]
fn what_no_source_states_is_unknown_with_the_reason() {
    let bench = zener(divider("10k", "1%"), "D1", "BENCH", ["/ADC", "GND"]).build();
    let entry = bench.entry("zener", &[("top", "12")]);
    let why = |name: &str| reason(&figure(&entry, name).value).to_owned();
    assert!(why("Zener voltage").contains("zener voltage of D1"));
    let shift = why("Shift");
    assert!(
        shift.contains("D1") && shift.contains("`leakage`"),
        "{shift}"
    );
    assert!(why("Highest top voltage, leakage only").contains("`leakage_volts`"));
    assert!(entry.curves.is_empty());

    // Without a voltage on the net on top the diode is still known
    let entry = bench.entry("zener", DIODE);
    assert!(reason(&figure(&entry, "Shift").value).contains("/IN"));
    assert_eq!(entry.curves.len(), 2);
    assert!(entry.curves[0].marks.is_empty());
}

#[test]
fn without_the_leakage_the_curves_are_of_an_ideal_diode() {
    let bench = zener(divider("10k", "0%"), "D1", "5V", ["/ADC", "GND"]).build();
    let entry = bench.entry("zener", &[("top", "80"), ("test_current", "1m")]);
    // The value of a zener counts, with the 5 % assumed where no source states a tolerance
    close(found(&entry, "Zener voltage"), [4.75, 5.0, 5.25]);
    // 40 V at the tap without the diode, 5 V with it
    close(entry.curves[0].marks[0].at, [80.0, -35.0]);
    assert!(entry.notes.iter().any(|n| n.contains("ideal diode")));
}

#[test]
fn inputs_that_contradict_each_other_give_no_shift() {
    let bench = zener(divider("10k", "1%"), "D1", "BENCH", ["/ADC", "GND"]).build();
    let shift = |inputs: &[(&str, &str)]| {
        let entry = bench.entry("zener", inputs);
        reason(&figure(&entry, "Shift").value).to_owned()
    };
    let volts = [
        ("top", "5"),
        ("zener", "3"),
        ("leakage", "1u"),
        ("leakage_volts", "4"),
    ];
    assert!(shift(&volts).contains("leakage_volts"));
    let amps = [
        ("top", "5"),
        ("zener", "5"),
        ("leakage", "2m"),
        ("leakage_volts", "2"),
        ("test_current", "1m"),
    ];
    assert!(shift(&amps).contains("test_current"));
}

#[test]
fn a_tvs_leaks_up_to_its_standoff_voltage() {
    let pins = [
        Pin::passive("1", "A1", "GND"),
        Pin::passive("2", "A2", "/ADC"),
    ];
    let bench = divider("10k", "0%")
        .part("D1", "Device:D_TVS", "BENCH-TVS", &pins)
        .field("D1", "MPN", "BENCH-TVS")
        .part_file("bench.toml", DATA)
        .build();
    let entry = bench.entry("zener", &[("top", "4"), ("leakage", "1u"), ("zener", "6")]);
    // 5 V at half of the top voltage
    close(
        found(&entry, "Highest top voltage, leakage only"),
        [10.0; 3],
    );
    // 1 µA at 5 V is 0.2 µA/V: 4 V · 10 / (20 + 10 · 10 · 0.2e-3)
    close(found(&entry, "Voltage with the diode"), [40.0 / 20.02; 3]);
}

#[test]
fn a_series_resistor_to_the_pin_adds_to_the_source() {
    let bench = Bench::new()
        .resistor("R1", "20k", ["+40V", "/TAP"])
        .resistor("R2", "20k", ["/TAP", "GND"])
        .resistor("R3", "5k", ["/TAP", "/ADC"])
        .part("U1", "Test:MCU", "MCU", &[Pin::input("1", "PA0", "/ADC")])
        .volts("+40V", 40.0);
    let mut bench = zener(bench, "D1", "BENCH", ["/ADC", "GND"]);
    for part in ["R1", "R2", "R3"] {
        bench = bench.field(part, "Tolerance", "0%");
    }
    let bench = bench.build();
    let entry = bench.entry("zener", DIODE);
    assert_eq!(entry.title, "D1 across /ADC");
    // 1 mA through 10 kΩ and 5 kΩ is 15 V: 20 V without the diode, 5 V with it
    close(found(&entry, "Source impedance"), [15e3; 3]);
    close(found(&entry, "Voltage without the diode"), [20.0; 3]);
    close(found(&entry, "Voltage with the diode"), [5.0; 3]);
    let cx = bench.circuit();
    for part in ["D1", "R1", "R2", "R3", "U1"] {
        let part = Item::Part(cx.find_part(part).unwrap());
        assert!(entry.subjects.contains(&part), "{part:?}");
    }
    for net in ["/ADC", "/TAP", "+40V", "GND"] {
        let net = Item::Net(cx.find_net(net).unwrap());
        assert!(entry.subjects.contains(&net), "{net:?}");
    }
}

#[test]
fn two_diodes_are_two_entries_that_name_each_other() {
    let bench = zener(divider("10k", "1%"), "D1", "BENCH", ["/ADC", "GND"]);
    let bench = zener(bench, "D2", "BENCH", ["/ADC", "GND"]).build();
    let answer = bench.run("zener", DIODE);
    let titles: Vec<&str> = answer.entries.iter().map(|e| e.title.as_str()).collect();
    assert_eq!(titles, ["D1 across /ADC", "D2 across /ADC"]);
    assert!(answer.entries[0].notes.iter().any(|n| n.contains("D2")));

    let only = bench.entry("zener", &with(&[("part", "D2")]));
    assert_eq!(only.title, "D2 across /ADC");
}

/// A zener on the divider of [`divider`], with the feedback pin of a regulator on a net
fn regulated(feedback: &str) -> Bench {
    let bench = Bench::new()
        .resistor("R1", "100k", ["+5V", "/ADC"])
        .resistor("R2", "100k", ["/ADC", "GND"])
        .part(
            "U1",
            "Regulator_Switching:Buck",
            "BUCK",
            &[Pin::input("1", "FB", feedback)],
        );
    zener(bench, "D1", "5V1", ["/ADC", "GND"])
}

#[test]
fn circuits_that_look_alike_give_no_entry() {
    let clean = || divider("10k", "1%");
    let alike = [
        (
            "across the top",
            zener(clean(), "D1", "5V1", ["/IN", "GND"]),
        ),
        ("to a rail", zener(clean(), "D1", "5V1", ["+3V3", "/ADC"])),
        ("reversed", zener(clean(), "D1", "5V1", ["GND", "/ADC"])),
        ("the output divider of a regulator", regulated("/ADC")),
        (
            "a feedback pin behind a series resistor",
            regulated("/FB").resistor("R3", "1k", ["/ADC", "/FB"]),
        ),
        (
            "a plain diode",
            clean().part(
                "D1",
                "Device:D",
                "1N4148",
                &[
                    Pin::passive("1", "K", "/ADC"),
                    Pin::passive("2", "A", "GND"),
                ],
            ),
        ),
        (
            "a series resistor and no divider",
            zener(
                Bench::new().resistor("R1", "1k", ["/IN", "/ADC"]).part(
                    "U1",
                    "Test:MCU",
                    "MCU",
                    &[Pin::input("1", "PA0", "/ADC")],
                ),
                "D1",
                "5V1",
                ["/ADC", "GND"],
            ),
        ),
    ];
    for (what, bench) in alike {
        let answer = bench.build().run("zener", &[]);
        assert!(answer.entries.is_empty(), "{what}: {answer:#?}");
        assert!(!answer.notes.is_empty(), "{what}");
    }
}
