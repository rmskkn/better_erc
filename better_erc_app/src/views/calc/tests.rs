//! An entry with everything one can have: the calculations are tested in their crate, the drawing here.

use super::detail;
use super::inputs;
use super::query::{Choice as Shown, Entry, Line, Open, lines};
use crate::session::{AnswerOptions, Focus, Request, Session, SessionOptions};
use better_erc::OpenOptions;
use better_erc::calc::{
    Axis, Calculation, Cell, Choice, Curve, Figure, Given, Input, InputKind, InputSpec, Placed,
    Section, Spread, Table, Unit, Value,
};
use better_erc::model::Provenance;
use better_erc::workspace::query::{CalcItem, Named};
use better_erc::workspace::{Scope, WorkspaceOptions};
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, SnapshotResults};
use std::path::Path;
use std::time::Duration;

fn item(text: &str) -> CalcItem {
    CalcItem {
        named: Named {
            item: format!("p:b/{text}").parse().unwrap(),
            name: text.rsplit(':').next().unwrap().to_owned(),
        },
        members: Vec::new(),
    }
}

fn figure(name: &str, value: Value, inputs: Vec<Input>) -> Figure {
    Figure {
        name: name.to_owned(),
        help: format!("What {name} means"),
        value,
        inputs,
    }
}

/// An RC low-pass with its gain over the frequency
fn low_pass() -> Entry {
    let corner = 1591.5;
    let gain = |f: f64| -10.0 * (1.0 + (f / corner).powi(2)).log10();
    let x = Axis::logarithmic("Frequency", Unit::Hertz);
    let bode = Curve::new(
        "Gain over frequency",
        x,
        Axis::linear("Gain", Unit::Decibel),
    )
    .line("Nominal", (10.0, 1e6, 100), gain)
    .line("Highest", (10.0, 1e6, 100), |f| gain(f / 1.2))
    .mark("-3 dB", corner, gain(corner));
    let source = Provenance::Assumed {
        rule: "5 %, no source states the tolerance".to_owned(),
    };
    let ohms = Value::number(Spread::tolerance(1000.0, 5.0), Unit::Ohm);
    let columns = [("Part", "The part"), ("Value", "Its resistance")];
    let table = Table {
        name: "Parts".to_owned(),
        columns: Table::new("", &columns).columns,
        rows: vec![vec![
            Cell::Item { item: item("R1") },
            Cell::Value {
                value: ohms.clone(),
            },
        ]],
    };
    Placed {
        on: Some("sensor".to_owned()),
        has_known: true,
        entry: better_erc::calc::Entry {
            title: "Low-pass R1, C1".to_owned(),
            subjects: vec![item("R1"), item("net:OUT")],
            figures: vec![
                figure(
                    "Corner frequency",
                    Value::number(Spread::tolerance(corner, 20.0), Unit::Hertz),
                    vec![Input::new("R1", ohms, source)],
                ),
                figure(
                    "Load",
                    Value::unknown("No part file states the load of U1 pin 3"),
                    Vec::new(),
                ),
                figure("Swing", Value::range(0.0, 3.3, Unit::Volt), Vec::new()),
            ],
            tables: vec![table],
            curves: vec![bode],
            notes: vec!["The source drives without a resistance of its own.".to_owned()],
        },
    }
}

#[test]
fn an_entry_shows_all_it_has() {
    let mut results = SnapshotResults::new();
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        let entry = low_pass();
        let mut h = Harness::builder()
            .with_size(egui::vec2(700.0, 760.0))
            .with_theme(theme)
            .wgpu()
            .build_ui(move |ui| {
                detail::entry(ui, &Focus::default(), &entry, &mut Vec::new());
            });
        ve_theme::setup(&h.ctx);
        h.run();
        h.snapshot(format!("calc_entry_{theme:?}").to_lowercase());
        results.extend(h.take_snapshot_results());
    }
}

fn sections() -> Vec<Section<CalcItem>> {
    let section = |name: &str, entries| Section {
        name: name.to_owned(),
        title: name.to_owned(),
        summary: String::new(),
        entries,
        missing: None,
        notes: Vec::new(),
        error: None,
    };
    vec![
        section("shunt", Vec::new()),
        section("filter", vec![low_pass()]),
    ]
}

#[test]
fn the_lines_follow_the_filter_and_the_folds() {
    let sections = sections();
    let shown = |filter: &str, folded: &[&str]| {
        let choice = Shown {
            filter: filter.to_owned(),
            folded: folded.iter().map(|f| (*f).to_owned()).collect(),
            ..Shown::default()
        };
        lines(&sections, &choice)
    };
    let (none, filter) = (Line::Calculation(0), Line::Calculation(1));
    let entry = Line::Entry(1, 0);
    assert_eq!(shown("", &[]), [none, Line::Note(0), filter, entry]);
    assert_eq!(shown("", &["filter"]), [none, Line::Note(0), filter]);
    assert_eq!(shown("out", &["filter"]), [filter, entry], "by a net");
    assert_eq!(shown("R9", &[]), []);
}

