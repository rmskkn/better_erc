//! The drawing of one sheet file (`NET-26`): read in two steps, because what a placed symbol shows depends on its
//! unit and reference, known only per sheet instance. [`read`] takes everything from the s-expressions, [`place`]
//! puts the library graphics, pins and fields of each symbol on the sheet.

use super::SymRes;
use super::connect::Transform;
use super::font;
use super::outline::{Fonts, TextFont};
use crate::sexpr::{Lines, Sexp};
use draw_check::Style;
use erc_model::geometry::*;
use erc_model::layout::{mm_to_nm, pt_mm};
use erc_model::{EcadPinType, LabelKind, Pt};
use std::collections::HashMap;

/// Default font size, as KiCad's
const DEFAULT_TEXT: i64 = 1_270_000;
/// Where a pin's name sits from the body when the library does not say
const DEFAULT_PIN_NAME_OFFSET: i64 = 508_000;
/// Gap between a pin and the name or number drawn along it
const PIN_TEXT_GAP: i64 = 254_000;
/// Gap between a label's wire and its text, over the text height
const LABEL_TEXT_OFFSET: f64 = 0.4;
/// Where a global label's text starts from the connection point, over the text height: flat end, arrow at the wire
const GLOBAL_LEAD_FLAT: f64 = 0.6;
const GLOBAL_LEAD_ARROW: f64 = 1.35;
/// Where a hierarchical label's text starts, over the text height
const HIERARCHICAL_LEAD: f64 = 1.3;
/// How far KiCad lifts a free text above its anchor, whatever its justification (`SCH_TEXT::GetSchematicTextOffset`)
const TEXT_LIFT: i64 = 250_000;
/// How far a free text's letters sit above a box of the text height on its anchor, over the text height: none for
/// top justification, this for bottom, half of it for centre
const TEXT_LIFT_RATIO: f64 = 0.13;
/// KiCad lifts a free text in an outline font by this share of its line box beyond the text height, so that it
/// sits where a field would (`SCH_TEXT::GetOffsetToMatchSCH_FIELD`)
const OUTLINE_LIFT_RATIO: f64 = 0.4;
/// Room inside a global label's flag around its text, over the text height
const LABEL_FLAG_MARGIN: f64 = 0.375;

/// The drawing of a sheet file before its symbols are placed
#[derive(Debug, Default)]
pub(crate) struct RawSheet {
    pub sheet: SheetGeometry,
    libs: HashMap<String, LibDrawing>,
    symbols: Vec<RawSymbol>,
}

/// A library symbol's graphics and pins, in library coordinates (y up)
#[derive(Debug, Default, Clone)]
struct LibDrawing {
    extends: Option<String>,
    power: bool,
    units: u32,
    graphics: Vec<LibGraphic>,
    /// The first colour a graphic's stroke sets
    colour: Option<Colour>,
    pins: Vec<LibPinDrawing>,
    /// `None`: names hidden
    name_offset: Option<i64>,
    numbers_shown: bool,
}

/// A library graphic in library coordinates
#[derive(Debug, Clone)]
struct LibGraphic {
    unit: u32,
    body: u32,
    /// The points that bound it
    points: Vec<(i64, i64)>,
    /// What it draws, its stroke included
    shapes: Vec<Shape>,
}

#[derive(Debug, Clone)]
struct LibPinDrawing {
    unit: u32,
    body: u32,
    number: String,
    name: String,
    /// The name as written, its markup kept, for its extent
    name_markup: String,
    etype: EcadPinType,
    at: (i64, i64),
    angle: i32,
    length: i64,
    hidden: bool,
    name_effects: Effects,
    number_effects: Effects,
}

#[derive(Debug)]
struct RawSymbol {
    lib_id: String,
    lib_key: String,
    at: Pt,
    rotation: i32,
    mirror: Option<char>,
    body_style: u32,
    fields: Vec<RawField>,
    uuid: String,
    line: Option<u32>,
}

#[derive(Debug)]
struct RawField {
    name: String,
    value: String,
    at: Pt,
    angle: i32,
    effects: Effects,
    hidden: bool,
    show_name: bool,
}

/// A text's `(effects ...)`
#[derive(Debug, Clone)]
struct Effects {
    size: (i64, i64),
    /// The font family the text names (`(font (face ...))`); `None`: the default font
    face: Option<String>,
    bold: bool,
    italic: bool,
    halign: HAlign,
    valign: VAlign,
    colour: Option<Colour>,
    hidden: bool,
}

impl Effects {
    fn style(&self) -> Style {
        Style {
            bold: self.bold,
            italic: self.italic,
        }
    }
}

impl Default for Effects {
    fn default() -> Effects {
        Effects {
            size: (DEFAULT_TEXT, DEFAULT_TEXT),
            face: None,
            bold: false,
            italic: false,
            halign: HAlign::Center,
            valign: VAlign::Center,
            colour: None,
            hidden: false,
        }
    }
}

fn point(xy: &Sexp) -> Option<Pt> {
    Some(pt_mm(xy.num(0)?, xy.num(1)?))
}

fn lib_point(xy: &Sexp) -> Option<(i64, i64)> {
    Some((mm_to_nm(xy.num(0)?), mm_to_nm(xy.num(1)?)))
}

