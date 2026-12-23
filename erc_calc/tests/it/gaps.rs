//! Which entries say nothing, and what they lack, merged into one line

use erc_calc::test_support::{Bench, Built, Pin, run};
use erc_calc::{Entry, Figure, Gaps, Names, Spread, Table, Unit, Value};

fn figure(value: Value) -> Figure {
    Figure::of("Voltage", "The voltage.", value, Vec::new())
}

fn with(values: impl IntoIterator<Item = Value>) -> Entry {
    let mut entry = Entry::new("entry");
    entry.figures = values.into_iter().map(figure).collect();
    entry
}

#[test]
fn an_entry_says_something_with_a_number_or_without_a_gap() {
    let number = || Value::number(Spread::exact(1.0), Unit::Volt);
    let unknown = || Value::unknown("No source.");
    let word = || Value::text("low-pass");
    assert!(with([unknown(), number()]).has_known());
    assert!(with([unknown(), Value::range(0.0, 1.0, Unit::Volt)]).has_known());
    assert!(!with([unknown()]).has_known());
    assert!(!with([word(), unknown()]).has_known());
    assert!(with([word()]).has_known(), "nothing is missing");
    assert!(with([]).has_known(), "its tables are the answer");
}

fn board() -> Built {
    let nets = ["/A", "/B"];
    let parts = 1..=9;
    let bench = parts.fold(Bench::new(), |b, n| {
        b.resistor(&format!("R{n}"), "1k", nets)
    });
    bench.build()
}

/// The line for entries with one unknown figure each
fn line(reasons: &[&str]) -> Option<String> {
    let built = board();
    let names = Names::of(&built.circuit());
    let mut gaps = Gaps::default();
    for reason in reasons {
        gaps.add(&names, &with([Value::unknown(*reason)]));
    }
    gaps.line()
}

#[test]
fn reasons_merge_over_the_names_in_them() {
    let of = |n: usize| format!("No source states the power of R{n}.");
    let some = |count: usize| {
        let all: Vec<String> = (1..=count).map(of).collect();
        line(&all.iter().map(String::as_str).collect::<Vec<_>>())
    };
    assert_eq!(some(0), None);
    let is = |count, text: &str| assert_eq!(some(count).as_deref(), Some(text));
    is(1, "Missing: No source states the power of R1.");
    is(
        3,
        "Missing most often, in 3 of 3: No source states the power of R1. The same holds for R2 and R3.",
    );
    is(
        9,
        "Missing most often, in 9 of 9: No source states the power of R1. The same holds for R2, R3, R4, R5, R6, R7 \
         and 2 others.",
    );
}

#[test]
fn the_most_common_reason_that_names_something_stands() {
    let found = line(&[
        "Nothing is known.",
        "Nothing is known.",
        "No source gives the voltage of /A.",
        "R2 has no value.",
        "R3 has no value.",
    ]);
    let wanted = "Missing most often, in 2 of 5: R2 has no value. The same holds for R3.";
    assert_eq!(found.as_deref(), Some(wanted));
    let found = line(&["Nothing is known."]);
    assert_eq!(found.as_deref(), Some("Missing: Nothing is known."));
}

/// A figure over a table only sums it up
#[test]
fn the_reasons_of_a_table_go_before_those_of_the_figures() {
    let mut entry = with([Value::unknown("Nothing is known.")]);
    assert_eq!(entry.reasons(), ["Nothing is known."]);
    let mut table = Table::new("Parts", &[("Power", "Its power.")]);
    table.row(vec![Value::unknown("R1 has no value.").into()]);
    entry.tables.push(table);
    assert_eq!(entry.reasons(), ["R1 has no value."]);
}

/// The search for supplies finds the rail, and no source knows what the part on it takes
#[test]
fn a_supply_without_data_says_what_would_give_it() {
    let built = Bench::new()
        .part(
            "J1",
            "Connector:Conn_01x02",
            "5V in",
            &[
                Pin::passive("1", "Pin_1", "+5V"),
                Pin::passive("2", "Pin_2", "GND"),
            ],
        )
        .part(
            "U1",
            "Test:MADE_UP",
            "MADE_UP",
            &[Pin::power("1", "VDD", "+5V"), Pin::power("2", "GND", "GND")],
        )
        .build();
    let cx = built.circuit();
    let names = Names::of(&cx);
    let mut gaps = Gaps::default();
    for entry in &run(&cx, "consumption", &[]).entries {
        assert!(!entry.has_known(), "{entry:?}");
        gaps.add(&names, entry);
    }
    let line = gaps.line().unwrap();
    assert!(
        line.starts_with("Missing: ") && line.contains("U1"),
        "{line}"
    );
}
