//! Pin-1 and polarity marks, for `LAY-6` and `LIB-9`. A mark is what makes a drawing look different when the part is
//! turned the other ways it fits its pads: a dot, a longer line, a bar at one end, a `1` or `+`. A part that fits its
//! pads one way only, or whose nets stay the same when it is turned, needs no mark.

use super::{on_layer, prefix};
use erc_analysis::outline::shape_points;
use erc_analysis::package::inside;
use erc_model::footprint::rotate;
use erc_model::geometry::{Rect, Segment};
use erc_model::layout::{BoardText, Footprint, Geom, Layout, Pad, Pt, Shape};
use erc_model::{PartClass, class::DiodeKind, pt_mm};

/// How far two pads or their sizes may differ and still be alike, nm
const PADS_ALIKE_NM: i64 = 100_000;

/// The distance between two places a drawn line is looked at, nm
const STEP_NM: f64 = 100_000.0;

/// How far silk must stand off the turned silk to show which way round the part is, nm: less is lost in print
const SILK_OFFSET_NM: f64 = 150_000.0;

/// The same for the fab layer, which is read in a drawing and not on the board, nm
const FAB_OFFSET_NM: f64 = 50_000.0;

/// How far from its turned place the same text counts as the same mark, nm
const TEXT_OFFSET_NM: f64 = 300_000.0;

/// The longest text that is a mark (`1`, `+`, `A1`) and no name, characters
const TEXT_LEN_MAX: usize = 3;

/// How far from the pads a line of the board's own silk may be and still mark the part, nm
const BOARD_LINE_REACH_NM: i64 = 1_000_000;

/// The same for a text of the board, nm
const BOARD_TEXT_REACH_NM: i64 = 2_000_000;

/// Whether a part of this class works one way round only and its orientation is worth a mark. A TVS that may be
/// bidirectional is left out.
pub(crate) fn has_orientation(class: PartClass) -> bool {
    match class {
        PartClass::Diode { kind } => !matches!(
            kind,
            Some(DiodeKind::Tvs {
                bidirectional: None | Some(true)
            })
        ),
        PartClass::Capacitor { polarized } => polarized,
        PartClass::Battery | PartClass::SolidStateRelay => true,
        _ => class.is_ic() || class.is_transistor() || class.is_connector(),
    }
}

/// What the mark of a part of this class is called
pub(crate) fn mark_name(class: PartClass) -> &'static str {
    if class.is_diode() || class.is_capacitor() || class == PartClass::Battery {
        "polarity mark"
    } else {
        "pin-1 mark"
    }
}

/// The corners a shape is drawn through, a closed one back to its first
pub(super) fn polyline(geom: &Geom) -> Vec<Pt> {
    let (points, closed) = shape_points(geom);
    let mut line: Vec<Pt> = points.into_iter().map(|[x, y]| pt_mm(x, y)).collect();
    if closed {
        line.extend(line.first().copied());
    }
    line
}

/// Places along a line, at most `step` nm apart
pub(super) fn places(line: &[Pt], step: f64) -> Vec<Pt> {
    let mut out: Vec<Pt> = line.first().copied().into_iter().collect();
    for ends in line.windows(2) {
        let (a, b) = (ends[0], ends[1]);
        let pieces = (super::distance(a, b) / step).ceil().max(1.0);
        let at =
            |from: i64, to: i64, i: f64| from + ((to - from) as f64 * i / pieces).round() as i64;
        out.extend(
            (1..=pieces as i64).map(|i| Pt::new(at(a.x, b.x, i as f64), at(a.y, b.y, i as f64))),
        );
    }
    out
}

/// Lines and short texts drawn on one layer
#[derive(Clone, Default)]
pub(crate) struct Drawn {
    lines: Vec<Vec<Pt>>,
    texts: Vec<(Pt, String)>,
}

