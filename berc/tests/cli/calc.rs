//! `berc calc` on `tests/fixtures/lookup`, which has a divider from +5V into an MCU pin. The outputs are compared with
//! goldens in `tests/fixtures/calc`; `BLESS=1 cargo test -p berc --test cli calc` rewrites them.

use super::lookup::{design, golden_in, refused, shown};

const STIFF_CAPACITORS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../test_schematics/sources/pas-17_stiff_capacitors.kicad_sch"
);

fn golden(name: &str, out: &str) {
    golden_in("calc", name, out);
}

/// The divider in each format, chosen by its name and a net
#[test]
fn a_divider_in_each_format() {
    let chosen = [
        "calc",
        &design(),
        "--only",
        "divider",
        "--net",
        "VBUS_SENSE",
    ];
    golden("divider.txt", &shown(&chosen));
    golden(
        "divider.md",
        &shown(&[&chosen[..], &["--format", "md"]].concat()),
    );
    let json = shown(&[&chosen[..], &["--format", "json"]].concat());
    golden("divider.json", &json);
    let report: serde_json::Value = serde_json::from_str(&json).expect("JSON");
    assert_eq!(report["sections"].as_array().map(Vec::len), Some(1));
}

/// The drift of the shunt has a figure. The leakages of the capacitors have none: they are one group, with what they lack
#[test]
fn circuits_without_a_known_figure_are_one_group() {
    let passive = ["calc", STIFF_CAPACITORS, "--only", "passive"];
    let with = |more: &[&str]| shown(&[&passive[..], more].concat());
    golden("unknowns.txt", &with(&[]));
    golden("unknowns.md", &with(&["--format", "md"]));
    let title = "C2 leakage";
    for closed in [&[][..], &["--format", "md"]] {
        assert!(!with(closed).contains(title), "{closed:?}");
    }
    for open in [
        &["--all"][..],
        &["--part", "C2"],
        &["--net", "+BATT"],
        &["--all", "--format", "md"],
    ] {
        assert!(with(open).contains(title), "{open:?}");
    }
    let json: serde_json::Value = serde_json::from_str(&with(&["--format", "json"])).expect("JSON");
    let section = &json["sections"][0];
    let known = section["entries"].as_array().expect("entries").iter();
    let known: Vec<_> = known.map(|e| e["has_known"].as_bool()).collect();
    assert_eq!(known, [Some(true), Some(false), Some(false), Some(false)]);
    let missing = section["missing"].as_str().expect("what is missing");
    assert!(missing.contains("+BATT"), "{missing}");
}

/// A calculation without a circuit shows with its reason
#[test]
fn all_of_them_show() {
    let text = shown(&["calc", &design()]);
    for calc in better_erc::calc::calculations() {
        assert!(text.contains(calc.title), "{} in {text}", calc.title);
    }
}

#[test]
fn the_list_names_each_with_its_inputs() {
    let text = shown(&["calc", "--list"]);
    for calc in better_erc::calc::calculations() {
        assert!(text.contains(calc.name), "{} in {text}", calc.name);
        for input in calc.inputs {
            assert!(text.contains(input.key), "{} in {text}", input.key);
        }
    }
    let json = shown(&["calc", "--list", "--format", "json"]);
    let list: serde_json::Value = serde_json::from_str(&json).expect("JSON");
    assert_eq!(
        list.as_array().map(Vec::len),
        Some(better_erc::calc::calculations().len())
    );
}

/// Names that do not exist are errors that say what exists
#[test]
fn wrong_names_are_refused() {
    let of = |more: &[&str]| refused(&[&["calc", &design()], more].concat());
    assert!(of(&["--only", "dividers"]).contains("known: divider"));
    assert!(of(&["--state", "asleep"]).contains("no power state"));
    assert!(of(&["--part", "R9999"]).contains("R9999"));
    assert!(of(&["--net", "NOT_A_NET"]).contains("NOT_A_NET"));
    assert!(of(&["--set", "top=+5V"]).contains("one calculation"));
    assert!(of(&["--only", "divider", "--set", "bottom=GND"]).contains("bottom"));
}
