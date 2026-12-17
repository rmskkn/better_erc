//! A net as drawn: crops of the sheets it is on, from the drawing itself, each under its sheet's name.
//!
//! The pieces are the parts of the net's report (its pins, the passives of its tree, the pins behind them), the
//! labels of the net and of the signal nets behind the passives, and the wires that join them. A crop covers pieces
//! that lie close together, with a margin, so a sheet where the net is drawn in two places gives two crops. A part
//! with many pins counts only by the pins on the drawn nets, so a large IC does not stretch a crop to the whole
//! sheet; whatever else of the sheet falls inside a crop is drawn too, in grey, so the pieces keep their place. The
//! net's own wires, labels and pins are in orange, those of the nets behind its passives in blue.

use super::{FarNet, NetPower, NetReport};
use erc_model::geometry::{
    Dir, DrawnLabel, DrawnSymbol, DrawnWire, HAlign, Rect, Shape, SheetGeometry, Text, VAlign,
};
use erc_model::{Board, LabelKind, NetId, PartId, Pt, SheetId, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// Room around the pieces of a crop, nm
const MARGIN: i64 = 5_080_000;
/// Pieces this close or closer share a crop, nm
const NEAR: i64 = 25_400_000;
/// A part with at most this many pins counts whole, body and fields; a larger one by its pins on the net
const SMALL_PART: usize = 4;
/// The heading above a crop, its text, and the gap below a crop, mm
const HEADING: f64 = 5.0;
const HEADING_TEXT: f64 = 2.5;
const GAP: f64 = 5.0;

const NET: &str = "#d4380d";
const BEHIND: &str = "#1f5fbf";
const PIECE: &str = "#84001e";
const PIECE_TEXT: &str = "#006464";
const CONTEXT: &str = "#b8b8b8";

fn mm(v: i64) -> f64 {
    v as f64 / 1e6
}

/// Text for XML
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// How a net is drawn
#[derive(Clone, Copy, PartialEq, Eq)]
enum Drawn {
    /// The net asked about: its labels and wires
    Own,
    /// A signal behind a passive: its labels and wires
    Behind,
    /// A rail behind a passive: only the wires at the pins of the pieces, its labels being all over the board
    Rail,
}

impl Drawn {
    fn colour(self) -> &'static str {
        if self == Drawn::Own { NET } else { BEHIND }
    }
}

/// What is drawn of a net: the parts, the net, and the nets behind its passives
struct Pieces {
    parts: BTreeSet<PartId>,
    nets: BTreeMap<NetId, Drawn>,
}

impl Pieces {
    fn of(b: &Board, report: &NetReport, net: NetId) -> Pieces {
        let mut p = Pieces {
            parts: BTreeSet::new(),
            nets: BTreeMap::from([(net, Drawn::Own)]),
        };
        let mut part = |r: &str| {
            if let Some(id) = b.part_by_designator(r) {
                p.parts.insert(id);
            }
        };
        for pin in &report.pins {
            part(&pin.reference);
        }
        for branch in &report.tree {
            part(&branch.part);
        }
        let mut stack: Vec<&FarNet> = report.tree.iter().map(|br| &br.far).collect();
        let mut behind = Vec::new();
        while let Some(far) = stack.pop() {
            for e in &far.ends {
                part(&e.reference);
            }
            for branch in &far.branches {
                part(&branch.part);
                stack.push(&branch.far);
            }
            let drawn = match far.power {
                NetPower::Signal => Drawn::Behind,
                NetPower::Rail { .. } => Drawn::Rail,
                NetPower::Ground => continue,
            };
            if let Some(n) = &far.net {
                behind.push((n.clone(), drawn));
            }
        }
        for (n, drawn) in behind {
            if let Some(id) = b.net_by_name(&n) {
                p.nets.entry(id).or_insert(drawn);
            }
        }
        p
    }
}

/// The pieces of one sheet, found in its geometry
#[derive(Clone)]
struct OnSheet<'g> {
    title: String,
    geometry: &'g SheetGeometry,
    /// The pieces' symbols by uuid, with the pins of theirs on a drawn net
    symbols: BTreeMap<String, BTreeMap<String, Drawn>>,
    wires: BTreeMap<usize, Drawn>,
    labels: BTreeMap<usize, Drawn>,
    sheet_pins: BTreeMap<(usize, usize), Drawn>,
}