impl Drawn {
    pub(crate) fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.texts.is_empty()
    }

    fn with(&self, other: Drawn) -> Drawn {
        let mut both = self.clone();
        both.lines.extend(other.lines);
        both.texts.extend(other.texts);
        both
    }
}

/// The places that differ from the drawing turned, for each turn of the part that fits its pads
pub(crate) struct Marks(Vec<Vec<Pt>>);

impl Marks {
    /// Whether what `seen` lets through still tells every turn from the right way round
    pub(crate) fn shown(&self, seen: impl Fn(Pt) -> bool) -> bool {
        self.0.iter().all(|turn| turn.iter().any(|p| seen(*p)))
    }

    /// Every place that differs
    pub(super) fn places(&self) -> impl Iterator<Item = Pt> + '_ {
        self.0.iter().flatten().copied()
    }
}

/// A placed footprint whose pads also take the part turned, with other nets on its pins
pub(crate) struct Turnable<'l> {
    layout: &'l Layout,
    f: &'l Footprint,
    /// The middle of the pads
    centre: Pt,
    /// The box around the pads
    pads: Rect,
    /// The box the part's body covers, in the footprint's own frame
    body: Option<Rect>,
    /// The turns that fit, degrees
    turns: Vec<f64>,
}

/// Half the width and height of the box around a pad turned by `turn` degrees more
fn half_box(pad: &Pad, turn: f64) -> Pt {
    let (w, h) = (pad.size.x / 2, pad.size.y / 2);
    let corners = [Pt::new(w, h), Pt::new(w, -h)].map(|c| rotate(c, pad.rotation + turn));
    let [a, b] = corners;
    Pt::new(a.x.abs().max(b.x.abs()), a.y.abs().max(b.y.abs()))
}

fn alike(a: Pt, b: Pt) -> bool {
    (a.x - b.x).abs() <= PADS_ALIKE_NM && (a.y - b.y).abs() <= PADS_ALIKE_NM
}

/// The pads and pegs that decide how a part fits: those on its side, without the vias inside a larger pad
fn fitting_pads<'l>(layout: &'l Layout, f: &'l Footprint) -> Vec<&'l Pad> {
    let area = |p: &Pad| p.size.x * p.size.y;
    let all: Vec<&Pad> = f
        .pads
        .iter()
        .map(|id| layout.pad(*id))
        .filter(|p| on_layer(p, f.side, "Cu"))
        .collect();
    all.iter()
        .copied()
        .filter(|p| !all.iter().any(|q| area(q) > area(p) && inside(q, p.at)))
        .collect()
}

/// `p` turned by `deg` about `centre`
fn turned(p: Pt, centre: Pt, deg: f64) -> Pt {
    let r = rotate(Pt::new(p.x - centre.x, p.y - centre.y), deg);
    Pt::new(r.x + centre.x, r.y + centre.y)
}

/// Whether the part turned by `deg` still fits its pads, and at least one pad gets another net (another number,
/// where the board names no net)
fn fits_turned(pads: &[&Pad], centre: Pt, deg: f64) -> bool {
    let mut other_net = false;
    for p in pads {
        let (at, half) = (turned(p.at, centre, deg), half_box(p, deg));
        let Some(under) = pads.iter().find(|q| {
            alike(q.at, at)
                && alike(half_box(q, 0.0), half)
                && q.shape == p.shape
                && q.kind == p.kind
        }) else {
            return false;
        };
        other_net |=
            under.net_name != p.net_name || (p.net_name.is_none() && under.number != p.number);
    }
    other_net
}

/// A point of the board in the footprint's own frame
fn local(f: &Footprint, p: Pt) -> Pt {
    rotate(Pt::new(p.x - f.at.x, p.y - f.at.y), -f.rotation)
}

