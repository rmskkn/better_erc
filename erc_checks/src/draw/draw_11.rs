//! `DRAW-11` Net label written vertically where a horizontal wire stub would carry it

use super::draw_28::STUB_EXTRA;
use super::wiring::GRID;
use super::{CLEARANCE_PART, CLEARANCE_POWER, CLEARANCE_TEXT, FONT, nm, one};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::{Item, ItemKind, Scene};
use erc_model::LabelKind;
use erc_model::Pt;
use erc_model::geometry::{Dir, DrawnLabel, Rect};

pub struct Draw11;

static META: CheckMeta = CheckMeta {
    id: "DRAW-11",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[
        STUB_EXTRA,
        CLEARANCE_PART,
        CLEARANCE_POWER,
        CLEARANCE_TEXT,
        FONT,
    ],
};

/// The margins `DRAW-34` keeps, and the stub a local label wants beyond its text, read once per run
struct Room {
    part: i64,
    power: i64,
    text: i64,
    extra: i64,
}

impl Room {
    fn margin(&self, kind: ItemKind) -> i64 {
        match kind {
            ItemKind::Body | ItemKind::Pin | ItemKind::Sheet => self.part,
            ItemKind::Power => self.power,
            ItemKind::Wire | ItemKind::Bus => 0,
            _ => self.text,
        }
    }
}

/// A place the label fits written horizontally
struct Fit {
    runs: Dir,
    /// The text or flag written so
    rect: Rect,
    /// The new wire a local label's text lies on, from the end of the wire already there
    stub: Option<(Pt, Pt)>,
}

/// How far the label's box reaches from its anchor: along the way it runs, behind it, and on its two sides
struct Extent {
    along: i64,
    behind: i64,
    side: i64,
    other: i64,
}

impl Extent {
    fn of(l: &DrawnLabel) -> Extent {
        let (b, at) = (l.bbox, l.at);
        let (along, behind) = match l.runs {
            Dir::Up => (at.y - b.min.y, b.max.y - at.y),
            Dir::Down => (b.max.y - at.y, at.y - b.min.y),
            Dir::Left => (at.x - b.min.x, b.max.x - at.x),
            Dir::Right => (b.max.x - at.x, at.x - b.min.x),
        };
        let (s1, s2) = if l.runs.is_horizontal() {
            (at.y - b.min.y, b.max.y - at.y)
        } else {
            (at.x - b.min.x, b.max.x - at.x)
        };
        Extent {
            along: along.max(0),
            behind: behind.max(0),
            side: s1.max(s2),
            other: s1.min(s2),
        }
    }

    /// The box written horizontally from `at`, running `runs`: a local label's text above its wire, a flag
    /// centred on it
    fn horizontal(&self, kind: LabelKind, at: Pt, runs: Dir) -> Rect {
        let (above, below) = if kind == LabelKind::Local {
            (self.side, self.other)
        } else {
            (self.side, self.side)
        };
        let (x0, x1) = if runs == Dir::Right {
            (at.x - self.behind, at.x + self.along)
        } else {
            (at.x - self.along, at.x + self.behind)
        };
        Rect::of(Pt::new(x0, at.y - above), Pt::new(x1, at.y + below))
    }
}

