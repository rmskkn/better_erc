//! The copper of a board file: the shapes of pads, tracks and vias, the fills of zones, how far apart two of them are,
//! and what lies near a place on the board. A place is an outline of corners, or one point. A zone that was never
//! filled counts by its outline.

use super::lay_12::{TEARDROP, copper_layers, holds, lists};
use draw_check::{Rect, Segment};
use erc_analysis::outline;
use erc_model::footprint::rotate;
use erc_model::layout::{FootprintId, Geom, Layout, Pad, Pt, Shape, Track, Via, Zone};
use erc_model::pt_mm;
use std::f64::consts::TAU;
use std::ops::RangeInclusive;

/// How many straight pieces an arc track is measured with
const ARC_PIECES: u32 = 16;

/// The corner radius of a rounded pad that states none, as a share of its smaller side
const CORNER_RATIO: f64 = 0.25;

/// How far inside its circle the straight edges of a rule area drawn as a circle may run, as a share of the radius
const CIRCLE_SAG: f64 = 0.05;

/// How many edges of an area share a row of its index, about, and the most rows it has
const EDGES_PER_ROW: usize = 4;
const ROWS_MAX: usize = 4096;

/// The longest piece in which the edge of an area is held against another area, nm
const PIECE_NM: f64 = 1_000_000.0;

/// One piece of copper: everything within `radius` of a line through `points`, or of the area they enclose
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Copper {
    pub points: Vec<Pt>,
    pub radius: i64,
    /// The points enclose an area, which is copper too
    pub closed: bool,
}

/// The gap between two pieces of copper, nm, negative where they overlap, and a point on each where it is
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Near {
    pub gap: f64,
    pub from: Pt,
    pub to: Pt,
}

impl Near {
    /// Halfway between the two points
    pub fn middle(&self) -> Pt {
        Segment::new(self.from, self.to).bbox().center()
    }

    /// Two that share the point `at`, with copper of `reach` around their lines
    fn touching(at: Pt, reach: f64) -> Near {
        Near {
            gap: -reach,
            from: at,
            to: at,
        }
    }

    /// The same seen from the other piece
    fn turned(self) -> Near {
        Near {
            from: self.to,
            to: self.from,
            ..self
        }
    }
}

impl Copper {
    fn line(points: Vec<Pt>, radius: i64) -> Copper {
        Copper {
            points,
            radius,
            closed: false,
        }
    }

    /// A via's ring, its hole counted as copper
    pub fn via(via: &Via) -> Copper {
        Copper::line(vec![via.at], via.size / 2)
    }

    pub fn track(track: &Track) -> Copper {
        let points = match track.mid {
            Some(mid) => arc(track.start, mid, track.end),
            None => vec![track.start, track.end],
        };
        Copper::line(points, track.width / 2)
    }

    /// The area inside an outline
    pub fn area(points: Vec<Pt>) -> Copper {
        Copper {
            points,
            radius: 0,
            closed: true,
        }
    }

    /// The line a track is drawn along, without its width
    pub fn centreline(&self) -> Copper {
        Copper::line(self.points.clone(), 0)
    }

    /// The box around it; `None` for an outline without points
    pub fn bbox(&self) -> Option<Rect> {
        Some(Rect::around(self.points.iter().copied())?.grown(self.radius))
    }

    fn edges(&self) -> Vec<Segment> {
        let mut edges: Vec<Segment> = self
            .points
            .windows(2)
            .map(|p| Segment::new(p[0], p[1]))
            .collect();
        if let (Some(first), Some(last)) = (self.points.first(), self.points.last())
            && (self.closed || edges.is_empty())
        {
            edges.push(Segment::new(*last, *first));
        }
        edges
    }

    /// Where the two come closest; `None` for an outline without points
    pub fn nearest(&self, other: &Copper) -> Option<Near> {
        let reach = (self.radius + other.radius) as f64;
        let (mine, theirs) = (*self.points.first()?, *other.points.first()?);
        if self.closed && holds(&self.points, theirs) {
            return Some(Near::touching(theirs, reach));
        }
        if other.closed && holds(&other.points, mine) {
            return Some(Near::touching(mine, reach));
        }
        closest(&self.edges(), &other.edges(), reach)
    }