/// The excerpt of the net of `report` as an SVG document in millimetres; `None` when the design has no drawing
pub(super) fn render(b: &Board, report: &NetReport, net: NetId) -> Option<String> {
    let geometry = b.geometry.as_ref()?;
    let pieces = Pieces::of(b, report, net);
    let mut sheets: Vec<SheetId> = (0..b.sheets.len()).map(SheetId::from_index).collect();
    sheets.sort_by(|x, y| natural_cmp(&b.sheet_path(*x), &b.sheet_path(*y)));
    let crops: Vec<(OnSheet, Rect)> = sheets
        .into_iter()
        .filter_map(|s| {
            let g = geometry.sheets.iter().find(|g| g.file == b.sheet(s).file)?;
            on_sheet(b, s, g, &pieces)
        })
        .flat_map(|on| {
            let areas = clusters(pieces_boxes(&on));
            areas.into_iter().map(move |a| (on.clone(), a))
        })
        .collect();
    if crops.is_empty() {
        return None;
    }
    let heading = |on: &OnSheet| 2.0 + on.title.chars().count() as f64 * HEADING_TEXT * 0.6;
    let width = crops
        .iter()
        .map(|c| mm(c.1.width()).max(heading(&c.0)))
        .fold(0.0, f64::max);
    let height: f64 = crops.iter().map(|c| HEADING + mm(c.1.height()) + GAP).sum();
    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:.2} {height:.2}" width="{width:.2}mm" height="{height:.2}mm" font-family="sans-serif">"#
    );
    out.push_str("<rect width=\"100%\" height=\"100%\" fill=\"#fff\"/>\n");
    let mut y = 0.0;
    for (i, (on, area)) in crops.iter().enumerate() {
        let _ = writeln!(
            out,
            r##"<text x="1" y="{:.2}" font-size="{HEADING_TEXT}" fill="#333">{}</text>"##,
            y + HEADING - 1.5,
            escape(&on.title)
        );
        y += HEADING;
        let (w, h) = (mm(area.width()), mm(area.height()));
        let _ = writeln!(
            out,
            r##"<clipPath id="crop{i}"><rect width="{w:.3}" height="{h:.3}"/></clipPath><g transform="translate(0 {y:.3})"><rect width="{w:.3}" height="{h:.3}" fill="none" stroke="#ddd" stroke-width="0.2"/><g clip-path="url(#crop{i})"><g transform="translate({:.3} {:.3})">"##,
            -mm(area.min.x),
            -mm(area.min.y)
        );
        draw(&mut out, on, *area);
        out.push_str("</g></g></g>\n");
        y += h + GAP;
    }
    out.push_str("</svg>\n");
    Some(out)
}

/// The pieces drawn on sheet `s` in `g`; `None` when none is on it
fn on_sheet<'g>(
    b: &Board,
    s: SheetId,
    g: &'g SheetGeometry,
    pieces: &Pieces,
) -> Option<OnSheet<'g>> {
    let mut symbols: BTreeMap<String, BTreeMap<String, Drawn>> = BTreeMap::new();
    let mut seeds: Vec<(Pt, Drawn)> = Vec::new();
    for part in &pieces.parts {
        let p = b.part(*part);
        for unit in p.units.iter().filter(|u| u.sheet == s) {
            let Some(drawn) = g.symbols.iter().find(|d| d.uuid == unit.uuid) else {
                continue;
            };
            let pins = symbols.entry(drawn.uuid.clone()).or_default();
            for pin in p.pins.iter().map(|id| b.pin(*id)) {
                let Some(how) = pin.net.and_then(|n| pieces.nets.get(&n)) else {
                    continue;
                };
                if pin.unit != unit.unit && pin.unit != 0 {
                    continue;
                }
                if let Some(d) = drawn.pins.iter().find(|d| d.number == pin.number) {
                    pins.insert(d.number.clone(), *how);
                    seeds.push((d.at, *how));
                }
            }
        }
    }
    let mut labels = BTreeMap::new();
    let mut sheet_pins = BTreeMap::new();
    for (net, how) in pieces.nets.iter().filter(|(_, h)| **h != Drawn::Rail) {
        for l in b.net(*net).labels.iter().map(|l| b.label(*l)) {
            let Some(at) = l.at.filter(|_| l.sheet == s) else {
                continue;
            };
            if l.kind.is_power() {
                let at_pin = |d: &&DrawnSymbol| d.power && d.pins.iter().any(|p| p.at == at);
                if let Some(d) = g.symbols.iter().find(at_pin) {
                    symbols.entry(d.uuid.clone()).or_default();
                    seeds.push((at, *how));
                }
            } else if l.kind == LabelKind::SheetPin {
                for (si, sheet) in g.sheets.iter().enumerate() {
                    let here =
                        |p: &erc_model::geometry::DrawnSheetPin| p.name == l.text && p.at == at;
                    if let Some(pi) = sheet.pins.iter().position(here) {
                        sheet_pins.insert((si, pi), *how);
                        seeds.push((at, *how));
                    }
                }
            } else if let Some(i) = g
                .labels
                .iter()
                .position(|d| same_label(d, l.kind, &l.text, at))
            {
                labels.insert(i, *how);
                seeds.push((at, *how));
            }
        }
    }
    if symbols.is_empty() && labels.is_empty() && sheet_pins.is_empty() {
        return None;
    }
    Some(OnSheet {
        title: format!("{} ({})", b.sheet_path(s), b.sheet(s).file),
        geometry: g,
        symbols,
        wires: flood(&g.wires, &seeds),
        labels,
        sheet_pins,
    })
}