fn nm(item: Option<&Sexp>, n: usize) -> Option<i64> {
    item?.num(n).map(mm_to_nm)
}

fn colour(item: Option<&Sexp>) -> Option<Colour> {
    let c = item?;
    let (r, g, b) = (c.num(0)?, c.num(1)?, c.num(2)?);
    let a = c.num(3).unwrap_or(1.0) as f32;
    // KiCad writes `0 0 0 0` for "the theme's colour"
    (a > 0.0).then_some(Colour {
        r: r as u8,
        g: g as u8,
        b: b as u8,
        a,
    })
}

fn stroke(item: &Sexp) -> Stroke {
    let Some(s) = item.child("stroke") else {
        return Stroke::default();
    };
    Stroke {
        width: nm(s.child("width"), 0).unwrap_or(0),
        style: s.value("type").unwrap_or("default").to_string(),
        colour: colour(s.child("color")),
    }
}

fn fill(item: &Sexp) -> Option<Colour> {
    let f = item.child("fill")?;
    match f.value("type") {
        Some("color") => colour(f.child("color")),
        _ => None,
    }
}

fn atom(item: &Sexp, word: &str) -> bool {
    item.args()
        .iter()
        .any(|a| matches!(a, Sexp::Atom(w) if *w == word))
}

fn effects(item: &Sexp) -> Effects {
    let mut out = Effects {
        hidden: atom(item, "hide") || item.flag("hide").unwrap_or(false),
        ..Effects::default()
    };
    let Some(e) = item.child("effects") else {
        return out;
    };
    out.hidden |= atom(e, "hide") || e.flag("hide").unwrap_or(false);
    if let Some(f) = e.child("font") {
        if let Some(s) = f.child("size") {
            out.size = (
                nm(Some(s), 0).unwrap_or(DEFAULT_TEXT),
                nm(Some(s), 1).unwrap_or(DEFAULT_TEXT),
            );
        }
        out.face = f.value("face").map(String::from);
        out.bold = atom(f, "bold") || f.flag("bold").unwrap_or(false);
        out.italic = atom(f, "italic") || f.flag("italic").unwrap_or(false);
        out.colour = colour(f.child("color"));
    }
    if let Some(j) = e.child("justify") {
        for a in j.args() {
            match a.text() {
                Some("left") => out.halign = HAlign::Left,
                Some("right") => out.halign = HAlign::Right,
                Some("top") => out.valign = VAlign::Top,
                Some("bottom") => out.valign = VAlign::Bottom,
                _ => {}
            }
        }
    }
    out
}

/// A text as shown, unescaped and without markup
fn shown(text: &str) -> String {
    font::plain(&super::unescape(text))
}

/// The box of a text on its anchor, its extent in the font KiCad draws it in
fn text_box(
    fonts: &Fonts,
    text: &str,
    at: Pt,
    vertical: bool,
    e: &Effects,
    align: (HAlign, VAlign),
) -> Rect {
    let face = TextFont {
        fonts,
        family: e.face.as_deref(),
    };
    let extent = draw_check::extent(text, e.size, e.style(), &face);
    text_rect(at, vertical, extent, align.0, align.1)
}

/// A text as drawn from its unescaped text with markup: its box measured with the markup, its text without
fn make_text(fonts: &Fonts, markup: String, at: Pt, vertical: bool, e: &Effects) -> Text {
    let bbox = text_box(fonts, &markup, at, vertical, e, (e.halign, e.valign));
    Text {
        text: font::plain(&markup),
        at,
        vertical,
        size: e.size,
        bold: e.bold,
        italic: e.italic,
        halign: e.halign,
        valign: e.valign,
        bbox,
    }
}

fn is_vertical(angle: i32) -> bool {
    angle.rem_euclid(180) == 90
}

/// Paper sizes in millimetres, long side first as KiCad's landscape
fn paper_mm(name: &str) -> Option<(f64, f64)> {
    Some(match name {
        "A5" => (210.0, 148.0),
        "A4" => (297.0, 210.0),
        "A3" => (420.0, 297.0),
        "A2" => (594.0, 420.0),
        "A1" => (841.0, 594.0),
        "A0" => (1189.0, 841.0),
        "A" | "USLetter" => (279.4, 215.9),
        "B" | "USLedger" => (431.8, 279.4),
        "USLegal" => (355.6, 215.9),
        "C" => (558.8, 431.8),
        "D" => (863.6, 558.8),
        "E" => (1117.6, 863.6),
        _ => return None,
    })
}

fn paper(item: &Sexp, sheet: &mut SheetGeometry) {
    let name = item.arg(0).unwrap_or("");
    sheet.paper = name.to_string();
    let (w, h) = if name == "User" {
        (item.num(1).unwrap_or(0.0), item.num(2).unwrap_or(0.0))
    } else {
        paper_mm(name).unwrap_or((0.0, 0.0))
    };
    sheet.paper_size = if atom(item, "portrait") {
        (mm_to_nm(h), mm_to_nm(w))
    } else {
        (mm_to_nm(w), mm_to_nm(h))
    };
}

