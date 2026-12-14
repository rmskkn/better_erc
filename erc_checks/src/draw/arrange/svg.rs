//! A preview of a sheet's proposal as SVG: the page with its frame and title block, each block's box and name with
//! the name of each pin's net or bus inside it, the wires and buses routed with their names, and a short wire with
//! its label for each join that stays a label. It is a sketch to redraw from, not a drawing to print.

use super::{Port, SheetPlan};
use erc_model::Pt;
use erc_model::geometry::{Dir, Rect};
use std::fmt::Write as _;

/// Room around the blocks past the page, so a placement larger than the page shows whole
const MARGIN: i64 = 10_000_000;
/// Text heights, in millimetres: the heading, a block's name, a pin's or a wire's name
const HEADING: f64 = 3.5;
const NAME: f64 = 2.5;
const SMALL: f64 = 1.27;
/// How far a name sits from its pin or wire, in millimetres
const OFFSET: f64 = 0.6;

fn mm(v: i64) -> f64 {
    v as f64 / 1e6
}

/// The proposal of `plan` as an SVG document, in millimetres
pub fn render(plan: &SheetPlan) -> String {
    let p = &plan.proposal;
    let page = Rect::of(Pt::new(0, 0), Pt::new(plan.page.0, plan.page.1));
    let all = p.at.iter().fold(page, |a, r| a.union(r.grown(MARGIN)));
    let (w, h) = (mm(all.max.x), mm(all.max.y));
    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}mm" height="{h}mm" font-family="sans-serif">"#
    );
    rect(&mut out, page, "#fff", "#888", 0.3, "");
    rect(
        &mut out,
        p.frame,
        "none",
        "#aaa",
        0.2,
        r#" stroke-dasharray="2 1""#,
    );
    rect(&mut out, p.title_block, "#f2f2f2", "#aaa", 0.2, "");
    heading(&mut out, plan);
    blocks(&mut out, plan);
    for b in &p.buses {
        let name = &plan.bundles[b.bundle].name;
        for run in b.runs.iter().chain(&b.spines) {
            line(&mut out, run, "#1f5fbf", 0.6);
        }
        for e in &b.entries {
            line(&mut out, e, "#1f5fbf", 0.2);
        }
        if let Some(run) = b.runs.first() {
            wire_name(&mut out, run, name, "#1f5fbf");
        }
    }
    for d in &p.nets {
        let name = &plan.nets[d.net].name;
        for run in &d.runs {
            line(&mut out, run, "#0a7d32", 0.25);
            wire_name(&mut out, run, name, "#0a7d32");
        }
    }
    labels(&mut out, plan);
    let _ = writeln!(out, "</svg>");
    out
}

/// The sheet, its joins, and the frame the proposal needs when it does not fit, at the frame's top left
fn heading(out: &mut String, plan: &SheetPlan) {
    let p = &plan.proposal;
    let fit = if p.fits {
        String::new()
    } else {
        format!(
            "; does not fit the frame: needs {:.0} x {:.0} mm, the frame is {:.0} x {:.0} mm",
            mm(p.needs.0),
            mm(p.needs.1),
            mm(p.frame.width()),
            mm(p.frame.height())
        )
    };
    text(
        out,
        (mm(p.frame.min.x) + 2.0, mm(p.frame.min.y) + 5.0),
        HEADING,
        "#333",
        "start",
        &format!(
            "{} ({}): {} joins by label as drawn, {} proposed ({}){fit}",
            plan.path, plan.file, plan.joins, p.joins, p.start
        ),
    );
}