/// Whether a drawn label is the model's label of `kind` and `text` at `at`
fn same_label(d: &DrawnLabel, kind: LabelKind, text: &str, at: Pt) -> bool {
    d.kind == kind && d.at == at && d.text.text == text
}

/// The boxes the crops must hold: a small part whole with its shown fields, a larger one by its pins on the drawn
/// nets with their names, and the labels, sheet pins and wires of the drawn nets
fn pieces_boxes(on: &OnSheet) -> Vec<Rect> {
    let g = on.geometry;
    let mut boxes = Vec::new();
    for d in &g.symbols {
        let Some(pins) = on.symbols.get(&d.uuid) else {
            continue;
        };
        if d.power || d.pins.len() <= SMALL_PART {
            boxes.push(symbol_box(d));
            continue;
        }
        for p in d.pins.iter().filter(|p| pins.contains_key(&p.number)) {
            let r = [p.name_box, p.number_box]
                .into_iter()
                .flatten()
                .fold(Rect::of(p.at, p.root()), Rect::union);
            boxes.push(r);
        }
    }
    boxes.extend(on.labels.keys().map(|i| g.labels[*i].bbox));
    boxes.extend(
        on.sheet_pins
            .keys()
            .map(|(si, pi)| g.sheets[*si].pins[*pi].text.bbox),
    );
    boxes.extend(on.wires.keys().map(|w| g.wires[*w].bbox()));
    boxes
}

/// The boxes merged into the areas of the crops: boxes within [`NEAR`] of each other share one, with the margin
fn clusters(boxes: Vec<Rect>) -> Vec<Rect> {
    let mut areas: Vec<Rect> = Vec::new();
    for b in boxes {
        let mut joined = b;
        loop {
            let near = |a: &&Rect| a.grown(NEAR / 2).overlaps(joined.grown(NEAR / 2));
            let (merge, keep): (Vec<&Rect>, Vec<&Rect>) = areas.iter().partition(near);
            if merge.is_empty() {
                break;
            }
            joined = merge.into_iter().fold(joined, |j, a| j.union(*a));
            areas = keep.into_iter().copied().collect();
        }
        areas.push(joined);
    }
    areas.sort_by_key(|a| (a.min.y, a.min.x));
    areas.into_iter().map(|a| a.grown(MARGIN)).collect()
}

/// The box of a symbol with its shown fields
fn symbol_box(d: &DrawnSymbol) -> Rect {
    d.fields
        .iter()
        .filter(|f| !f.hidden && !f.text.text.is_empty())
        .map(|f| f.text.bbox)
        .fold(d.outline(), Rect::union)
}

/// The wires joined to the seeds, each drawn as its seed says (the net itself first): a wire is joined when a
/// joined point lies on it, or an end of it lies on a joined wire
fn flood(wires: &[DrawnWire], seeds: &[(Pt, Drawn)]) -> BTreeMap<usize, Drawn> {
    let mut found: BTreeMap<usize, Drawn> = BTreeMap::new();
    for how in [Drawn::Own, Drawn::Behind, Drawn::Rail] {
        let mut points: Vec<Pt> = seeds.iter().filter(|s| s.1 == how).map(|s| s.0).collect();
        let mut joined: Vec<usize> = Vec::new();
        loop {
            let before = joined.len();
            for (i, w) in wires.iter().enumerate() {
                if joined.contains(&i) || found.contains_key(&i) {
                    continue;
                }
                let seg = w.segment();
                let touches = points.iter().any(|p| seg.contains(*p))
                    || joined.iter().any(|j| {
                        let o = wires[*j].segment();
                        o.contains(w.a) || o.contains(w.b)
                    });
                if touches {
                    joined.push(i);
                    points.extend([w.a, w.b]);
                }
            }
            if joined.len() == before {
                break;
            }
        }
        for i in joined {
            found.insert(i, how);
        }
    }
    found
}