fn title_block(item: &Sexp) -> TitleBlock {
    let value = |k: &str| item.value(k).unwrap_or("").to_string();
    TitleBlock {
        title: value("title"),
        date: value("date"),
        rev: value("rev"),
        company: value("company"),
        comments: item
            .children("comment")
            .filter_map(|c| Some((c.arg(0)?.parse().ok()?, c.arg(1).unwrap_or("").to_string())))
            .collect(),
    }
}

/// What a library rectangle, polyline, arc or bezier draws, from its `points` in library coordinates, on the
/// centreline of its stroke: a rectangle and a bezier's control points as a box, a closed or filled polyline as an
/// area, an open one and an arc as lines
fn lib_shapes(g: &Sexp, points: &[(i64, i64)]) -> Vec<Shape> {
    let pts: Vec<Pt> = points.iter().map(|(x, y)| Pt::new(*x, *y)).collect();
    let lines = |pts: &[Pt]| -> Vec<Shape> {
        pts.windows(2)
            .map(|w| Shape::Line { a: w[0], b: w[1] })
            .collect()
    };
    let filled = g
        .child("fill")
        .and_then(|f| f.value("type"))
        .is_some_and(|t| t != "none");
    match g.head() {
        Some("polyline") => {
            let closed = pts.len() > 3 && pts.first() == pts.last();
            if (closed || filled) && pts.len() > 2 {
                let mut points = pts;
                if closed {
                    points.pop();
                }
                vec![Shape::Area { points }]
            } else {
                lines(&pts)
            }
        }
        Some("arc") => match pts.as_slice() {
            [start, mid, end] => lines(&arc_points(*start, *mid, *end)),
            _ => lines(&pts),
        },
        _ => Rect::around(pts).map(Shape::Box).into_iter().collect(),
    }
}

/// Points along the arc through `start`, `mid` and `end`, close enough that the chords between them follow it;
/// the three points themselves when they lie on a line
fn arc_points(start: Pt, mid: Pt, end: Pt) -> Vec<Pt> {
    const SPLITS: u32 = 2;
    let f = |p: Pt| (p.x as f64, p.y as f64);
    let ((ax, ay), (bx, by), (cx, cy)) = (f(start), f(mid), f(end));
    let d = 2.0 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by));
    if d == 0.0 {
        return vec![start, mid, end];
    }
    let sq = |x: f64, y: f64| x * x + y * y;
    let ux = (sq(ax, ay) * (by - cy) + sq(bx, by) * (cy - ay) + sq(cx, cy) * (ay - by)) / d;
    let uy = (sq(ax, ay) * (cx - bx) + sq(bx, by) * (ax - cx) + sq(cx, cy) * (bx - ax)) / d;
    let r = sq(ax - ux, ay - uy).sqrt();
    // The middle of the arc between two points of it less than half a turn apart
    let between = |p: Pt, q: Pt| {
        let (mx, my) = ((p.x + q.x) as f64 / 2.0, (p.y + q.y) as f64 / 2.0);
        let len = sq(mx - ux, my - uy).sqrt();
        if len == 0.0 {
            return Pt::new(mx.round() as i64, my.round() as i64);
        }
        let k = r / len;
        Pt::new(
            (ux + (mx - ux) * k).round() as i64,
            (uy + (my - uy) * k).round() as i64,
        )
    };
    let mut pts = vec![start, mid, end];
    for _ in 0..SPLITS {
        let mut next = vec![pts[0]];
        for w in pts.windows(2) {
            next.push(between(w[0], w[1]));
            next.push(w[1]);
        }
        pts = next;
    }
    pts
}

/// `NAME_U_B` of a library sub-symbol: unit and body style
fn unit_body(name: &str) -> (u32, u32) {
    let mut it = name.rsplitn(3, '_');
    let b = it.next().and_then(|s| s.parse().ok());
    let u = it.next().and_then(|s| s.parse().ok());
    match (u, b) {
        (Some(u), Some(b)) => (u, b),
        _ => (0, 0),
    }
}

/// The points that bound a library or sheet graphic
fn graphic_points<'a>(g: &Sexp<'a>) -> Vec<Sexp<'a>> {
    let mut out = Vec::new();
    if let Some(pts) = g.child("pts") {
        out.extend(pts.children("xy").cloned());
    }
    for k in ["start", "mid", "end", "center"] {
        out.extend(g.child(k).cloned());
    }
    out
}

fn lib_pin(p: &Sexp, unit: u32, body: u32) -> LibPinDrawing {
    let at = p.child("at");
    let effects_of = |k: &str| p.child(k).map_or_else(Effects::default, effects);
    LibPinDrawing {
        unit,
        body,
        number: p.value("number").unwrap_or("").to_string(),
        name: shown(p.value("name").unwrap_or("")),
        name_markup: super::unescape(p.value("name").unwrap_or("")),
        etype: EcadPinType::from_name(p.arg(0).unwrap_or("")).unwrap_or(EcadPinType::Unspecified),
        at: (nm(at, 0).unwrap_or(0), nm(at, 1).unwrap_or(0)),
        angle: at.and_then(|a| a.num(2)).unwrap_or(0.0).round() as i32,
        length: nm(p.child("length"), 0).unwrap_or(0),
        hidden: atom(p, "hide") || p.flag("hide").unwrap_or(false),
        name_effects: effects_of("name"),
        number_effects: effects_of("number"),
    }
}