    /// Points along its rim, no farther apart than `pitch` nm, with some inside it
    fn rim(&self, pitch: f64) -> Vec<Pt> {
        let radius = self.radius as f64;
        let turn = (TAU * radius / pitch).ceil().max(1.0) as u32;
        let shifted =
            |p: Pt, x: f64, y: f64| Pt::new(p.x + x.round() as i64, p.y + y.round() as i64);
        let mut out = Vec::new();
        for p in &self.points {
            out.extend((0..turn).map(|i| {
                let a = TAU * f64::from(i) / f64::from(turn);
                shifted(*p, radius * a.cos(), radius * a.sin())
            }));
        }
        for edge in self.edges() {
            let length = super::distance(edge.a, edge.b);
            if length == 0.0 {
                continue;
            }
            let (x, y) = (
                (edge.a.y - edge.b.y) as f64 / length * radius,
                (edge.b.x - edge.a.x) as f64 / length * radius,
            );
            for piece in pieces(edge, pitch) {
                out.extend([shifted(piece.a, x, y), shifted(piece.a, -x, -y)]);
            }
        }
        out
    }
}

/// Where two sets of lines come closest, with copper of `reach` nm around the two together
fn closest(mine: &[Segment], others: &[Segment], reach: f64) -> Option<Near> {
    let mut best: Option<Near> = None;
    for a in mine {
        for b in others {
            if a.crosses(*b) {
                return Some(Near::touching(crossing(*a, *b), reach));
            }
            for (from, to) in [
                (a.a, foot(*b, a.a)),
                (a.b, foot(*b, a.b)),
                (foot(*a, b.a), b.a),
                (foot(*a, b.b), b.b),
            ] {
                let gap = super::distance(from, to) - reach;
                if best.is_none_or(|n| gap < n.gap) {
                    best = Some(Near { gap, from, to });
                }
            }
        }
    }
    best
}

/// A segment cut into equal pieces, none longer than `longest` nm
fn pieces(s: Segment, longest: f64) -> impl Iterator<Item = Segment> {
    let count = (super::distance(s.a, s.b) / longest).ceil().max(1.0) as u32;
    let cut = move |i: u32| at(s, f64::from(i) / f64::from(count));
    (0..count).map(move |i| Segment::new(cut(i), cut(i + 1)))
}

/// An area with many corners, such as the fill of a zone. Its edges are kept by the rows across it that they run
/// through, so that a look at one place reads few of them.
pub(super) struct Area {
    edges: Vec<Segment>,
    /// By row from the top: which edges
    rows: Vec<Vec<usize>>,
    /// The height of a row, nm
    pitch: i64,
    bbox: Rect,
}

impl Area {
    /// `None` for an outline without corners
    pub fn new(corners: Vec<Pt>) -> Option<Area> {
        let bbox = Rect::around(corners.iter().copied())?;
        let edges = Copper::area(corners).edges();
        let rows = (edges.len() / EDGES_PER_ROW).clamp(1, ROWS_MAX);
        let mut area = Area {
            edges: Vec::new(),
            rows: vec![Vec::new(); rows],
            pitch: bbox.height() / rows as i64 + 1,
            bbox,
        };
        for (i, edge) in edges.iter().enumerate() {
            let across = area.rows_across(edge.bbox());
            for row in &mut area.rows[across] {
                row.push(i);
            }
        }
        area.edges = edges;
        Some(area)
    }

    pub fn bbox(&self) -> Rect {
        self.bbox
    }

    fn rows_across(&self, place: Rect) -> RangeInclusive<usize> {
        let last = self.rows.len() as i64 - 1;
        let row = |y: i64| ((y - self.bbox.min.y) / self.pitch).clamp(0, last) as usize;
        row(place.min.y)..=row(place.max.y)
    }

