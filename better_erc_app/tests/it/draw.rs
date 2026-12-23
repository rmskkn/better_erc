//! The parts the views draw with, on data made up here.

use better_erc::workspace::query::{Named, Supply};
use better_erc::workspace::{ItemRef, LoadState, ProjectInfo, ProjectName, Scope};
use better_erc_app::draw;
use better_erc_app::session::{Focus, Reply, Request};
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, SnapshotResults};
use std::sync::Arc;

fn item(text: &str) -> ItemRef {
    text.parse().unwrap()
}

fn named(text: &str, name: &str) -> Named {
    Named {
        item: item(text),
        name: name.to_owned(),
    }
}

fn project(state: LoadState, generation: Option<u64>) -> ProjectInfo {
    ProjectInfo {
        name: ProjectName::new("sensor").unwrap(),
        path: "/designs/sensor.kicad_sch".into(),
        state,
        error: None,
        generation,
        power_state: None,
    }
}

fn reply(value: Option<u32>, pending: bool) -> Reply<u32> {
    Reply {
        value: value.map(Arc::new),
        pending,
        error: None,
    }
}

/// What [`draw::content`] draws of a reply, as a harness that collects the requests
fn content(projects: Vec<ProjectInfo>, reply: Reply<u32>) -> Harness<'static, Vec<Request>> {
    let mut h = Harness::new_ui_state(
        move |ui, out: &mut Vec<Request>| {
            let about = (projects.as_slice(), &Scope::Workspace);
            draw::content(ui, about, ("nets", &reply), out, |ui, rows, _| {
                ui.label(format!("{rows} rows"));
            });
        },
        Vec::new(),
    );
    h.run_steps(3);
    h
}

#[test]
fn nothing_open_offers_to_open() {
    let mut h = content(Vec::new(), reply(None, false));
    h.get_by_label("No project is open");
    h.get_by_label("Open…").click();
    h.run_steps(2);
    assert_eq!(*h.state(), [Request::OpenFiles]);
}

#[test]
fn a_load_is_no_empty_list() {
    let h = content(vec![project(LoadState::Loading, None)], reply(None, false));
    assert!(h.query_by_label("0 rows").is_none());
    h.get_by_label_contains("Loading the nets");
}

#[test]
fn a_failed_load_offers_a_reload() {
    let failed = project(LoadState::Failed, None);
    let name = failed.name.clone();
    let mut h = content(vec![failed], reply(None, false));
    h.get_by_label("sensor did not load");
    h.get_by_label("Reload").click();
    h.run_steps(2);
    assert_eq!(*h.state(), [Request::Reload(name)]);
}

#[test]
fn the_last_good_rows_stay() {
    let h = content(
        vec![project(LoadState::Failed, Some(3))],
        reply(Some(7), false),
    );
    h.get_by_label("7 rows");
    h.get_by_label_contains("shown as it last loaded");
    let h = content(
        vec![project(LoadState::Loading, Some(3))],
        reply(Some(7), true),
    );
    h.get_by_label("7 rows");
}

#[test]
fn a_name_selects_all_its_members_and_lights_them() {
    let members = [item("sensor:main/net:SDA"), item("sensor:io@A/net:SDA")];
    let net = named("sensor:main/net:SDA", "SDA = io@A/SDA");
    let drawn = members.to_vec();
    let mut h = Harness::new_ui_state(
        move |ui, out: &mut Vec<Request>| {
            draw::name(ui, &Focus::default(), &net, &drawn, out);
        },
        Vec::new(),
    );
    h.run();
    h.get_by_label("SDA = io@A/SDA").click();
    h.run();
    assert!(h.state().contains(&Request::Select(members.to_vec())));
    assert!(h.state().contains(&Request::Hover(members.to_vec())));
}

#[test]
fn the_parts_look_right() {
    let mut results = SnapshotResults::new();
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        let mut h = Harness::builder()
            .with_size(egui::vec2(330.0, 170.0))
            .with_theme(theme)
            .wgpu()
            .build_ui(parts);
        ve_theme::setup(&h.ctx);
        h.run();
        h.snapshot(format!("draw_parts_{theme:?}").to_lowercase());
        results.extend(h.take_snapshot_results());
    }
}

fn parts(ui: &mut egui::Ui) {
    let why = || "J1 is absent".to_owned();
    let off = Supply::Off {
        reason: why(),
        causes: Vec::new(),
    };
    let unknown = Supply::Unknown {
        reason: why(),
        causes: Vec::new(),
    };
    let focus = Focus {
        selection: Arc::new([item("p:b/net:VBUS")].into()),
        hover: Arc::new([item("p:b/net:+3V3")].into()),
        ..Focus::default()
    };
    let rows = [
        ("+3V3", Some(3.3), Some(&Supply::On)),
        ("VBUS", Some(12.75), Some(&off)),
        ("VOUT", None, Some(&unknown)),
        ("SDA", None, None),
    ];
    let mut out = Vec::new();
    egui::Grid::new("parts").show(ui, |ui| {
        for (name, volts, supply) in rows {
            let net = named(&format!("p:b/net:{name}"), name);
            draw::name(ui, &focus, &net, &[], &mut out);
            draw::volts(ui, name, volts, "Not stated");
            draw::supply(ui, supply);
            let class = (name == "VBUS").then_some("Power");
            draw::text_or_dash(ui, class, "No net class");
            ui.end_row();
        }
    });
}