fn lib_drawing(s: &Sexp) -> LibDrawing {
    let mut l = LibDrawing {
        extends: s.value("extends").map(String::from),
        power: s.child("power").is_some(),
        units: 1,
        name_offset: Some(DEFAULT_PIN_NAME_OFFSET),
        numbers_shown: true,
        ..LibDrawing::default()
    };
    if let Some(n) = s.child("pin_names") {
        if atom(n, "hide") || n.flag("hide").unwrap_or(false) {
            l.name_offset = None;
        } else if let Some(o) = nm(n.child("offset"), 0) {
            l.name_offset = Some(o);
        }
    }
    if let Some(n) = s.child("pin_numbers") {
        l.numbers_shown = !(atom(n, "hide") || n.flag("hide").unwrap_or(false));
    }
    for sub in s.children("symbol") {
        let (unit, body) = unit_body(sub.arg(0).unwrap_or(""));
        l.units = l.units.max(unit);
        for g in sub.args() {
            match g.head() {
                Some("pin") => l.pins.push(lib_pin(g, unit, body)),
                Some("rectangle" | "polyline" | "arc" | "bezier") => {
                    let points: Vec<_> = graphic_points(g).iter().filter_map(lib_point).collect();
                    l.colour = l.colour.or(stroke(g).colour);
                    let shapes = lib_shapes(g, &points);
                    l.graphics.push(LibGraphic {
                        unit,
                        body,
                        points,
                        shapes,
                    });
                }
                Some("circle") => {
                    if let (Some((x, y)), Some(r)) = (
                        g.child("center").and_then(lib_point),
                        nm(g.child("radius"), 0),
                    ) {
                        l.colour = l.colour.or(stroke(g).colour);
                        let centre = Pt::new(x, y);
                        let radius = r;
                        l.graphics.push(LibGraphic {
                            unit,
                            body,
                            points: vec![(x - r, y - r), (x + r, y + r)],
                            shapes: vec![Shape::Disc { centre, radius }],
                        });
                    }
                }
                _ => {}
            }
        }
    }
    l
}

fn raw_symbol(s: &Sexp, lines: &Lines) -> RawSymbol {
    let at = s.child("at");
    let fields = s
        .children("property")
        .map(|p| {
            let a = p.child("at");
            let e = effects(p);
            RawField {
                name: p.arg(0).unwrap_or("").to_string(),
                value: p.arg(1).unwrap_or("").to_string(),
                at: Pt::new(nm(a, 0).unwrap_or(0), nm(a, 1).unwrap_or(0)),
                angle: a.and_then(|a| a.num(2)).unwrap_or(0.0).round() as i32,
                hidden: e.hidden,
                effects: e,
                show_name: p.flag("show_name").unwrap_or(false),
            }
        })
        .collect();
    let lib_id = s.value("lib_id").unwrap_or("").to_string();
    RawSymbol {
        lib_key: s.value("lib_name").unwrap_or(&lib_id).to_string(),
        lib_id,
        at: Pt::new(nm(at, 0).unwrap_or(0), nm(at, 1).unwrap_or(0)),
        rotation: at.and_then(|a| a.num(2)).unwrap_or(0.0).round() as i32,
        mirror: s.value("mirror").and_then(|m| m.chars().next()),
        body_style: s
            .value("body_style")
            .or(s.value("convert"))
            .and_then(|u| u.parse().ok())
            .unwrap_or(1),
        fields,
        uuid: s.value("uuid").unwrap_or("").to_string(),
        line: lines.line_of(s),
    }
}

fn segment(item: &Sexp, lines: &Lines) -> Option<DrawnWire> {
    let pts: Vec<Pt> = item
        .child("pts")?
        .children("xy")
        .filter_map(point)
        .collect();
    match pts.as_slice() {
        [a, b] => Some(DrawnWire {
            a: *a,
            b: *b,
            stroke: stroke(item),
            uuid: item.value("uuid").unwrap_or("").to_string(),
            line: lines.line_of(item),
        }),
        _ => None,
    }
}

/// A wire-to-bus entry as the segment it draws, from its position to the far corner of its size
fn bus_entry(item: &Sexp, lines: &Lines) -> Option<DrawnWire> {
    let a = item.child("at").and_then(point)?;
    let size = item.child("size").and_then(point)?;
    Some(DrawnWire {
        a,
        b: Pt::new(a.x + size.x, a.y + size.y),
        stroke: stroke(item),
        uuid: item.value("uuid").unwrap_or("").to_string(),
        line: lines.line_of(item),
    })
}

/// The direction a label's text runs: the justification decides, not the angle (KiCad 10)
fn label_runs(angle: i32, halign: HAlign) -> Dir {
    match (is_vertical(angle), halign) {
        (false, HAlign::Right) => Dir::Left,
        (false, _) => Dir::Right,
        (true, HAlign::Right) => Dir::Down,
        (true, _) => Dir::Up,
    }
}