    /// The edges in the rows across a place; one that runs through several rows comes more than once
    fn edges_across(&self, place: Rect) -> impl Iterator<Item = Segment> + '_ {
        self.rows[self.rows_across(place)]
            .iter()
            .flatten()
            .map(move |i| self.edges[*i])
    }

    /// Whether `at` is inside (an even-odd count of the edges to its right)
    pub fn holds(&self, at: Pt) -> bool {
        let right = |e: &Segment| {
            (e.a.y > at.y) != (e.b.y > at.y) && {
                let along = (at.y - e.a.y) as f64 / (e.b.y - e.a.y) as f64;
                (at.x as f64) < e.a.x as f64 + along * (e.b.x - e.a.x) as f64
            }
        };
        self.bbox.contains(at) && self.edges_across(Rect::of(at, at)).filter(right).count() % 2 == 1
    }

    /// Where a piece of copper comes closest to the area, when it is no farther from it than `within` nm
    pub fn nearest(&self, copper: &Copper, within: f64) -> Option<Near> {
        let around = copper.bbox()?.grown(within.max(0.0).ceil() as i64);
        if !self.bbox.touches(around) {
            return None;
        }
        let reach = copper.radius as f64;
        let (mine, theirs) = (*copper.points.first()?, self.edges.first()?.a);
        if self.holds(mine) {
            return Some(Near::touching(mine, reach));
        }
        if copper.closed && holds(&copper.points, theirs) {
            return Some(Near::touching(theirs, reach));
        }
        let near: Vec<Segment> = self
            .edges_across(around)
            .filter(|e| e.bbox().touches(around))
            .collect();
        closest(&copper.edges(), &near, reach).filter(|n| n.gap <= within)
    }

    /// Where the pieces of an item come closest to the area, when that is within `within` nm
    pub fn nearest_of(&self, copper: &[Copper], within: f64) -> Option<Near> {
        copper
            .iter()
            .filter_map(|c| self.nearest(c, within))
            .min_by(|a, b| a.gap.total_cmp(&b.gap))
    }

    /// Where two areas come closest, when that is within `within` nm, among the places that are `clear`. The first
    /// point is on this area.
    pub fn nearest_area(
        &self,
        other: &Area,
        within: f64,
        clear: &dyn Fn(&Near) -> bool,
    ) -> Option<Near> {
        if self.bbox.separation(other.bbox) as f64 > within {
            return None;
        }
        if other.edges.len() < self.edges.len() {
            let turned = |n: &Near| clear(&n.turned());
            return other.nearest_area(self, within, &turned).map(Near::turned);
        }
        let start = other.edges.first()?.a;
        if self.holds(start) {
            return Some(Near::touching(start, 0.0));
        }
        let mut best: Option<Near> = None;
        let mut limit = within;
        for edge in &self.edges {
            let reach = limit.ceil() as i64;
            if !edge.bbox().grown(reach).touches(other.bbox) {
                continue;
            }
            for piece in pieces(*edge, PIECE_NM) {
                let line = Copper::line(vec![piece.a, piece.b], 0);
                let near = other.nearest(&line, limit).filter(|n| clear(n));
                if let Some(near) = near
                    && best.is_none_or(|b| near.gap < b.gap)
                {
                    limit = near.gap;
                    best = Some(near);
                }
            }
            if limit <= 0.0 {
                break;
            }
        }
        best
    }

    /// How far the part of an item that lies in the area reaches, nm, within two steps of `pitch`: the width of the
    /// joint where an item only touches the area
    pub fn span(&self, copper: &[Copper], pitch: f64) -> f64 {
        let inside = copper
            .iter()
            .flat_map(|c| c.rim(pitch))
            .filter(|p| self.holds(*p));
        Rect::around(inside).map_or(0.0, |r| super::distance(r.min, r.max))
    }
}

/// Copper of a zone on one layer: one polygon of its fill, or its outline where the zone was never filled
pub(super) struct Pour<'l> {
    pub zone: &'l Zone,
    pub layer: &'l str,
    /// The area is the fill, not the outline
    pub filled: bool,
    pub area: Area,
}

/// What the zones of a board pour on its copper layers, rule areas left out
pub(super) fn pours(layout: &Layout) -> Vec<Pour<'_>> {
    let layers = stack(layout);
    let mut out = Vec::new();
    for zone in all_zones(layout).filter(|z| z.keepout.is_empty()) {
        let copper = zone.fills.iter().filter(|f| f.layer.ends_with(".Cu"));
        out.extend(copper.filter_map(|fill| {
            Some(Pour {
                zone,
                layer: &fill.layer,
                filled: true,
                area: Area::new(fill.corners().collect())?,
            })
        }));
        if zone.fills.is_empty() {
            let on = layers.iter().filter(|l| lists(&zone.layers, l));
            out.extend(on.filter_map(|layer| {
                Some(Pour {
                    zone,
                    layer,
                    filled: false,
                    area: Area::new(zone.outline.clone())?,
                })
            }));
        }
    }
    out
}