/// Everything of the sheet that reaches into `area`, the pieces in colour over the rest in grey
fn draw(out: &mut String, on: &OnSheet, area: Rect) {
    let g = on.geometry;
    let inside = |r: Rect| r.overlaps(area);
    for (i, w) in g.wires.iter().enumerate() {
        if !inside(w.bbox()) {
            continue;
        }
        let (colour, width) = match on.wires.get(&i) {
            Some(how) => (how.colour(), 0.35),
            None => (CONTEXT, 0.15),
        };
        line(out, w.a, w.b, colour, width);
    }
    for w in g
        .buses
        .iter()
        .chain(&g.bus_entries)
        .filter(|w| inside(w.bbox()))
    {
        line(out, w.a, w.b, CONTEXT, 0.4);
    }
    for j in g.junctions.iter().filter(|j| area.contains(**j)) {
        let _ = writeln!(
            out,
            r#"<circle cx="{:.3}" cy="{:.3}" r="0.45" fill="{CONTEXT}"/>"#,
            mm(j.x),
            mm(j.y)
        );
    }
    for (si, sheet) in g.sheets.iter().enumerate() {
        if !inside(sheet.rect) {
            continue;
        }
        rect(out, sheet.rect, CONTEXT, 0.2);
        for f in sheet.fields.iter().filter(|f| !f.hidden) {
            text(out, &f.text, CONTEXT);
        }
        for (pi, pin) in sheet.pins.iter().enumerate() {
            let colour = on.sheet_pins.get(&(si, pi)).map_or(CONTEXT, |h| h.colour());
            text(out, &pin.text, colour);
        }
    }
    for d in g.symbols.iter().filter(|d| inside(symbol_box(d))) {
        symbol(out, d, on.symbols.get(&d.uuid), area);
    }
    for (i, l) in g.labels.iter().enumerate() {
        if !inside(l.bbox) {
            continue;
        }
        let colour = on.labels.get(&i).map_or(CONTEXT, |h| h.colour());
        if matches!(l.kind, LabelKind::Global | LabelKind::Hierarchical) {
            rect(out, l.bbox, colour, 0.15);
        }
        text(out, &l.text, colour);
    }
}

/// A placed symbol: its graphics, pins with their names and numbers, and shown fields; dark for a piece, its pins
/// on a drawn net in that net's colour, grey for the rest. A piece whose reference falls outside the crop gets it
/// written at each of its pins on the net.
fn symbol(out: &mut String, d: &DrawnSymbol, piece: Option<&BTreeMap<String, Drawn>>, area: Rect) {
    let (stroke, ink) = if piece.is_some() {
        (PIECE, PIECE_TEXT)
    } else {
        (CONTEXT, CONTEXT)
    };
    for s in &d.shapes {
        shape(out, s, stroke);
    }
    let on_net = |p: &str| piece.and_then(|pins| pins.get(p)).copied();
    for p in d.pins.iter().filter(|p| !p.hidden) {
        let (colour, width) = on_net(&p.number).map_or((stroke, 0.15), |h| (h.colour(), 0.3));
        line(out, p.root(), p.at, colour, width);
        let vertical = matches!(p.outward, Dir::Up | Dir::Down);
        if let Some(r) = p.name_box.filter(|_| p.name != "~") {
            boxed(out, r, &p.name, vertical, ink);
        }
        if let Some(r) = p.number_box {
            boxed(out, r, &p.number, vertical, ink);
        }
    }
    let shown = || {
        d.fields
            .iter()
            .filter(|f| !f.hidden && !f.text.text.is_empty())
    };
    for f in shown() {
        text(out, &f.text, ink);
    }
    let named = shown().any(|f| f.name == "Reference" && area.contains(f.text.bbox.center()));
    if piece.is_none() || named || d.power {
        return;
    }
    for p in d.pins.iter().filter(|p| on_net(&p.number).is_some()) {
        let r = p.root();
        let (dx, dy) = p.outward.step();
        let at = Pt::new(r.x - dx * 1_270_000, r.y - dy * 1_270_000 - 1_000_000);
        let anchor = if dx > 0 { "end" } else { "start" };
        let _ = writeln!(
            out,
            r#"<text x="{:.3}" y="{:.3}" font-size="1.4" text-anchor="{anchor}" fill="{PIECE_TEXT}">{}</text>"#,
            mm(at.x),
            mm(at.y),
            escape(&d.reference)
        );
    }
}