impl Check for Draw11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Labels written up or down on a wire's free end, a corner, or along a horizontal wire: written to the right,
    /// else to the left, a local label on a stub as long as its text and `drawing.label.stub_extra` (one bend where
    /// the wire comes up or down to it, or a T out of the corner the label sits on), a global or hierarchical label's
    /// flag at the wire's end. It must keep the clearance margins from everything drawn but its own net where it lies
    /// on it. A label with another vertical label on its row closer than its text is long stays quiet: written
    /// horizontally, they would run into each other, as on the top or bottom pins of an IC. A label in the middle of
    /// a vertical wire or on a bus is left alone.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let room = Room {
            part: nm(cx, &META, &CLEARANCE_PART),
            power: nm(cx, &META, &CLEARANCE_POWER),
            text: nm(cx, &META, &CLEARANCE_TEXT),
            extra: nm(cx, &META, &STUB_EXTRA),
        };
        let units = cx.units();
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let g = scene.geometry;
            let items = scene.items.iter().filter(|i| i.kind == ItemKind::Label);
            let mut labels: Vec<(&DrawnLabel, &Item)> = g.labels.iter().zip(items).collect();
            labels.sort_by_key(|(l, _)| (l.at.y, l.at.x));
            // Each label written horizontally keeps clear of those written before it
            let mut taken: Vec<Rect> = Vec::new();
            for (l, item) in labels {
                let Some(fit) = fits(scene, &room, (l, item), &taken) else {
                    continue;
                };
                taken.push(fit.rect);
                taken.extend(fit.stub.map(|(a, b)| Rect::of(a, b)));
                let way = fit.runs.name();
                let place = match fit.stub {
                    Some((a, b)) => format!(
                        "written {way} along a stub of {} from {}",
                        units.len((b.x - a.x).abs()),
                        units.xy(a.x, a.y)
                    ),
                    None => format!("written {way} from {}", units.xy(l.at.x, l.at.y)),
                };
                out.push(
                    one(cx, &META, scene, item, l.at)
                        .message(format!(
                            "{} at {} is written {}, where it fits {place}",
                            item.name,
                            units.xy(l.at.x, l.at.y),
                            l.runs.name()
                        ))
                        .fix(if fit.stub.is_some() {
                            "write the label horizontally there, on the stub"
                        } else {
                            "write the label horizontally there"
                        })
                        .build(),
                );
            }
        }
        out
    }
}

/// Where the vertical label fits written horizontally, `None` when it is not vertical, not read, or fits nowhere
fn fits(
    scene: &Scene,
    room: &Room,
    (l, item): (&DrawnLabel, &Item),
    taken: &[Rect],
) -> Option<Fit> {
    let g = scene.geometry;
    if l.runs.is_horizontal() || g.buses.iter().any(|b| b.segment().contains(l.at)) {
        return None;
    }
    let own: &[usize] = item.tie.map_or(&[], |t| &scene.ties[t].wires);
    let wires: Vec<usize> = own
        .iter()
        .copied()
        .filter(|i| g.wires[*i].segment().contains(l.at))
        .collect();
    // A label in the middle of a vertical wire would need a T; a label on no wire is DRAW-28's
    let vertical_through = wires.iter().any(|i| {
        let w = &g.wires[*i];
        w.a.x == w.b.x && w.a != l.at && w.b != l.at
    });
    if wires.is_empty() || vertical_through {
        return None;
    }
    let ext = Extent::of(l);
    if row_mate(scene, l, &ext, room) {
        return None;
    }
    [Dir::Right, Dir::Left]
        .into_iter()
        .filter_map(|d| fit(scene, room, (l, item), &ext, d))
        .find(|f| {
            let stub = f.stub.map(|(a, b)| Rect::of(a, b));
            !taken.iter().any(|t| {
                f.rect.grown(room.text).overlaps(*t) || stub.is_some_and(|s| s.touches(*t))
            })
        })
}

/// Whether another vertical label lies on the label's row, closer than it is long written horizontally with its
/// stub
fn row_mate(scene: &Scene, l: &DrawnLabel, ext: &Extent, room: &Room) -> bool {
    let reach = (ext.along + ext.behind).max(stub_length(l, room)) + room.text;
    scene.geometry.labels.iter().any(|m| {
        m.uuid != l.uuid
            && !m.runs.is_horizontal()
            && (m.at.y - l.at.y).abs() <= ext.side + ext.other
            && (m.at.x - l.at.x).abs() < reach
    })
}