/// The zones of the board and those that footprints bring
fn all_zones(layout: &Layout) -> impl Iterator<Item = &Zone> {
    let brought = layout.footprints.iter().flat_map(|f| &f.zones);
    layout.zones.iter().chain(brought)
}

/// Where the pieces of two items come closest
pub(super) fn nearest(a: &[Copper], b: &[Copper]) -> Option<Near> {
    a.iter()
        .flat_map(|x| b.iter().filter_map(|y| x.nearest(y)))
        .min_by(|x, y| x.gap.total_cmp(&y.gap))
}

/// The box around the pieces of an item
pub(super) fn bbox(copper: &[Copper]) -> Option<Rect> {
    copper
        .iter()
        .filter_map(Copper::bbox)
        .reduce(|a, b| a.union(b))
}

/// The point of `s` nearest to `p`
fn foot(s: Segment, p: Pt) -> Pt {
    let (dx, dy) = ((s.b.x - s.a.x) as f64, (s.b.y - s.a.y) as f64);
    let length = dx * dx + dy * dy;
    if length == 0.0 {
        return s.a;
    }
    let along = ((p.x - s.a.x) as f64 * dx + (p.y - s.a.y) as f64 * dy) / length;
    at(s, along.clamp(0.0, 1.0))
}

/// Where two segments that cross meet
fn crossing(s: Segment, o: Segment) -> Pt {
    let side = |p: Pt| {
        (o.b.x - o.a.x) as f64 * (p.y - o.a.y) as f64
            - (o.b.y - o.a.y) as f64 * (p.x - o.a.x) as f64
    };
    let (a, b) = (side(s.a), side(s.b));
    at(s, a / (a - b))
}

/// The point of `s` at `share` of its length
fn at(s: Segment, share: f64) -> Pt {
    let along = |a: i64, b: i64| a + ((b - a) as f64 * share).round() as i64;
    Pt::new(along(s.a.x, s.b.x), along(s.a.y, s.b.y))
}

/// Points along the arc from `start` through `mid` to `end`
fn arc(start: Pt, mid: Pt, end: Pt) -> Vec<Pt> {
    // From the start, so that the squares keep their digits
    let from_start = |p: Pt| ((p.x - start.x) as f64, (p.y - start.y) as f64);
    let ((mx, my), (ex, ey)) = (from_start(mid), from_start(end));
    let twice = 2.0 * (mx * ey - ex * my);
    if twice.abs() < 1.0 {
        return vec![start, mid, end];
    }
    let (m2, e2) = (mx * mx + my * my, ex * ex + ey * ey);
    let (cx, cy) = ((ey * m2 - my * e2) / twice, (mx * e2 - ex * m2) / twice);
    let radius = cx.hypot(cy);
    let angle = |x: f64, y: f64| (y - cy).atan2(x - cx);
    let first = angle(0.0, 0.0);
    let (to_mid, to_end) = (
        (angle(mx, my) - first).rem_euclid(TAU),
        (angle(ex, ey) - first).rem_euclid(TAU),
    );
    let sweep = if to_mid < to_end {
        to_end
    } else {
        to_end - TAU
    };
    let mut points = vec![start];
    points.extend((1..ARC_PIECES).map(|i| {
        let a = first + sweep * f64::from(i) / f64::from(ARC_PIECES);
        Pt::new(
            start.x + (cx + radius * a.cos()).round() as i64,
            start.y + (cy + radius * a.sin()).round() as i64,
        )
    }));
    points.push(end);
    points
}

/// The outlines of a pad's copper: its shape, then the closed shapes of a custom pad, with straight edges for curves
pub(super) fn pad_outlines(pad: &Pad) -> Vec<Vec<Pt>> {
    let corner = |[x, y]: [f64; 2]| pt_mm(x, y);
    outline::pad_copper(pad)
        .into_iter()
        .map(|outline| outline.into_iter().map(corner).collect())
        .collect()
}