/// The box around the footprint's fab outline in its own frame. Small circles are left out: a pin-1 dot beside the
/// body.
pub(super) fn fab_box(f: &Footprint) -> Option<Rect> {
    const DOT_RADIUS_MAX_NM: i64 = 500_000;
    let fab = format!("{}.Fab", prefix(f.side));
    let is_dot =
        |s: &Shape| matches!(s.geom, Geom::Circle { radius, .. } if radius < DOT_RADIUS_MAX_NM);
    Rect::around(
        f.graphics
            .iter()
            .filter(|s| s.layer == fab && !is_dot(s))
            .flat_map(|s| polyline(&s.geom))
            .map(|p| local(f, p)),
    )
}

/// Whether a point of the board is inside a box of the footprint's own frame, not on its edge
pub(super) fn is_under(f: &Footprint, body: Rect, p: Pt) -> bool {
    let q = local(f, p);
    q.x > body.min.x && q.x < body.max.x && q.y > body.min.y && q.y < body.max.y
}

/// What of the fab box is surely covered: between the outermost pads, as the fab layer may show the leads too. Along
/// an axis on which the pads are in line, the whole box.
fn covered_box(f: &Footprint, pads: &[&Pad]) -> Option<Rect> {
    let fab = fab_box(f)?;
    let centres = Rect::around(pads.iter().map(|p| local(f, p.at)))?;
    let along = |fab: (i64, i64), pads: (i64, i64)| {
        if pads.1 - pads.0 <= PADS_ALIKE_NM {
            fab
        } else {
            (fab.0.max(pads.0), fab.1.min(pads.1))
        }
    };
    let x = along((fab.min.x, fab.max.x), (centres.min.x, centres.max.x));
    let y = along((fab.min.y, fab.max.y), (centres.min.y, centres.max.y));
    (x.0 < x.1 && y.0 < y.1).then(|| Rect::of(Pt::new(x.0, y.0), Pt::new(x.1, y.1)))
}

/// Whether a text of the footprint is a mark: short, and neither its designator nor its value
fn is_mark(f: &Footprint, t: &BoardText) -> bool {
    !t.hidden && short(t) && t.text != f.reference && t.text != f.value
}

fn short(t: &BoardText) -> bool {
    (1..=TEXT_LEN_MAX).contains(&t.text.trim().chars().count())
}