/// The label written running `d`, when it keeps its margins
fn fit(
    scene: &Scene,
    room: &Room,
    (l, item): (&DrawnLabel, &Item),
    ext: &Extent,
    d: Dir,
) -> Option<Fit> {
    let local = l.kind == LabelKind::Local;
    let (dx, _) = d.step();
    // A local label lies on a wire as long as its text and the extra; one already there counts
    let stub = local.then(|| {
        let need = stub_length(l, room);
        let end = scene.run_end(l.at, d);
        let want = Pt::new(l.at.x + dx * need, l.at.y);
        ((want.x - end.x) * dx > 0).then_some((end, want))
    });
    let stub = stub.flatten();
    if stub.is_some_and(|(a, _)| !free_end(scene, a) && !(a == l.at && corner(scene, a))) {
        return None;
    }
    let rect = ext.horizontal(l.kind, l.at, d);
    let on_own = |i: &Item| i.tie.is_some() && i.tie == item.tie;
    for other in scene.items.iter().filter(|i| i.uuid != item.uuid) {
        let clash = if on_own(other) && other.kind.is_wire() {
            crosses_text(other.rect, rect, l.at, local)
        } else {
            rect.grown(room.text.max(room.margin(other.kind)))
                .overlaps(other.rect)
        };
        if clash {
            return None;
        }
        let Some((a, b)) = stub else {
            continue;
        };
        let wire = Rect::of(a, b);
        let clash = if other.kind.is_wire() || other.kind == ItemKind::Pin {
            // The stub meets only the wire it goes on from
            wire.touches(other.rect) && !other.rect.contains(a)
        } else if on_own(other) {
            false
        } else {
            wire.grown(room.margin(other.kind)).overlaps(other.rect)
        };
        if clash {
            return None;
        }
    }
    Some(Fit {
        runs: d,
        rect,
        stub,
    })
}

/// Whether one wire ends at `p` and nothing else meets it there: a stub on from it is one bend, not a T
fn free_end(scene: &Scene, p: Pt) -> bool {
    let g = scene.geometry;
    let wires = g.wires.iter().filter(|w| w.segment().contains(p)).count();
    let pins = g.symbols.iter().flat_map(|s| &s.pins).any(|q| q.at == p);
    let sheet_pins = g.sheets.iter().flat_map(|s| &s.pins).any(|q| q.at == p);
    wires == 1 && !pins && !sheet_pins && !g.junctions.contains(&p)
}

/// Whether two wires end at `p`, one vertical and one horizontal, and nothing else meets it there: a label on the
/// corner takes a stub out the other way, a T
fn corner(scene: &Scene, p: Pt) -> bool {
    let g = scene.geometry;
    let on: Vec<_> = g.wires.iter().filter(|w| w.segment().contains(p)).collect();
    let ends = on.iter().all(|w| w.a == p || w.b == p);
    let vertical = on.iter().filter(|w| w.a.x == w.b.x).count();
    let pins = g.symbols.iter().flat_map(|s| &s.pins).any(|q| q.at == p);
    let sheet_pins = g.sheets.iter().flat_map(|s| &s.pins).any(|q| q.at == p);
    on.len() == 2 && ends && vertical == 1 && !pins && !sheet_pins && !g.junctions.contains(&p)
}

/// Whether one of the label's own wires runs through its text or flag: a wire on the anchor's column comes up or
/// down to it, and a local label's text lies along the wire on its line
fn crosses_text(wire: Rect, text: Rect, at: Pt, local: bool) -> bool {
    let along_line = local && wire.min.y == at.y && wire.max.y == at.y;
    let at_column = wire.min.x == at.x && wire.max.x == at.x;
    !along_line && !at_column && wire.overlaps(text)
}

/// The stub a local label's text lies on: the text and `drawing.label.stub_extra`, on the grid
fn stub_length(l: &DrawnLabel, room: &Room) -> i64 {
    let text = l.text.bbox.height().max(l.text.bbox.width());
    snap(text + room.extra, GRID)
}

/// `n` rounded up to a multiple of `grid`
fn snap(n: i64, grid: i64) -> i64 {
    (n + grid - 1).div_euclid(grid) * grid
}

inventory::submit!(Registered(&Draw11));