/// The copper of a pad. Of a padstack it is the shape the pad states for all layers, and the arcs and curves of a
/// custom pad are left out: [`measured_copper`] gives neither.
pub(super) fn pad_copper(pad: &Pad) -> Vec<Copper> {
    let offset = pad.details.drill_offset.unwrap_or_default();
    let place = |p: Pt| {
        let turned = rotate(Pt::new(p.x + offset.x, p.y + offset.y), pad.rotation);
        Pt::new(pad.at.x + turned.x, pad.at.y + turned.y)
    };
    let (w, h) = (pad.size.x / 2, pad.size.y / 2);
    let small = w.min(h);
    // The rectangle with its corners rounded by `radius`, or the line or point it shrinks to
    let rounded = |radius: i64| {
        let (a, b) = (w - radius, h - radius);
        if a == 0 || b == 0 {
            return Copper::line(vec![place(Pt::new(-a, -b)), place(Pt::new(a, b))], radius);
        }
        Copper {
            points: vec![
                place(Pt::new(-a, -b)),
                place(Pt::new(a, -b)),
                place(Pt::new(a, b)),
                place(Pt::new(-a, b)),
            ],
            radius,
            closed: true,
        }
    };
    let round_anchor = pad.details.anchor.as_deref() == Some("circle");
    let shape = match pad.shape.as_str() {
        "circle" => Some(Copper::line(vec![place(Pt::new(0, 0))], w)),
        "custom" if round_anchor => Some(Copper::line(vec![place(Pt::new(0, 0))], w)),
        "oval" => Some(rounded(small)),
        "roundrect" => {
            let ratio = pad.details.roundrect_rratio.unwrap_or(CORNER_RATIO);
            let radius = (2.0 * small as f64 * ratio.clamp(0.0, 0.5)).round() as i64;
            Some(rounded(radius.min(small)))
        }
        _ => pad_outlines(pad).into_iter().next().map(Copper::area),
    };
    let drawn = pad.primitives.iter().filter_map(|s| primitive(s, &place));
    shape.into_iter().chain(drawn).collect()
}

/// The copper of a pad where [`pad_copper`] is all of it; `None` for a pad with a shape per layer or drawn with arcs
pub(super) fn measured_copper(pad: &Pad) -> Option<Vec<Copper>> {
    let curved = |s: &Shape| matches!(s.geom, Geom::Arc { .. } | Geom::Bezier(_));
    let whole = pad.details.padstack.is_none() && !pad.primitives.iter().any(curved);
    whole.then(|| pad_copper(pad))
}

/// A shape of a custom pad, put on the board by `place`
fn primitive(shape: &Shape, place: &dyn Fn(Pt) -> Pt) -> Option<Copper> {
    let half = shape.width / 2;
    match &shape.geom {
        Geom::Line(a, b) => Some(Copper::line(vec![place(*a), place(*b)], half)),
        Geom::Rect(a, b) => Some(Copper {
            points: [*a, Pt::new(b.x, a.y), *b, Pt::new(a.x, b.y)]
                .map(place)
                .to_vec(),
            radius: half,
            closed: true,
        }),
        Geom::Circle { center, radius } => Some(Copper::line(vec![place(*center)], radius + half)),
        Geom::Poly(points) => Some(Copper {
            points: points.iter().map(|p| place(*p)).collect(),
            radius: half,
            closed: true,
        }),
        Geom::Arc { .. } | Geom::Bezier(_) => None,
    }
}

/// How deep a copper layer is in the stack: 0 at the top, the bottom last. `None` for another layer.
pub(super) fn depth(layer: &str) -> Option<u32> {
    match layer {
        "F.Cu" => Some(0),
        "B.Cu" => Some(u32::MAX),
        _ => layer.strip_prefix("In")?.strip_suffix(".Cu")?.parse().ok(),
    }
}

/// Whether a via has copper on a layer: one of the two it joins or one between them
pub(super) fn via_on(via: &Via, layer: &str) -> bool {
    let ends: Vec<u32> = via.layers.iter().filter_map(|l| depth(l)).collect();
    let (Some(top), Some(bottom), Some(at)) = (ends.iter().min(), ends.iter().max(), depth(layer))
    else {
        return false;
    };
    (*top..=*bottom).contains(&at)
}

/// Which items hang together, by index
pub(super) struct Groups(Vec<usize>);

impl Groups {
    /// `count` items, each on its own
    pub fn new(count: usize) -> Groups {
        Groups((0..count).collect())
    }