impl<'l> Turnable<'l> {
    /// `None` for a footprint whose pads take the part one way only, or with the same nets either way
    pub(crate) fn of(layout: &'l Layout, f: &'l Footprint) -> Option<Turnable<'l>> {
        let fitting = fitting_pads(layout, f);
        let centres = Rect::around(fitting.iter().map(|p| p.at))?;
        let centre = centres.center();
        let turns: Vec<f64> = [90.0, 180.0, 270.0]
            .into_iter()
            .filter(|deg| fits_turned(&fitting, centre, *deg))
            .collect();
        if turns.is_empty() {
            return None;
        }
        let pads = Rect::around(fitting.iter().flat_map(|p| {
            let half = half_box(p, 0.0);
            [
                Pt::new(p.at.x - half.x, p.at.y - half.y),
                Pt::new(p.at.x + half.x, p.at.y + half.y),
            ]
        }))?;
        Some(Turnable {
            layout,
            f,
            centre,
            pads,
            body: covered_box(f, &fitting),
            turns,
        })
    }

    pub(super) fn centre(&self) -> Pt {
        self.centre
    }

    /// What the footprint draws on its side's layer of this kind (`SilkS`, `Fab`), without its designator and value
    fn own(&self, kind: &str) -> Drawn {
        let layer = format!("{}.{kind}", prefix(self.f.side));
        Drawn {
            lines: self
                .f
                .graphics
                .iter()
                .filter(|s| s.layer == layer)
                .map(|s| polyline(&s.geom))
                .collect(),
            texts: self
                .f
                .texts
                .iter()
                .filter(|t| t.layer == layer && is_mark(self.f, t))
                .map(|t| (t.at, t.text.clone()))
                .collect(),
        }
    }

    pub(crate) fn silk(&self) -> Drawn {
        self.own("SilkS")
    }

    pub(crate) fn fab(&self) -> Drawn {
        self.own("Fab")
    }

    /// The footprint's silk and what the board itself draws beside the pads
    pub(crate) fn silk_with_board(&self) -> Drawn {
        let layer = format!("{}.SilkS", prefix(self.f.side));
        let (lines_at, texts_at) = (
            self.pads.grown(BOARD_LINE_REACH_NM),
            self.pads.grown(BOARD_TEXT_REACH_NM),
        );
        let beside = Drawn {
            lines: self
                .layout
                .graphics
                .iter()
                .filter(|s| s.layer == layer)
                .map(|s| polyline(&s.geom))
                .filter(|line| line.iter().any(|p| lines_at.contains(*p)))
                .collect(),
            texts: self
                .layout
                .texts
                .iter()
                .filter(|t| t.layer == layer && !t.hidden && short(t) && texts_at.contains(t.at))
                .map(|t| (t.at, t.text.clone()))
                .collect(),
        };
        self.silk().with(beside)
    }

    pub(crate) fn silk_marks(&self, drawn: &Drawn) -> Marks {
        self.marks(drawn, SILK_OFFSET_NM)
    }

    pub(crate) fn fab_marks(&self, drawn: &Drawn) -> Marks {
        self.marks(drawn, FAB_OFFSET_NM)
    }

    /// Where the drawing differs from itself turned by at least `offset` nm
    fn marks(&self, drawn: &Drawn, offset: f64) -> Marks {
        let edges: Vec<Segment> = drawn
            .lines
            .iter()
            .flat_map(|l| l.windows(2).map(|p| Segment::new(p[0], p[1])))
            .collect();
        let on_lines: Vec<Pt> = drawn
            .lines
            .iter()
            .flat_map(|l| places(l, STEP_NM))
            .collect();
        Marks(
            self.turns
                .iter()
                .map(|deg| {
                    let turn = |p: Pt| turned(p, self.centre, *deg);
                    let stands_off = |p: &Pt| {
                        let q = turn(*p);
                        edges.iter().all(|e| e.distance_to(q) >= offset)
                    };
                    let unlike = |(at, text): &(Pt, String)| {
                        let q = turn(*at);
                        !drawn
                            .texts
                            .iter()
                            .any(|(p, t)| t == text && super::distance(*p, q) < TEXT_OFFSET_NM)
                    };
                    let lines = on_lines.iter().copied().filter(stands_off);
                    let texts = drawn.texts.iter().filter(|t| unlike(t)).map(|(at, _)| *at);
                    lines.chain(texts).collect()
                })
                .collect(),
        )
    }

    /// Whether the part's own body covers this place of the board
    pub(crate) fn under_body(&self, p: Pt) -> bool {
        self.body.is_some_and(|b| is_under(self.f, b, p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_along_a_line() {
        let line = [pt_mm(0.0, 0.0), pt_mm(0.25, 0.0)];
        let at = places(&line, STEP_NM);
        assert_eq!(at.len(), 4, "{at:?}");
        assert_eq!(at.last(), Some(&line[1]));
        assert!(places(&[], STEP_NM).is_empty());
    }

    #[test]
    fn closed_shapes_end_where_they_start() {
        let line = polyline(&Geom::Rect(pt_mm(0.0, 0.0), pt_mm(2.0, 1.0)));
        assert_eq!(line.len(), 5);
        assert_eq!(line.first(), line.last());
    }

    #[test]
    fn orientation_by_class() {
        let tvs = |bidirectional| PartClass::Diode {
            kind: Some(DiodeKind::Tvs { bidirectional }),
        };
        assert!(has_orientation(tvs(Some(false))));
        assert!(!has_orientation(tvs(Some(true))) && !has_orientation(tvs(None)));
        assert!(!has_orientation(PartClass::Capacitor { polarized: false }));
        assert!(has_orientation(PartClass::Mcu));
    }
}