fn label(fonts: &Fonts, item: &Sexp, head: &str, lines: &Lines) -> Option<DrawnLabel> {
    let a = item.child("at")?;
    let at = point(a)?;
    let angle = a.num(2).unwrap_or(0.0).round() as i32;
    let kind = match head {
        "label" => LabelKind::Local,
        "global_label" => LabelKind::Global,
        "hierarchical_label" => LabelKind::Hierarchical,
        _ => LabelKind::Directive,
    };
    let e = effects(item);
    let vertical = is_vertical(angle);
    let runs = label_runs(angle, e.halign);
    let h = e.size.0 as f64;
    let (dx, dy) = runs.step();
    // How far along the text starts from the connection point, and how far off the wire
    let (lead, off) = match kind {
        LabelKind::Global => match item.value("shape") {
            Some("output" | "passive") => ((h * GLOBAL_LEAD_FLAT) as i64, 0),
            _ => ((h * GLOBAL_LEAD_ARROW) as i64, 0),
        },
        LabelKind::Hierarchical => ((h * HIERARCHICAL_LEAD) as i64, 0),
        _ => (0, (h * LABEL_TEXT_OFFSET) as i64),
    };
    let start = Pt::new(at.x + dx * lead, at.y + dy * lead);
    let (halign, valign) = match kind {
        LabelKind::Global | LabelKind::Hierarchical => (e.halign, VAlign::Center),
        _ => (e.halign, VAlign::Bottom),
    };
    let start = if vertical {
        Pt::new(start.x - off, start.y)
    } else {
        Pt::new(start.x, start.y - off)
    };
    let body = Effects {
        halign,
        valign,
        ..e.clone()
    };
    let shape = item.value("shape").map(String::from);
    let text = if kind == LabelKind::Directive {
        let shown_fields: Vec<String> = item
            .children("property")
            .filter(|p| !effects(p).hidden)
            .filter_map(|p| p.arg(1).map(super::unescape))
            .collect();
        make_text(fonts, shown_fields.join(" "), start, vertical, &body)
    } else {
        make_text(
            fonts,
            super::unescape(item.arg(0).unwrap_or("")),
            start,
            vertical,
            &body,
        )
    };
    let mut bbox = text.bbox.union(Rect::of(at, at));
    if kind == LabelKind::Global {
        let m = (h * LABEL_FLAG_MARGIN) as i64;
        bbox = bbox.grown(m).union(Rect::of(at, at));
    }
    if kind == LabelKind::Hierarchical {
        let half = (h / 2.0) as i64;
        bbox = bbox.union(Rect::of(at, at).grown(half));
    }
    Some(DrawnLabel {
        kind,
        at,
        shape,
        text,
        text_colour: body.colour,
        bbox,
        runs,
        uuid: item.value("uuid").unwrap_or("").to_string(),
        line: lines.line_of(item),
    })
}

/// How far above its box on the anchor a free text's letters sit, towards the top of its letters: the place of the
/// letters in the box by the justification, and in an outline font KiCad's lift to where a field would sit
fn free_text_lift(fonts: &Fonts, e: &Effects) -> i64 {
    let size = e.size.0 as f64;
    let place = match e.valign {
        VAlign::Top => 0.0,
        VAlign::Center => TEXT_LIFT_RATIO / 2.0,
        VAlign::Bottom => TEXT_LIFT_RATIO,
    };
    let line = fonts.line_height(size, e.face.as_deref(), e.style());
    let outline = line.map_or(0.0, |h| ((h - size) * OUTLINE_LIFT_RATIO).round());
    (size * place) as i64 + outline as i64
}

fn free_text(fonts: &Fonts, item: &Sexp, lines: &Lines) -> Option<DrawnText> {
    let a = item.child("at")?;
    let e = effects(item);
    let mut at = point(a)?;
    let vertical = is_vertical(a.num(2).unwrap_or(0.0).round() as i32);
    let lift = free_text_lift(fonts, &e);
    at.y -= TEXT_LIFT;
    if vertical {
        at.x -= lift;
    } else {
        at.y -= lift;
    }
    let text = make_text(
        fonts,
        super::unescape(item.arg(0).unwrap_or("")),
        at,
        vertical,
        &e,
    );
    Some(DrawnText {
        text,
        text_colour: e.colour,
        uuid: item.value("uuid").unwrap_or("").to_string(),
        line: lines.line_of(item),
    })
}

/// The text inside a box: on its margins by the justification
fn boxed_text(fonts: &Fonts, item: &Sexp, rect: Rect) -> Text {
    let e = effects(item);
    let m = item.child("margins");
    let margin = |n| nm(m, n).unwrap_or(0);
    let (left, top, right, bottom) = (margin(0), margin(1), margin(2), margin(3));
    let x = match e.halign {
        HAlign::Left => rect.min.x + left,
        HAlign::Center => (rect.min.x + rect.max.x) / 2,
        HAlign::Right => rect.max.x - right,
    };
    let y = match e.valign {
        VAlign::Top => rect.min.y + top,
        VAlign::Center => (rect.min.y + rect.max.y) / 2,
        VAlign::Bottom => rect.max.y - bottom,
    };
    make_text(
        fonts,
        super::unescape(item.arg(0).unwrap_or("")),
        Pt::new(x, y),
        false,
        &e,
    )
}