    /// The item a group is named by, its lowest
    pub fn of(&mut self, mut item: usize) -> usize {
        while self.0[item] != item {
            self.0[item] = self.0[self.0[item]];
            item = self.0[item];
        }
        item
    }

    pub fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.of(a), self.of(b));
        self.0[a.max(b)] = a.min(b);
    }
}

/// The distance between a place and the pieces of an item, 0 where they meet
fn place_gap(place: &[Pt], copper: &[Copper]) -> f64 {
    let place = Copper::area(place.to_vec());
    nearest(&[place], copper).map_or(f64::INFINITY, |n| n.gap.max(0.0))
}

/// The distance between the copper of two pads
pub(crate) fn pads_gap(a: &Pad, b: &Pad) -> f64 {
    nearest(&pad_copper(a), &pad_copper(b)).map_or(f64::INFINITY, |n| n.gap.max(0.0))
}

/// The copper layers from the top of the board to the bottom
pub(super) fn stack(layout: &Layout) -> Vec<&str> {
    let mut layers: Vec<&str> = copper_layers(layout).into_iter().collect();
    layers.sort_by_key(|l| depth(l).unwrap_or(u32::MAX - 1));
    layers
}

/// The tracks on a layer closer than `within` to a place
pub(super) fn tracks<'l>(
    layout: &'l Layout,
    layer: &str,
    place: &[Pt],
    within: f64,
) -> impl Iterator<Item = &'l Track> {
    layout
        .tracks
        .iter()
        .filter(move |t| t.layer == layer && place_gap(place, &[Copper::track(t)]) < within)
}

/// The vias closer than `within` to a place, on whatever layers
pub(super) fn vias<'l>(
    layout: &'l Layout,
    place: &[Pt],
    within: f64,
) -> impl Iterator<Item = &'l Via> {
    layout
        .vias
        .iter()
        .filter(move |v| place_gap(place, &[Copper::via(v)]) < within)
}

/// The pads of the other footprints on a layer closer than `within` to a place
pub(super) fn pads<'l, 'p>(
    layout: &'l Layout,
    own: FootprintId,
    layer: &'p str,
    place: &'p [Pt],
    within: f64,
) -> impl Iterator<Item = &'l Pad> {
    layout.pads.iter().filter(move |p| {
        p.footprint != own
            && p.kind != "np_thru_hole"
            && lists(&p.layers, layer)
            && place_gap(place, &pad_copper(p)) < within
    })
}

/// The pours on a layer closer than `within` to a place, teardrops left out. Of a zone that was never filled that is
/// its outline, and none where a rule area keeps the pour out of all of the place.
pub(super) fn poured<'p, 'l>(
    layout: &Layout,
    pours: &'p [Pour<'l>],
    layer: &str,
    place: &[Pt],
    within: f64,
) -> Vec<&'p Pour<'l>> {
    let kept_out =
        all_zones(layout).any(|z| lists(&z.layers, layer) && keeps_pour_out(z, place, within));
    let place = Copper::area(place.to_vec());
    pours
        .iter()
        .filter(|p| {
            p.layer == layer
                && (p.filled || !kept_out)
                && !is_teardrop(p.zone)
                && p.area
                    .nearest(&place, within)
                    .is_some_and(|n| n.gap < within)
        })
        .collect()
}

/// Whether KiCad made the zone for a teardrop
pub(super) fn is_teardrop(zone: &Zone) -> bool {
    zone.name
        .as_deref()
        .is_some_and(|n| n.starts_with(TEARDROP))
}