/// Each block's box and name, and inside it the name each pin carries, against the pin
fn blocks(out: &mut String, plan: &SheetPlan) {
    let p = &plan.proposal;
    for (b, r) in p.at.iter().enumerate() {
        let block = &plan.blocks[b];
        let fill = if block.fixed() { "#eef3fb" } else { "#fbf3e6" };
        rect(out, *r, fill, "#345", 0.25, "");
        text(
            out,
            (mm(r.min.x), mm(r.min.y) - 1.0),
            NAME,
            "#123",
            "start",
            &block.name,
        );
    }
    for t in &p.tags {
        let (x, y) = (mm(t.at.x), mm(t.at.y));
        let (at, anchor) = match t.side {
            Dir::Left => ((x + OFFSET, y + SMALL / 3.0), "start"),
            Dir::Right => ((x - OFFSET, y + SMALL / 3.0), "end"),
            Dir::Up => ((x, y + SMALL + OFFSET), "middle"),
            Dir::Down => ((x, y - OFFSET), "middle"),
        };
        text(out, at, SMALL, "#456", anchor, &port_name(plan, t.port));
    }
}

/// Each join left to a label: a short wire from its pin, with the label's name past its end
fn labels(out: &mut String, plan: &SheetPlan) {
    for l in &plan.proposal.labels {
        line(out, &[l.pin, l.at], "#b35c00", 0.25);
        let (x, y) = (mm(l.at.x), mm(l.at.y));
        let (at, anchor) = match l.side {
            Dir::Left => ((x - OFFSET, y + SMALL / 3.0), "end"),
            Dir::Right => ((x + OFFSET, y + SMALL / 3.0), "start"),
            Dir::Up => ((x, y - OFFSET), "middle"),
            Dir::Down => ((x, y + SMALL + OFFSET), "middle"),
        };
        text(out, at, SMALL, "#b35c00", anchor, &plan.nets[l.net].name);
    }
}

/// The name a pin carries: its net's, or its bus's
fn port_name(plan: &SheetPlan, p: Port) -> String {
    match p {
        Port::Net(i) => plan.nets[i].name.clone(),
        Port::Bus(k) => plan.bundles[k].name.clone(),
    }
}

/// A wire's or a bus's name over the longest piece of its run
fn wire_name(out: &mut String, run: &[Pt], name: &str, colour: &str) {
    let Some(piece) = run
        .windows(2)
        .max_by_key(|s| (s[0].x - s[1].x).abs() + (s[0].y - s[1].y).abs())
    else {
        return;
    };
    let (a, b) = (piece[0], piece[1]);
    let mid = (mm(a.x + b.x) / 2.0, mm(a.y + b.y) / 2.0);
    if a.y == b.y {
        text(out, (mid.0, mid.1 - OFFSET), SMALL, colour, "middle", name);
    } else {
        let (x, y) = (mid.0 - OFFSET, mid.1);
        let _ = writeln!(
            out,
            r#"<text x="{x:.2}" y="{y:.2}" font-size="{SMALL}" fill="{colour}" text-anchor="middle" transform="rotate(-90 {x:.2} {y:.2})">{}</text>"#,
            esc(name)
        );
    }
}

fn rect(out: &mut String, r: Rect, fill: &str, stroke: &str, width: f64, extra: &str) {
    let _ = writeln!(
        out,
        r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" fill="{fill}" stroke="{stroke}" stroke-width="{width}"{extra}/>"#,
        mm(r.min.x),
        mm(r.min.y),
        mm(r.width()),
        mm(r.height())
    );
}

fn line(out: &mut String, run: &[Pt], colour: &str, width: f64) {
    let points: Vec<String> = run
        .iter()
        .map(|p| format!("{:.2},{:.2}", mm(p.x), mm(p.y)))
        .collect();
    let _ = writeln!(
        out,
        r#"<polyline points="{}" fill="none" stroke="{colour}" stroke-width="{width}"/>"#,
        points.join(" ")
    );
}

fn text(out: &mut String, at: (f64, f64), size: f64, colour: &str, anchor: &str, s: &str) {
    let _ = writeln!(
        out,
        r#"<text x="{:.2}" y="{:.2}" font-size="{size}" fill="{colour}" text-anchor="{anchor}">{}</text>"#,
        at.0,
        at.1,
        esc(s)
    );
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