fn text_box_item(fonts: &Fonts, item: &Sexp, lines: &Lines) -> Option<DrawnTextBox> {
    let a = item.child("at")?;
    let at = point(a)?;
    let s = item.child("size")?;
    let rect = Rect::of(at, Pt::new(at.x + nm(Some(s), 0)?, at.y + nm(Some(s), 1)?));
    Some(DrawnTextBox {
        rect,
        stroke: stroke(item),
        fill: fill(item),
        text: boxed_text(fonts, item, rect),
        text_colour: effects(item).colour,
        uuid: item.value("uuid").unwrap_or("").to_string(),
        line: lines.line_of(item),
    })
}

fn table(fonts: &Fonts, item: &Sexp, lines: &Lines) -> DrawnTable {
    let cells: Vec<DrawnTextBox> = item
        .child("cells")
        .map(|c| {
            c.children("table_cell")
                .filter_map(|cell| text_box_item(fonts, cell, lines))
                .collect()
        })
        .unwrap_or_default();
    DrawnTable {
        rect: cells
            .iter()
            .map(|c| c.rect)
            .reduce(Rect::union)
            .unwrap_or_default(),
        cells,
        uuid: item.value("uuid").unwrap_or("").to_string(),
        line: lines.line_of(item),
    }
}

fn graphic(item: &Sexp, head: &str, lines: &Lines) -> Option<DrawnGraphic> {
    let mut points: Vec<Pt> = graphic_points(item).iter().filter_map(point).collect();
    let bbox = if head == "circle" {
        let c = *points.first()?;
        let r = nm(item.child("radius"), 0)?;
        Rect::of(c, c).grown(r)
    } else {
        Rect::around(points.iter().copied())?
    };
    points.shrink_to_fit();
    Some(DrawnGraphic {
        kind: head.to_string(),
        points,
        bbox,
        stroke: stroke(item),
        fill: fill(item),
        uuid: item.value("uuid").unwrap_or("").to_string(),
        line: lines.line_of(item),
    })
}

fn sheet_symbol(fonts: &Fonts, item: &Sexp) -> Option<DrawnSheet> {
    let at = point(item.child("at")?)?;
    let s = item.child("size")?;
    let rect = Rect::of(at, Pt::new(at.x + nm(Some(s), 0)?, at.y + nm(Some(s), 1)?));
    let mut sheet = DrawnSheet {
        rect,
        name: String::new(),
        file: String::new(),
        pins: Vec::new(),
        fields: Vec::new(),
        uuid: item.value("uuid").unwrap_or("").to_string(),
    };
    for p in item.children("property") {
        let value = p.arg(1).unwrap_or("").to_string();
        match p.arg(0) {
            Some("Sheetname" | "Sheet name") => sheet.name = value.clone(),
            Some("Sheetfile" | "Sheet file") => sheet.file = value.clone(),
            _ => {}
        }
        if let Some(a) = p.child("at") {
            let e = effects(p);
            sheet.fields.push(DrawnField {
                name: p.arg(0).unwrap_or("").to_string(),
                text: make_text(
                    fonts,
                    super::unescape(&value),
                    point(a)?,
                    is_vertical(a.num(2).unwrap_or(0.0).round() as i32),
                    &e,
                ),
                text_colour: e.colour,
                hidden: e.hidden,
            });
        }
    }
    for p in item.children("pin") {
        let a = p.child("at")?;
        let pos = point(a)?;
        let side = if pos.x <= rect.min.x {
            Dir::Left
        } else if pos.x >= rect.max.x {
            Dir::Right
        } else if pos.y <= rect.min.y {
            Dir::Up
        } else {
            Dir::Down
        };
        let (dx, dy) = side.opposite().step();
        let e = effects(p);
        let offset = (e.size.0 as f64 * (1.0 + LABEL_TEXT_OFFSET)) as i64;
        let name = p.arg(0).unwrap_or("").to_string();
        sheet.pins.push(DrawnSheetPin {
            text: make_text(
                fonts,
                super::unescape(&name),
                Pt::new(pos.x + dx * offset, pos.y + dy * offset),
                !side.is_horizontal(),
                &Effects {
                    valign: VAlign::Center,
                    ..e
                },
            ),
            text_colour: e.colour,
            name,
            shape: p.arg(1).unwrap_or("").to_string(),
            at: pos,
            side,
        });
    }
    Some(sheet)
}

