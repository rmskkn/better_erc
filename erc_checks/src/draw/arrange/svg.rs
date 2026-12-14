//! A preview of a sheet's proposal as SVG: the page, each block's box and name, the wires routed, and a tag on each
//! pin whose net keeps its labels. It is a sketch to read, not a drawing to print.

use super::SheetPlan;
use erc_model::Pt;
use erc_model::geometry::Rect;

/// Room around the blocks past the page, so a placement larger than the page shows whole
const MARGIN: i64 = 10_000_000;
use std::fmt::Write as _;

/// The proposal of `plan` as an SVG document, in millimetres
pub fn render(plan: &SheetPlan) -> String {
    let mm = |v: i64| v as f64 / 1e6;
    let page = Rect::of(Pt::new(0, 0), Pt::new(plan.page.0, plan.page.1));
    let all = plan
        .proposal
        .at
        .iter()
        .fold(page, |a, r| a.union(r.grown(MARGIN)));
    let (w, h) = (mm(all.max.x), mm(all.max.y));
    let (pw, ph) = (mm(plan.page.0), mm(plan.page.1));
    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}mm" height="{h}mm" font-family="sans-serif">"#
    );
    let _ = writeln!(
        out,
        r##"<rect x="0" y="0" width="{pw}" height="{ph}" fill="#fff" stroke="#888" stroke-width="0.3"/>"##
    );
    let _ = writeln!(
        out,
        r##"<text x="4" y="6" font-size="3.5" fill="#333">{} ({}): {} joins by label as drawn, {} proposed ({})</text>"##,
        esc(&plan.path),
        esc(&plan.file),
        plan.joins,
        plan.proposal.joins,
        esc(&plan.proposal.start)
    );
    for (b, r) in plan.proposal.at.iter().enumerate() {
        let block = &plan.blocks[b];
        let fill = if block.fixed() { "#eef3fb" } else { "#fbf3e6" };
        let _ = writeln!(
            out,
            r##"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" fill="{fill}" stroke="#345" stroke-width="0.25"/>"##,
            mm(r.min.x),
            mm(r.min.y),
            mm(r.width()),
            mm(r.height())
        );
        let _ = writeln!(
            out,
            r##"<text x="{:.2}" y="{:.2}" font-size="2.5" fill="#123">{}</text>"##,
            mm(r.min.x),
            mm(r.min.y) - 1.0,
            esc(&block.name)
        );
    }
    for d in &plan.proposal.nets {
        for run in &d.runs {
            let points: Vec<String> = run
                .iter()
                .map(|p| format!("{:.2},{:.2}", mm(p.x), mm(p.y)))
                .collect();
            let _ = writeln!(
                out,
                r##"<polyline points="{}" fill="none" stroke="#0a7d32" stroke-width="0.25"/>"##,
                points.join(" ")
            );
        }
    }
    let _ = writeln!(out, "</svg>");
    out
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