fn shape(out: &mut String, s: &Shape, stroke: &str) {
    match s {
        Shape::Box(r) => rect(out, *r, stroke, 0.2),
        Shape::Disc { centre, radius } => {
            let _ = writeln!(
                out,
                r#"<circle cx="{:.3}" cy="{:.3}" r="{:.3}" fill="none" stroke="{stroke}" stroke-width="0.2"/>"#,
                mm(centre.x),
                mm(centre.y),
                mm(*radius)
            );
        }
        Shape::Line { a, b } => line(out, *a, *b, stroke, 0.2),
        Shape::Area { points } => {
            let pts: Vec<String> = points
                .iter()
                .map(|p| format!("{:.3},{:.3}", mm(p.x), mm(p.y)))
                .collect();
            let _ = writeln!(
                out,
                r#"<polygon points="{}" fill="none" stroke="{stroke}" stroke-width="0.2"/>"#,
                pts.join(" ")
            );
        }
    }
}

fn line(out: &mut String, a: Pt, b: Pt, colour: &str, width: f64) {
    let _ = writeln!(
        out,
        r#"<line x1="{:.3}" y1="{:.3}" x2="{:.3}" y2="{:.3}" stroke="{colour}" stroke-width="{width}" stroke-linecap="round"/>"#,
        mm(a.x),
        mm(a.y),
        mm(b.x),
        mm(b.y)
    );
}

fn rect(out: &mut String, r: Rect, colour: &str, width: f64) {
    let _ = writeln!(
        out,
        r#"<rect x="{:.3}" y="{:.3}" width="{:.3}" height="{:.3}" fill="none" stroke="{colour}" stroke-width="{width}"/>"#,
        mm(r.min.x),
        mm(r.min.y),
        mm(r.width()),
        mm(r.height())
    );
}

/// A text filling the box it was measured in, centred, turned when it reads upwards
fn boxed(out: &mut String, r: Rect, s: &str, vertical: bool, colour: &str) {
    let c = r.center();
    let across = if vertical { r.width() } else { r.height() };
    let size = (mm(across) * 0.75).max(0.5);
    let (x, y) = (mm(c.x), mm(c.y));
    let turn = if vertical {
        format!(r#" transform="rotate(-90 {x:.3} {y:.3})""#)
    } else {
        String::new()
    };
    let _ = writeln!(
        out,
        r#"<text x="{x:.3}" y="{:.3}" font-size="{size:.3}" text-anchor="middle" fill="{colour}"{turn}>{}</text>"#,
        y + size * 0.35,
        escape(s)
    );
}

/// A text at its anchor, aligned and turned as drawn, each line on its own
fn text(out: &mut String, t: &Text, colour: &str) {
    let size = mm(t.size.1).max(0.5);
    let anchor = match t.halign {
        HAlign::Left => "start",
        HAlign::Center => "middle",
        HAlign::Right => "end",
    };
    let lines: Vec<&str> = t.text.split('\n').collect();
    let first = match t.valign {
        VAlign::Top => size,
        VAlign::Center => size / 2.0 - (lines.len() - 1) as f64 * size * 0.75,
        VAlign::Bottom => -((lines.len() - 1) as f64) * size * 1.5,
    } * 0.9;
    let (x, y) = (mm(t.at.x), mm(t.at.y));
    let turn = if t.vertical {
        format!(r#" transform="rotate(-90 {x:.3} {y:.3})""#)
    } else {
        String::new()
    };
    let _ = write!(
        out,
        r#"<text x="{x:.3}" y="{y:.3}" font-size="{size:.3}" text-anchor="{anchor}" fill="{colour}"{turn}>"#
    );
    for (i, l) in lines.iter().enumerate() {
        let dy = if i == 0 { first } else { size * 1.5 };
        let _ = write!(
            out,
            r#"<tspan x="{x:.3}" dy="{dy:.3}">{}</tspan>"#,
            escape(l)
        );
    }
    out.push_str("</text>\n");
}