/// Reads the drawing of one sheet file
pub(crate) fn read(fonts: &Fonts, root: &Sexp, lines: &Lines) -> RawSheet {
    let mut r = RawSheet::default();
    for item in root.args() {
        let Some(head) = item.head() else { continue };
        match head {
            "paper" => paper(item, &mut r.sheet),
            "title_block" => r.sheet.title_block = title_block(item),
            "lib_symbols" => {
                for s in item.children("symbol") {
                    r.libs
                        .insert(s.arg(0).unwrap_or("").to_string(), lib_drawing(s));
                }
            }
            "symbol" => r.symbols.push(raw_symbol(item, lines)),
            "wire" => r.sheet.wires.extend(segment(item, lines)),
            "bus" => r.sheet.buses.extend(segment(item, lines)),
            "bus_entry" => r.sheet.bus_entries.extend(bus_entry(item, lines)),
            "junction" => r.sheet.junctions.extend(item.child("at").and_then(point)),
            "no_connect" => r.sheet.no_connects.extend(item.child("at").and_then(point)),
            "label" | "global_label" | "hierarchical_label" | "directive_label"
            | "netclass_flag" => r.sheet.labels.extend(label(fonts, item, head, lines)),
            "text" => r.sheet.texts.extend(free_text(fonts, item, lines)),
            "text_box" => r.sheet.text_boxes.extend(text_box_item(fonts, item, lines)),
            "table" => r.sheet.tables.push(table(fonts, item, lines)),
            "polyline" | "rectangle" | "circle" | "arc" | "bezier" => {
                r.sheet.graphics.extend(graphic(item, head, lines))
            }
            "sheet" => r.sheet.sheets.extend(sheet_symbol(fonts, item)),
            "group" => r.sheet.groups.push(DrawnGroup {
                name: item.arg(0).unwrap_or("").to_string(),
                members: item
                    .child("members")
                    .map(|m| {
                        m.args()
                            .iter()
                            .filter_map(Sexp::text)
                            .map(String::from)
                            .collect()
                    })
                    .unwrap_or_default(),
                uuid: item.value("uuid").unwrap_or("").to_string(),
            }),
            _ => {}
        }
    }
    r
}

fn dir_of(v: (i64, i64)) -> Dir {
    match v {
        (x, _) if x > 0 => Dir::Right,
        (x, _) if x < 0 => Dir::Left,
        (_, y) if y > 0 => Dir::Down,
        _ => Dir::Up,
    }
}

/// The pin as drawn: its text along it by KiCad's rules (name inside the body with an offset, number above the
/// pin; with offset 0 the name above the pin and the number below it)
fn place_pin(
    fonts: &Fonts,
    p: &LibPinDrawing,
    lib: &LibDrawing,
    sym: &RawSymbol,
    t: Transform,
) -> DrawnPin {
    let (dx, dy) = t.apply(p.at);
    let at = Pt::new(sym.at.x + dx, sym.at.y + dy);
    let inward_lib = match p.angle.rem_euclid(360) {
        90 => (0, 1),
        180 => (-1, 0),
        270 => (0, -1),
        _ => (1, 0),
    };
    let outward = dir_of(t.apply(inward_lib)).opposite();
    let mut pin = DrawnPin {
        number: p.number.clone(),
        name: p.name.clone(),
        etype: p.etype,
        at,
        outward,
        length: p.length,
        hidden: p.hidden,
        name_box: None,
        number_box: None,
    };
    if p.hidden {
        return pin;
    }
    let (ox, oy) = outward.step();
    let root = pin.root();
    let middle = Pt::new((root.x + at.x) / 2, (root.y + at.y) / 2);
    let vertical = !outward.is_horizontal();
    let above = VAlign::Bottom;
    let shift = |pos: Pt| {
        if vertical {
            Pt::new(pos.x - PIN_TEXT_GAP, pos.y)
        } else {
            Pt::new(pos.x, pos.y - PIN_TEXT_GAP)
        }
    };
    if let Some(offset) = lib.name_offset.filter(|_| !p.name.is_empty()) {
        pin.name_box = Some(if offset > 0 {
            // Inside the body, running away from the pin
            let start = Pt::new(root.x - ox * offset, root.y - oy * offset);
            let halign = match outward {
                Dir::Left | Dir::Down => HAlign::Left,
                Dir::Right | Dir::Up => HAlign::Right,
            };
            text_box(
                fonts,
                &p.name_markup,
                start,
                vertical,
                &p.name_effects,
                (halign, VAlign::Center),
            )
        } else {
            text_box(
                fonts,
                &p.name_markup,
                shift(middle),
                vertical,
                &p.name_effects,
                (HAlign::Center, above),
            )
        });
    }
    if lib.numbers_shown && !p.number.is_empty() {
        let name_above = lib.name_offset == Some(0) && !p.name.is_empty();
        pin.number_box = Some(if name_above {
            let pos = if vertical {
                Pt::new(middle.x + PIN_TEXT_GAP, middle.y)
            } else {
                Pt::new(middle.x, middle.y + PIN_TEXT_GAP)
            };
            text_box(
                fonts,
                &p.number,
                pos,
                vertical,
                &p.number_effects,
                (HAlign::Center, VAlign::Top),
            )
        } else {
            text_box(
                fonts,
                &p.number,
                shift(middle),
                vertical,
                &p.number_effects,
                (HAlign::Center, above),
            )
        });
    }
    pin
}

/// The field as drawn: its position is on the sheet, its angle and justification relative to the symbol
fn place_field(
    fonts: &Fonts,
    f: &RawField,
    text: String,
    sym: &RawSymbol,
    t: Transform,
) -> DrawnField {
    let (vertical, halign, valign) =
        drawn_align(f.angle, f.effects.halign, f.effects.valign, sym.rotation, t);
    let e = Effects {
        halign,
        valign,
        ..f.effects.clone()
    };
    DrawnField {
        name: f.name.clone(),
        text: make_text(fonts, text, f.at, vertical, &e),
        text_colour: e.colour,
        hidden: f.hidden,
    }
}

