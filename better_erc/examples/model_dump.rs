//! Prints what the model analyses say about a design, one tab-separated line per fact: `cargo run -p better_erc
//! --example model_dump -- DIR`. For looking at the pin model, power tree and conduction graph on a real design.

use erc_checks::Ctx;
use erc_checks::ctx::Config;
use erc_checks::project::Project;
use erc_model::BoardId;
use std::error::Error;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn Error>> {
    let path = PathBuf::from(std::env::args().nth(1).ok_or("usage: model_dump DIR")?);
    let project = Project::open(&path)?;
    let mut config = project.config(&Config::default());
    config.read_paths(&project.dir)?;
    let design = &project.imported.design;
    for bi in 0..design.boards.len() {
        let cx = Ctx::new(design, BoardId::from_index(bi), None, &config);
        dump(&cx);
    }
    Ok(())
}

fn dump(cx: &Ctx) {
    let (b, view) = (cx.board(), cx.view());
    let net = |n: erc_model::NetId| b.net(n).name.as_str();
    let line = |cells: &[&str]| println!("{}", cells.join("\t"));
    for part in view.fitted_components() {
        let p = b.part(part);
        let class = cx.classes().get(part);
        let entry = cx.part_data().get(part).map_or("-", |e| e.entry.as_str());
        let value = view.value_text(part).unwrap_or("");
        line(&["part", &p.designator, value, &class.describe(), entry]);
        if !class.is_ic() && !class.is_programmable() && cx.part_data().get(part).is_none() {
            continue;
        }
        for pin in &p.pins {
            let (i, m) = (b.pin(*pin), cx.pins().get(*pin));
            let what = m.map_or("-".into(), |m| format!("{:?}", m.what));
            line(&[
                "pin",
                &b.pin_name(*pin),
                &i.name,
                i.net.map_or("-", net),
                &format!("{:?}", cx.pins().what(*pin)),
                &format!("{:?}", cx.pins().drive(*pin)),
                &what,
            ]);
        }
    }
    for (pin, m) in &cx.mcu_pins().pins {
        line(&["mcu", &b.pin_name(*pin), &format!("{m:?}")]);
    }
    let t = cx.power_tree();
    for c in &t.converters {
        let inputs: Vec<&str> = c.inputs.iter().map(|n| net(*n)).collect();
        line(&[
            "converter",
            &b.part(c.part).designator,
            view.value_text(c.part).unwrap_or(""),
            &format!("{:?}", c.kind),
            &inputs.join(","),
            c.output.map_or("-", net),
            &c.enable.map_or("-".into(), |p| b.pin_name(p)),
            &c.feedback.map_or("-".into(), |p| b.pin_name(p)),
        ]);
    }
    for n in t.voltages.keys() {
        if let Some(v) = t.voltage(*n) {
            line(&["volts", net(*n), &format!("{:?}", v.value)]);
        }
    }
    for e in &cx.conduction().edges {
        line(&[
            "edge",
            &b.part(e.part).designator,
            &format!("{:?}", e.element),
            net(e.a),
            net(e.b),
        ]);
    }
}