/// Whether a zone is a rule area without copper pour that covers a place and `within` around it
fn keeps_pour_out(zone: &Zone, place: &[Pt], within: f64) -> bool {
    let no_pour = zone
        .keepout
        .iter()
        .any(|(what, rule)| what == "copperpour" && rule == "not_allowed");
    no_pour
        && place.iter().all(|p| holds(&zone.outline, *p))
        && Copper::area(zone.outline.clone()).edges().iter().all(|e| {
            place
                .iter()
                .all(|p| e.distance_to(*p) >= within * (1.0 - CIRCLE_SAG))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(ends: [(f64, f64); 2], mid: Option<(f64, f64)>) -> Copper {
        Copper::track(&Track {
            layer: "F.Cu".into(),
            start: pt_mm(ends[0].0, ends[0].1),
            mid: mid.map(|(x, y)| pt_mm(x, y)),
            end: pt_mm(ends[1].0, ends[1].1),
            width: 200_000,
            net_name: None,
        })
    }

    #[test]
    fn gaps_and_where_they_are() {
        let level = track([(0.0, 0.0), (10.0, 0.0)], None);
        let beside = level
            .nearest(&track([(12.0, 0.0), (15.0, 3.0)], None))
            .unwrap();
        assert!((beside.gap - 1_800_000.0).abs() < 1.0, "{beside:?}");
        assert_eq!(beside.middle(), pt_mm(11.0, 0.0));
        let across = level
            .nearest(&track([(5.0, -5.0), (5.0, 5.0)], None))
            .unwrap();
        assert!((across.gap + 200_000.0).abs() < 1.0, "{across:?}");
        assert_eq!(across.from, pt_mm(5.0, 0.0));
        let square = Copper::area(vec![
            pt_mm(-1.0, -1.0),
            pt_mm(20.0, -1.0),
            pt_mm(20.0, 1.0),
            pt_mm(-1.0, 1.0),
        ]);
        assert!(square.nearest(&level).unwrap().gap < 0.0);
        assert!(Copper::area(Vec::new()).nearest(&level).is_none());
    }

    #[test]
    fn arcs_bulge() {
        // Half a circle of radius 5 mm about 5,0, through 5,-5
        let half = track([(0.0, 0.0), (10.0, 0.0)], Some((5.0, -5.0)));
        let centre = track([(5.0, 0.0), (5.0, 0.0)], None);
        let gap = half.nearest(&centre).unwrap().gap;
        assert!((gap - 4_800_000.0).abs() < 30_000.0, "{gap}");
        assert!(half.bbox().unwrap().min.y < -5_000_000);
        assert!(half.bbox().unwrap().max.y < 200_000);
    }

    #[test]
    fn vias_by_layer() {
        let via = |layers: [&str; 2]| Via {
            at: pt_mm(0.0, 0.0),
            size: 600_000,
            drill: 300_000,
            layers: layers.map(String::from).to_vec(),
            kind: "through".into(),
            net_name: None,
        };
        assert!(via_on(&via(["F.Cu", "B.Cu"]), "In3.Cu"));
        assert!(via_on(&via(["F.Cu", "In1.Cu"]), "In1.Cu"));
        assert!(!via_on(&via(["F.Cu", "In1.Cu"]), "In2.Cu"));
        assert!(!via_on(&via(["F.Cu", "B.Cu"]), "F.Mask"));
    }

    #[test]
    fn groups_join() {
        let mut groups = Groups::new(4);
        groups.join(3, 1);
        groups.join(1, 2);
        assert_eq!([0, 1, 2, 3].map(|i| groups.of(i)), [0, 1, 1, 1]);
    }

    fn square(x: f64, y: f64, half: f64) -> Vec<Pt> {
        vec![
            pt_mm(x - half, y - half),
            pt_mm(x + half, y - half),
            pt_mm(x + half, y + half),
            pt_mm(x - half, y + half),
        ]
    }

    #[test]
    fn gaps_to_a_place() {
        let to = |place: &[Pt], other: &[Pt]| place_gap(place, &[Copper::area(other.to_vec())]);
        let a = square(0.0, 0.0, 2.0);
        assert!((to(&a, &square(5.0, 0.0, 1.0)) - 2e6).abs() < 1.0);
        // Inside, either way round, and crossing without a corner inside
        assert!(to(&a, &square(0.0, 0.0, 1.0)) == 0.0);
        assert!(to(&square(0.0, 0.0, 1.0), &a) == 0.0);
        let bar = [
            pt_mm(-5.0, -0.5),
            pt_mm(5.0, -0.5),
            pt_mm(5.0, 0.5),
            pt_mm(-5.0, 0.5),
        ];
        assert!(to(&a, &bar) == 0.0);
        assert!((to(&[pt_mm(0.0, 5.0)], &a) - 3e6).abs() < 1.0);
    }

    /// A 40 by 40 mm area about 0,0 with a hole of 10 by 10 mm in it, joined to the left edge by a slit, and with
    /// teeth along its right edge
    fn holed() -> Area {
        let mut corners = vec![
            pt_mm(-20.0, 0.0),
            pt_mm(-5.0, 0.0),
            pt_mm(-5.0, 5.0),
            pt_mm(5.0, 5.0),
            pt_mm(5.0, -5.0),
            pt_mm(-5.0, -5.0),
            pt_mm(-5.0, 0.0),
            pt_mm(-20.0, 0.0),
            pt_mm(-20.0, -20.0),
            pt_mm(20.0, -20.0),
        ];
        corners.extend((0..400).map(|i| {
            let x = if i % 2 == 0 { 20.0 } else { 19.95 };
            pt_mm(x, -20.0 + 0.1 * f64::from(i))
        }));
        corners.extend([pt_mm(20.0, 20.0), pt_mm(-20.0, 20.0)]);
        Area::new(corners).unwrap()
    }

    #[test]
    fn areas_with_holes() {
        let area = holed();
        assert!(area.rows.len() > 50);
        for (x, y, inside) in [
            (-10.0, 3.0, true),
            (10.0, 0.0, true),
            (0.0, 0.0, false),
            (0.0, 7.0, true),
            (21.0, 0.0, false),
        ] {
            assert_eq!(area.holds(pt_mm(x, y)), inside, "{x},{y}");
        }
        // From the middle of the hole, and from outside: 1 mm to the teeth, less half the width of the track
        let dot = track([(0.0, 0.0), (0.0, 0.0)], None);
        assert!((area.nearest(&dot, 6e6).unwrap().gap - 4.9e6).abs() < 1.0);
        assert!(area.nearest(&dot, 4e6).is_none());
        let beside = track([(21.0, 0.0), (30.0, 0.0)], None);
        assert!((area.nearest(&beside, 2e6).unwrap().gap - 0.9e6).abs() < 1.0);
    }

    #[test]
    fn joints_with_an_area() {
        let area = holed();
        // A track that ends 0.05 mm into the hole's edge, one along the edge, and one that goes on
        let span = |ends: [(f64, f64); 2]| area.span(&[track(ends, None)], 10_000.0) / 1e6;
        let end = span([(0.0, 0.0), (4.95, 0.0)]);
        assert!((0.12..0.22).contains(&end), "{end}");
        assert!(span([(4.95, -3.0), (4.95, 3.0)]) > 5.9);
        assert!(span([(0.0, 0.0), (0.0, 3.0)]) == 0.0);
    }

    #[test]
    fn between_two_areas() {
        let area = holed();
        let other = Area::new(square(0.0, 0.0, 2.0)).unwrap();
        let any = |_: &Near| true;
        let near = area.nearest_area(&other, 5e6, &any).unwrap();
        assert!((near.gap - 3e6).abs() < 1.0, "{near:?}");
        assert!(
            near.from.x.abs().max(near.from.y.abs()) == 5_000_000,
            "{near:?}"
        );
        assert!(area.nearest_area(&other, 2e6, &any).is_none());
        // The places on the right do not count, and none at all
        let left = |n: &Near| n.from.x < 0 && n.from.y.abs() < 2_000_000;
        assert_eq!(
            area.nearest_area(&other, 5e6, &left).unwrap().from.x,
            -5_000_000
        );
        assert!(area.nearest_area(&other, 5e6, &|_: &Near| false).is_none());
        let inside = Area::new(square(10.0, 0.0, 1.0)).unwrap();
        assert!(area.nearest_area(&inside, 1.0, &any).unwrap().gap <= 0.0);
    }

    #[test]
    fn rule_areas() {
        let zone = Zone {
            name: None,
            net_name: None,
            layers: vec!["F.Cu".into()],
            outline: square(0.0, 0.0, 3.5),
            priority: 0,
            connect_pads: "thermal".into(),
            clearance: None,
            min_thickness: None,
            thermal_gap: None,
            thermal_bridge_width: None,
            keepout: vec![("copperpour".into(), "not_allowed".into())],
            filled: false,
            fills: Vec::new(),
        };
        let centre = [pt_mm(0.0, 0.0)];
        assert!(keeps_pour_out(&zone, &centre, 3.5e6));
        assert!(!keeps_pour_out(&zone, &centre, 4.5e6));
    }
}