/// How a field of a symbol placed with `rotation` and transform `t` is drawn, from its angle and justification in
/// the file: whether it reads vertically, and its alignment on the sheet. The justification follows the side the
/// text's own axes end up on, with the text kept readable.
fn drawn_align(
    angle: i32,
    halign: HAlign,
    valign: VAlign,
    rotation: i32,
    t: Transform,
) -> (bool, HAlign, VAlign) {
    let vertical = is_vertical(angle + rotation);
    let (reading, up) = if is_vertical(angle) {
        ((0, 1), (-1, 0))
    } else {
        ((1, 0), (0, 1))
    };
    let reading = dir_of(t.apply(reading));
    let up = dir_of(t.apply(up));
    let halign = match (halign, matches!(reading, Dir::Left | Dir::Down)) {
        (HAlign::Left, true) => HAlign::Right,
        (HAlign::Right, true) => HAlign::Left,
        (h, _) => h,
    };
    let valign = match (valign, matches!(up, Dir::Right | Dir::Down)) {
        (VAlign::Top, true) => VAlign::Bottom,
        (VAlign::Bottom, true) => VAlign::Top,
        (v, _) => v,
    };
    (vertical, halign, valign)
}

/// The angle and justification a field's file entry needs to be drawn upright, vertically centred, with
/// `halign` on the sheet, on a symbol placed with `rotation` and `mirror`: the inverse of [`drawn_align`]
pub(crate) fn upright_field(rotation: i32, mirror: Option<char>, halign: HAlign) -> (i32, HAlign) {
    let t = Transform::new(rotation, mirror);
    let angle = if is_vertical(rotation) { 90 } else { 0 };
    let file = [HAlign::Left, HAlign::Center, HAlign::Right]
        .into_iter()
        .find(|h| {
            drawn_align(angle, *h, VAlign::Center, rotation, t) == (false, halign, VAlign::Center)
        });
    // Each justification is drawn as itself or as its mirror image, so one of the three always matches
    (
        angle,
        file.expect("a justification draws as each alignment"),
    )
}

/// Places the symbols of a sheet file by what one instance of the sheet resolved, its sheet symbol's fields filled in
pub(crate) fn place(
    fonts: &Fonts,
    raw: RawSheet,
    res: &[SymRes],
    sheet_fields: &[(String, String)],
    file: &str,
) -> SheetGeometry {
    let RawSheet {
        mut sheet,
        libs,
        symbols,
    } = raw;
    sheet.file = file.to_string();
    let none = LibDrawing::default();
    for (i, s) in symbols.iter().enumerate() {
        let lib = libs.get(&s.lib_key).unwrap_or(&none);
        let base = lib
            .extends
            .as_ref()
            .and_then(|e| libs.get(e))
            .filter(|_| lib.graphics.is_empty() && lib.pins.is_empty())
            .unwrap_or(lib);
        let reference = res.get(i).map_or("", |r| r.reference.as_str());
        let unit = res.get(i).map_or(1, |r| r.unit);
        let t = Transform::new(s.rotation, s.mirror);
        let shows = |u: u32, b: u32| (u == 0 || u == unit) && (b == 0 || b == s.body_style);
        let place = |p: (i64, i64)| {
            let (x, y) = t.apply(p);
            Pt::new(s.at.x + x, s.at.y + y)
        };
        let shown_graphics = || base.graphics.iter().filter(|g| shows(g.unit, g.body));
        let body = Rect::around(shown_graphics().flat_map(|g| &g.points).map(|p| place(*p)));
        let shapes = shown_graphics()
            .flat_map(|g| &g.shapes)
            .map(|sh| sh.map(|p| place((p.x, p.y))))
            .collect();
        let pins = base
            .pins
            .iter()
            .filter(|p| shows(p.unit, p.body))
            .map(|p| place_pin(fonts, p, base, s, t))
            .collect();
        let own = s.fields.iter().map(|f| f.name.as_str());
        let filled = |v: &str| super::with_sheet_fields(v, sheet_fields, own.clone());
        let value = s
            .fields
            .iter()
            .find(|f| f.name == "Value")
            .map_or_else(String::new, |f| filled(&f.value));
        let fields = s
            .fields
            .iter()
            .filter(|f| !f.name.starts_with("ki_"))
            .map(|f| {
                let mut text = if f.name == "Reference" && !reference.is_empty() {
                    reference.to_string()
                } else {
                    super::unescape(&filled(&f.value))
                };
                if f.name == "Reference" && lib.units.max(base.units) > 1 {
                    text.push_str(&super::connect::unit_letter(unit));
                }
                if f.show_name {
                    text = format!("{}: {text}", f.name);
                }
                place_field(fonts, f, text, s, t)
            })
            .collect();
        sheet.symbols.push(DrawnSymbol {
            reference: reference.to_string(),
            lib_id: s.lib_id.clone(),
            unit,
            power: lib.power || base.power,
            value: shown(&value),
            at: s.at,
            rotation: s.rotation,
            mirror: s.mirror,
            body,
            shapes,
            colour: base.colour,
            pins,
            fields,
            uuid: s.uuid.clone(),
            line: s.line,
        });
    }
    sheet
}