/// An entry that says nothing, and the section with it
fn with_unknown() -> Vec<Section<CalcItem>> {
    let mut sections = sections();
    let mut unknown = low_pass();
    unknown.has_known = false;
    unknown.entry.title = "Low-pass FB1, C2".to_owned();
    sections[1].entries.push(unknown);
    sections[1].missing = Some("Missing: The value of FB1 does not read as one.".to_owned());
    sections
}

#[test]
fn entries_without_a_known_figure_are_a_closed_group() {
    let sections = with_unknown();
    let shown = |filter: &str, is_open: bool| {
        let choice = Shown {
            filter: filter.to_owned(),
            unknowns: is_open.then(|| "filter".to_owned()).into_iter().collect(),
            ..Shown::default()
        };
        lines(&sections, &choice)
    };
    let (known, unknown) = (Line::Entry(1, 0), Line::Entry(1, 1));
    let group = [Line::Unknowns(1), Line::Missing(1)];
    assert_eq!(shown("", false)[3..], [&[known][..], &group].concat());
    assert_eq!(
        shown("", true)[3..],
        [&[known][..], &group, &[unknown]].concat()
    );
    // The filter asks for them by name
    assert_eq!(shown("fb1", false), [Line::Calculation(1), unknown]);
}

#[test]
fn an_entry_that_is_gone_leaves_its_calculation_open() {
    let mut sections = sections();
    let open = Open::entry(&sections[1], &sections[1].entries[0]);
    assert_eq!(open.find(&sections), Some((1, Some(0))));
    sections[1].entries.clear();
    assert_eq!(open.find(&sections), Some((1, None)));
}

const DESIGN: &str = "pas-23_high_voltage_divider";

/// Takes one input of each kind; only its fields are drawn
static WITH_INPUTS: Calculation = Calculation {
    name: "made_up",
    title: "Made up",
    summary: "",
    features: &[],
    inputs: &[
        InputSpec {
            key: "net",
            title: "Net",
            help: "The net to look at.",
            kind: InputKind::Net,
        },
        InputSpec {
            key: "part",
            title: "Part",
            help: "The part to look at.",
            kind: InputKind::Part,
        },
        InputSpec {
            key: "load",
            title: "Load",
            help: "The current of the load.",
            kind: InputKind::Number {
                unit: Unit::Ampere,
                default: Some(0.1),
                min: 0.0,
                max: 10.0,
            },
        },
        InputSpec {
            key: "form",
            title: "Form",
            help: "How the load draws.",
            kind: InputKind::Choice {
                options: &[
                    Choice {
                        key: "steady",
                        title: "Steady",
                    },
                    Choice {
                        key: "pulsed",
                        title: "Pulsed",
                    },
                ],
                default: "steady",
            },
        },
    ],
    run: |_, _| unreachable!("only the fields are drawn"),
};

#[test]
fn the_selected_net_fills_the_field_of_a_net() {
    let (session, _events) = Session::new(SessionOptions {
        workspace: WorkspaceOptions {
            watch: false,
            ..WorkspaceOptions::default()
        },
        open: OpenOptions::default(),
        answers: AnswerOptions::default(),
    });
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../test_schematics/sources")
        .join(DESIGN)
        .with_extension("kicad_sch");
    session.open(path, Vec::new());
    assert!(session.workspace().wait_idle(Duration::from_secs(60)));
    let net = format!("{DESIGN}:{DESIGN}/net:%2FVSENSE1").parse().unwrap();
    session.apply([Request::Select(vec![net])]);

    let drawn = session.clone();
    let mut h = Harness::builder()
        .with_size(egui::vec2(500.0, 260.0))
        .wgpu()
        .build_ui_state(
            move |ui, (given, typed): &mut (Given, inputs::Typed)| {
                let of = (&drawn, &Scope::Workspace);
                inputs::show(ui, &WITH_INPUTS, given, typed, of);
            },
            (Given::new(), inputs::Typed::new()),
        );
    ve_theme::setup(&h.ctx);
    h.run();
    h.get_by_label("Use the selected net").click();
    h.run();
    let given = Given::from([("net".to_owned(), "/VSENSE1".to_owned())]);
    assert_eq!(h.state().0, given, "a default is not given");
    h.snapshot("calc_input_kinds");
}
