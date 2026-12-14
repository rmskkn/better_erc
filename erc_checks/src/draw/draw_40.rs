//! `DRAW-40` Power or tie wiring much longer than it needs, with a cheaper drawing at hand

use super::branch::{better, branches};
use super::moving::{Limits, Placed, placements};
use super::wiring::Wiring;
use super::{
    ALIGN_REACH, ALIGN_SNAP, ALIGN_WINDOW, CLEARANCE_PART, CLEARANCE_POWER, CLEARANCE_TEXT,
    MIN_SAVING, STEP, W_BEND, W_CROSS, W_CROSS_NEAR, W_LEN, location, nm, sheet_subject, weight,
};
use crate::meta::*;
use crate::units::Units;
use crate::{Ctx, Finding};
use erc_analysis::power::{NameRole, read_name};
use erc_analysis::scene::{Item, ItemKind, PinRef, Scene, Tie};
use erc_model::Pt;
use erc_model::geometry::{Dir, DrawnPin, DrawnSymbol, Rect};
use std::collections::{BTreeMap, BTreeSet};

pub struct Draw40;

const W_SYMBOL: Param = weight(
    "drawing.route.w_symbol",
    6.0,
    "cost per power or ground symbol beyond the first of that rail",
);

const W_DETOUR: Param = weight(
    "drawing.route.w_detour",
    4.0,
    "cost per unit of drawn length over Manhattan length, less one",
);

const DETOUR_MAX: Param = weight(
    "drawing.route.detour_max",
    1.5,
    "drawn length over Manhattan length above which a cheaper drawing is looked for",
);

const K_POWER: Param = weight(
    "drawing.route.k_power",
    2.0,
    "bends and detours of a power tie count this many times, and a bent one is looked at whatever its detour",
);

const K_GROUND: Param = weight(
    "drawing.route.k_ground",
    2.0,
    "bends and detours of a ground tie count this many times, and a bent one is looked at whatever its detour",
);

const K_SIGNAL: Param = weight(
    "drawing.route.k_signal",
    1.0,
    "bends and detours of a signal tie count this many times",
);

const NETS_MAX: Param = Param {
    name: "nets_max",
    default: 3.0,
    unit: "",
    doc: "most nets wired to parts that stay a part may have to be weighed put elsewhere with its wires drawn again",
    choices: &[],
};

const PINS_MAX: Param = Param {
    name: "pins_max",
    default: 8.0,
    unit: "",
    doc: "most pins a part with more than nets_max may have to be weighed put elsewhere, carrying the power symbols and \
          labels that hang on its other pins",
    choices: &[],
};

const PLACE_SAVING: Param = weight(
    "place_saving",
    8.0,
    "cost a part put elsewhere must save on its wires as drawn to be worth a finding",
);

static META: CheckMeta = CheckMeta {
    id: "DRAW-40",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[
        W_LEN,
        W_BEND,
        W_CROSS,
        W_CROSS_NEAR,
        W_SYMBOL,
        W_DETOUR,
        DETOUR_MAX,
        K_POWER,
        K_GROUND,
        K_SIGNAL,
        MIN_SAVING,
        STEP,
        CLEARANCE_PART,
        CLEARANCE_POWER,
        CLEARANCE_TEXT,
        ALIGN_WINDOW,
        ALIGN_SNAP,
        ALIGN_REACH,
        NETS_MAX,
        PINS_MAX,
        PLACE_SAVING,
    ],
};

/// The routing cost's terms, read once per run
#[derive(Clone)]
struct Weights {
    len: f64,
    bend: f64,
    cross: f64,
    near: f64,
    symbol: f64,
    detour: f64,
    max: f64,
    k_power: f64,
    k_ground: f64,
    k_signal: f64,
    min_saving: f64,
    step: i64,
    /// Margins a candidate's wires and symbol are kept out of, same as `DRAW-34`
    clearance_part: i64,
    clearance_power: i64,
    clearance_text: i64,
    /// Near-miss window and snap distance a candidate's symbol is kept out of, and the reach as a share of the
    /// page's longer side: what `DRAW-36` compares power symbols within
    align_window: i64,
    align_snap: i64,
    align_reach: f64,
}

impl Weights {
    fn of(cx: &Ctx) -> Weights {
        let w = |p: &Param| cx.param(&META, p.name);
        Weights {
            len: w(&W_LEN),
            bend: w(&W_BEND),
            cross: w(&W_CROSS),
            near: w(&W_CROSS_NEAR),
            symbol: w(&W_SYMBOL),
            detour: w(&W_DETOUR),
            max: w(&DETOUR_MAX),
            k_power: w(&K_POWER),
            k_ground: w(&K_GROUND),
            k_signal: w(&K_SIGNAL),
            min_saving: w(&MIN_SAVING),
            step: nm(cx, &META, &STEP),
            clearance_part: nm(cx, &META, &CLEARANCE_PART),
            clearance_power: nm(cx, &META, &CLEARANCE_POWER),
            clearance_text: nm(cx, &META, &CLEARANCE_TEXT),
            align_window: nm(cx, &META, &ALIGN_WINDOW),
            align_snap: nm(cx, &META, &ALIGN_SNAP),
            align_reach: cx.param(&META, ALIGN_REACH.name),
        }
    }

    /// The weights for a tie of this rail, `None` for a signal: its class's bends and detours count more
    fn of_class(&self, rail: Option<&str>) -> Weights {
        let k = match rail.map(|r| read_name(r, false).role) {
            None => self.k_signal,
            Some(NameRole::Ground(_)) => self.k_ground,
            Some(_) => self.k_power,
        };
        Weights {
            bend: self.bend * k,
            detour: self.detour * k,
            ..self.clone()
        }
    }
}

/// Whether `item` is the tie itself (its own wires, pins, power symbol or labels) or a part it reaches: a
/// candidate's wire touching its own part is never blocked by that part's body or pin stubs
fn own_tie(scene: &Scene, tie: usize, item: &Item) -> bool {
    item.tie == Some(tie)
        || item
            .owner
            .is_some_and(|o| scene.ties[tie].pins.iter().any(|p| p.symbol == o))
}

/// The clearance margin `DRAW-34` gives an item's kind
fn margin_for(kind: ItemKind, w: &Weights) -> i64 {
    match kind {
        ItemKind::Body | ItemKind::Pin | ItemKind::Sheet => w.clearance_part,
        ItemKind::Power => w.clearance_power,
        ItemKind::Wire | ItemKind::Bus => 0,
        _ => w.clearance_text,
    }
}

/// A rect moved by this much
fn shift(r: Rect, dx: i64, dy: i64) -> Rect {
    Rect::of(
        Pt::new(r.min.x + dx, r.min.y + dy),
        Pt::new(r.max.x + dx, r.max.y + dy),
    )
}

/// Whether a box this big at `rect`, with its own margin `own`, falls short of its margin to anything else already
/// drawn, outside the tie: `DRAW-34`'s own test, which also catches a literal overlap (`DRAW-7`, `DRAW-9`) as a gap
/// of zero or less. Wires skip other wires: a crossing is scored, not blocked, and is tested by [`Site::blocked`]
fn crowds(scene: &Scene, tie: usize, w: &Weights, rect: Rect, own: i64, skip_wires: bool) -> bool {
    scene.items.iter().any(|item| {
        if own_tie(scene, tie, item) || (skip_wires && item.kind.is_wire()) {
            return false;
        }
        rect.grown(own)
            .overlaps(item.rect.grown(margin_for(item.kind, w)))
    })
}

/// How far a power symbol with its pin at `at` (box `rect`) sits off the rows and columns of the other power symbols
/// near it, the way `DRAW-36` compares two of them: neighbours within the alignment window, or tied to a side of a
/// part this tie also reaches, never farther apart than the reach
fn offsets(scene: &Scene, tie: usize, w: &Weights, rect: Rect, at: Pt) -> Vec<i64> {
    let g = scene.geometry;
    let (page_w, page_h) = g.paper_size;
    let reach = (page_w.max(page_h) as f64 * w.align_reach).round() as i64;
    let sides_of = |t: usize| -> Vec<(usize, Dir)> {
        scene.ties[t]
            .pins
            .iter()
            .filter(|p| !g.symbols[p.symbol].power)
            .map(|p| (p.symbol, g.symbols[p.symbol].pins[p.pin].outward))
            .collect()
    };
    let my_sides = sides_of(tie);
    let mut out = Vec::new();
    for item in &scene.items {
        if item.kind != ItemKind::Power || own_tie(scene, tie, item) {
            continue;
        }
        let other_at = item
            .owner
            .and_then(|o| g.symbols[o].pins.first())
            .map_or(item.rect.center(), |p| p.at);
        let same_side = item
            .tie
            .is_some_and(|t| sides_of(t).iter().any(|s| my_sides.contains(s)));
        for axis_y in [true, false] {
            let (av, bv) = if axis_y {
                (at.y, other_at.y)
            } else {
                (at.x, other_at.x)
            };
            let apart = if axis_y {
                (rect.min.x - item.rect.max.x).max(item.rect.min.x - rect.max.x)
            } else {
                (rect.min.y - item.rect.max.y).max(item.rect.min.y - rect.max.y)
            };
            if apart < 0 || apart > reach || (apart > w.align_window && !same_side) {
                continue;
            }
            out.push((av - bv).abs());
        }
    }
    out
}

/// Whether a power symbol placed with its pin at `at` (box `rect`) would read as a near miss (`DRAW-36`) against
/// another one already on the sheet: off its row or column by more than zero and less than the snap distance
fn near_miss(scene: &Scene, tie: usize, w: &Weights, rect: Rect, at: Pt) -> bool {
    let off = offsets(scene, tie, w, rect, at);
    off.into_iter().any(|o| o > 0 && o < w.align_snap)
}

/// Whether a power symbol with its pin at `at` (box `rect`) shares a row or a column with another power symbol near
/// it: wire that only brings it onto that line is no detour, so a redraw keeps the symbol where it is
fn lined_up(scene: &Scene, tie: usize, w: &Weights, rect: Rect, at: Pt) -> bool {
    offsets(scene, tie, w, rect, at).contains(&0)
}

/// A piece of a drawing: straight wire between two points
type Seg = (Pt, Pt);

fn length(segs: &[Seg]) -> i64 {
    let one = |(a, b): &Seg| (a.x - b.x).abs() + (a.y - b.y).abs();
    segs.iter().map(one).sum()
}

/// What crossing the wires of other ties costs a drawing that belongs to tie `own`
fn crossings(scene: &Scene, w: &Weights, own: usize, segs: &[Seg]) -> f64 {
    let g = scene.geometry;
    let tied = |i: usize| scene.ties[own].wires.contains(&i);
    let others = g.wires.iter().enumerate().filter(|(i, _)| !tied(*i));
    let mut cost = 0.0;
    for (_, o) in others {
        for s in segs {
            let Some(p) = crossing(*s, (o.a, o.b)) else {
                continue;
            };
            let close = |q: Pt| (q.x - p.x).abs() + (q.y - p.y).abs() <= w.step;
            let pins = g.symbols.iter().flat_map(|s| &s.pins).map(|p| p.at);
            let near = pins.chain(g.junctions.iter().copied()).any(close);
            cost += if near { w.near } else { w.cross };
        }
    }
    cost
}

/// Where a horizontal and a vertical piece cross, each past the other's ends
fn crossing(a: Seg, b: Seg) -> Option<Pt> {
    let flat = |s: Seg| s.0.y == s.1.y && s.0.x != s.1.x;
    let upright = |s: Seg| s.0.x == s.1.x && s.0.y != s.1.y;
    let (h, v) = if flat(a) && upright(b) {
        (a, b)
    } else if flat(b) && upright(a) {
        (b, a)
    } else {
        return None;
    };
    let (x, y) = (v.0.x, h.0.y);
    let inside = |p: i64, q: i64, r: i64| p.min(q) < r && r < p.max(q);
    (inside(h.0.x, h.1.x, x) && inside(v.0.y, v.1.y, y)).then_some(Pt::new(x, y))
}

/// Bends of a drawing: points where exactly two pieces end, across each other. A point where three meet is a
/// junction, no bend
fn corners(segs: &[Seg]) -> Vec<Pt> {
    let mut ends: BTreeMap<Pt, Vec<bool>> = BTreeMap::new();
    for (a, b) in segs {
        for p in [*a, *b] {
            ends.entry(p).or_default().push(a.x == b.x);
        }
    }
    ends.into_iter()
        .filter(|(_, e)| e.len() == 2 && e[0] != e[1])
        .map(|(p, _)| p)
        .collect()
}

/// The bends a drawing is scored and described by. A power or ground stub (one pin to one symbol, its symbol's pin
/// at `stub_into`) that bends only once, where the wire into its symbol starts, has that bend for free: it often
/// lifts the symbol clear of text. The drawn tie and every candidate are counted the same way.
fn counted_bends(segs: &[Seg], stub_into: Option<Pt>) -> usize {
    let bent = corners(segs);
    let free = match (stub_into, &bent[..]) {
        (Some(pin), [corner]) => segs
            .iter()
            .any(|s| *s == (pin, *corner) || *s == (*corner, pin)),
        _ => false,
    };
    bent.len() - usize::from(free)
}

/// Pins of one side of one symbol, in order along that side
struct Group<'s> {
    reference: &'s str,
    side: Dir,
    pins: Vec<&'s DrawnPin>,
}

fn groups<'s>(scene: &Scene<'s>, tie: &Tie) -> Vec<Group<'s>> {
    let g = scene.geometry;
    let mut by: BTreeMap<(usize, Dir), Vec<&'s DrawnPin>> = BTreeMap::new();
    let parts = tie.pins.iter().filter(|p| !g.symbols[p.symbol].power);
    for PinRef { symbol, pin } in parts {
        let p = &g.symbols[*symbol].pins[*pin];
        by.entry((*symbol, p.outward)).or_default().push(p);
    }
    by.into_iter()
        .map(|((symbol, side), mut pins)| {
            pins.sort_by_key(|p| if side.is_horizontal() { p.at.y } else { p.at.x });
            Group {
                reference: &g.symbols[symbol].reference,
                side,
                pins,
            }
        })
        .collect()
}

impl Group<'_> {
    fn name(&self) -> String {
        let numbers: Vec<&str> = self.pins.iter().map(|p| p.number.as_str()).collect();
        format!("{}.{}", self.reference, numbers.join(","))
    }

    /// One step out of each pin, and the wire that collects them; the collector's two ends
    fn collect(&self, step: i64) -> (Vec<Seg>, Pt, Pt) {
        let (dx, dy) = self.side.step();
        let out = |p: &DrawnPin| Pt::new(p.at.x + dx * step, p.at.y + dy * step);
        let segs: Vec<Seg> = self.pins.iter().map(|p| (p.at, out(p))).collect();
        let (a, b) = (out(self.pins[0]), out(self.pins[self.pins.len() - 1]));
        let collector = (a != b).then_some((a, b));
        (segs.into_iter().chain(collector).collect(), a, b)
    }

    /// Dropped straight `to` a symbol of its own level with `row`, so the symbol keeps the row (or the column) of
    /// the tie's symbol when the pins are short of it, and where that symbol's pin lands; `None` when the pins face
    /// away from it
    fn drop_to(&self, to: Dir, row: Pt, step: i64) -> Option<(Vec<Seg>, Pt)> {
        if self.side == to.opposite() {
            return None;
        }
        let (mut segs, a, b) = self.collect(step);
        let (dx, dy) = to.step();
        let further = |p: Pt| p.x * dx + p.y * dy;
        let from = if further(a) >= further(b) { a } else { b };
        let run = (further(row) - further(from)).max(step);
        let end = Pt::new(from.x + dx * run, from.y + dy * run);
        segs.push((from, end));
        Some((segs, end))
    }
}

/// The way a piece of wire runs
fn heading((a, b): Seg) -> Option<Dir> {
    match ((b.x - a.x).signum(), (b.y - a.y).signum()) {
        (1, 0) => Some(Dir::Right),
        (-1, 0) => Some(Dir::Left),
        (0, 1) => Some(Dir::Down),
        (0, -1) => Some(Dir::Up),
        _ => None,
    }
}

/// The two L paths between two points, without their empty legs
fn ells(a: Pt, b: Pt) -> [Vec<Seg>; 2] {
    let bent = |c: Pt| {
        let legs = [(a, c), (c, b)];
        legs.into_iter().filter(|(p, q)| p != q).collect()
    };
    [bent(Pt::new(a.x, b.y)), bent(Pt::new(b.x, a.y))]
}

/// Whether a path out of a pin stub running `side` keeps `DRAW-41`: it does not turn back over the stub, and it
/// reaches the symbol, when `into` says which way that takes, along the symbol's axis with a lead
fn lead_kept(path: &[Seg], side: Dir, into: Option<Dir>, step: i64) -> bool {
    let (Some(first), Some(last)) = (path.first(), path.last()) else {
        return false;
    };
    let away = heading(*first).is_some_and(|d| d != side.opposite());
    away && into.is_none_or(|d| heading(*last) == Some(d) && length(&[*last]) >= step)
}

/// A candidate drawing, what it would cost and how to say it
struct Redraw {
    cost: f64,
    what: String,
    bends: usize,
    /// Wire length, nm
    wire: i64,
}

/// What a candidate is scored against
struct Site<'r, 's> {
    scene: &'r Scene<'s>,
    w: &'r Weights,
    tie: usize,
    /// The Manhattan length of the tie
    span: i64,
    /// The units the redraw's text writes positions in
    units: Units,
}

impl Site<'_, '_> {
    /// Whether a piece would land on another net's wire: a crossing is fine, a shared point joins the nets
    fn blocked(&self, segs: &[Seg]) -> bool {
        let g = self.scene.geometry;
        let tied = &self.scene.ties[self.tie].wires;
        let others = g
            .wires
            .iter()
            .enumerate()
            .filter(|(i, _)| !tied.contains(i));
        let on = |(a, b): Seg, p: Pt| {
            let r = Rect::of(a, b);
            r.contains(p) && (r.width() == 0 || r.height() == 0)
        };
        others.into_iter().any(|(_, o)| {
            segs.iter()
                .any(|s| on((o.a, o.b), s.0) || on((o.a, o.b), s.1) || on(*s, o.a) || on(*s, o.b))
        })
    }

    /// Whether this wire would run too close to, or through, anything else already drawn: `DRAW-7`, `DRAW-9` and
    /// `DRAW-34` on a wire's own margin of zero
    fn crowded(&self, segs: &[Seg]) -> bool {
        segs.iter()
            .any(|s| crowds(self.scene, self.tie, self.w, Rect::of(s.0, s.1), 0, true))
    }

    /// Whether a power symbol with its pin on `at` (box `rect`) would crowd (`DRAW-34`) or near-miss (`DRAW-36`)
    /// anything else already drawn, or crowd one of the symbols the same redraw places (`placed`)
    fn symbol_blocked(&self, rect: Rect, at: Pt, placed: &[Rect]) -> bool {
        let margin = self.w.clearance_power;
        let near = |p: &Rect| rect.grown(margin).overlaps(p.grown(margin));
        crowds(self.scene, self.tie, self.w, rect, margin, false)
            || near_miss(self.scene, self.tie, self.w, rect, at)
            || placed.iter().any(near)
    }

    /// Length and detour of a redraw with this much wire
    fn wire_cost(&self, wire: i64) -> f64 {
        let w = self.w;
        w.len * wire as f64 / w.step as f64
            + w.detour * (wire as f64 / self.span.max(1) as f64 - 1.0).max(0.0)
    }
}

/// Where a symbol entered this way stands from the wire that reaches it
fn beside(to: Dir) -> &'static str {
    match to {
        Dir::Down => "below",
        Dir::Up => "above",
        Dir::Left => "left of",
        Dir::Right => "right of",
    }
}

/// Each pin group straight down its own way to a symbol of its own, on the row of the tie's symbol
fn straight_drops(
    site: &Site,
    gs: &[Group],
    to: Dir,
    row: Pt,
    rail: &str,
    template: Option<(Rect, Pt)>,
) -> Option<Redraw> {
    let w = site.w;
    let mut cost = w.symbol * (gs.len() - 1) as f64;
    let mut wire = 0;
    let mut bends = 0;
    let mut ends = Vec::new();
    // The symbols this redraw places so far: each must also clear the others
    let mut placed = Vec::new();
    for g in gs {
        let (segs, end) = g.drop_to(to, row, w.step)?;
        if site.blocked(&segs) || site.crowded(&segs) {
            return None;
        }
        if let Some((rect, at)) = template {
            let rect = shift(rect, end.x - at.x, end.y - at.y);
            if site.symbol_blocked(rect, end, &placed) {
                return None;
            }
            placed.push(rect);
        }
        let bent = counted_bends(&segs, (g.pins.len() == 1).then_some(end));
        bends += bent;
        wire += length(&segs);
        cost += w.bend * bent as f64 + crossings(site.scene, w, site.tie, &segs);
        ends.push(site.units.xy(end.x, end.y));
    }
    let names: Vec<String> = gs.iter().map(Group::name).collect();
    let what = if let ([one], [end]) = (gs, &ends[..]) {
        format!(
            "moving {rail} to {end}, straight {} {},",
            beside(to),
            one.name()
        )
    } else {
        format!(
            "a {rail} of its own straight {} each of {} (at {}),",
            beside(to),
            names.join(" and "),
            ends.join(", ")
        )
    };
    Some(Redraw {
        cost: cost + site.wire_cost(wire),
        what,
        bends,
        wire,
    })
}

/// The groups joined by the shortest L each to the symbol, or to the first group where the tie has none; `None` when
/// no L keeps the pin lead at both ends. `stub_into` is the symbol's pin when the tie is a one-pin stub.
fn joined(
    site: &Site,
    gs: &[Group],
    target: Pt,
    into: Option<Dir>,
    rail: &str,
    stub_into: Option<Pt>,
) -> Option<Redraw> {
    let (scene, w, tie) = (site.scene, site.w, site.tie);
    let mut all: Vec<Seg> = Vec::new();
    for g in gs {
        let (segs, a, b) = g.collect(w.step);
        if site.blocked(&segs) || site.crowded(&segs) {
            return None;
        }
        let dist = |p: Pt| (p.x - target.x).abs() + (p.y - target.y).abs();
        let from = if dist(a) <= dist(b) { a } else { b };
        let scored = |path: Vec<Seg>| {
            let kept = lead_kept(&path, g.side, into, w.step);
            if !kept || site.blocked(&path) || site.crowded(&path) {
                return None;
            }
            let mut drawn = segs.clone();
            drawn.extend(path);
            let cost =
                w.bend * counted_bends(&drawn, stub_into) as f64 + crossings(scene, w, tie, &drawn);
            Some((cost, drawn))
        };
        let (_, drawn) = ells(from, target)
            .into_iter()
            .filter_map(scored)
            .min_by(|p, q| p.0.total_cmp(&q.0))?;
        all.extend(drawn);
    }
    let bends = counted_bends(&all, stub_into);
    let wire = length(&all);
    let names: Vec<String> = gs.iter().map(Group::name).collect();
    let at = site.units.xy(target.x, target.y);
    Some(Redraw {
        cost: w.bend * bends as f64 + crossings(scene, w, tie, &all) + site.wire_cost(wire),
        what: format!("an L from {} to {rail} at {at},", names.join(" and ")),
        bends,
        wire,
    })
}

/// Whether a symbol only marks its net for KiCad's ERC: it stands at no end of a route
fn is_flag(s: &DrawnSymbol) -> bool {
    s.value == "PWR_FLAG"
}

/// The tie's wires without the stubs that lead only to a `PWR_FLAG`: from each flag along wires that nothing else
/// joins, up to the first joint or pin
fn routed_wires(scene: &Scene, tie: &Tie) -> Vec<usize> {
    let g = scene.geometry;
    let mut wires = tie.wires.clone();
    let pin_at = |p: &PinRef| g.symbols[p.symbol].pins[p.pin].at;
    let others: Vec<Pt> = tie
        .pins
        .iter()
        .filter(|p| !is_flag(&g.symbols[p.symbol]))
        .map(pin_at)
        .collect();
    let flags = tie.pins.iter().filter(|p| is_flag(&g.symbols[p.symbol]));
    for start in flags.map(pin_at) {
        let mut at = start;
        loop {
            let on: Vec<usize> = wires
                .iter()
                .copied()
                .filter(|w| g.wires[*w].segment().contains(at))
                .collect();
            let [only] = on[..] else { break };
            let w = &g.wires[only];
            if at != w.a && at != w.b {
                break;
            }
            wires.retain(|x| *x != only);
            at = if at == w.a { w.b } else { w.a };
            if others.contains(&at) {
                break;
            }
        }
    }
    wires
}

/// The tie's scored drawing and its cheapest candidate, when the tie is one this check reads: wires between pins
/// and a power symbol, or pins of one part tied together. A tie with a label goes on elsewhere and has no known end.
/// Power and ground ties are looked at with any bend, a signal only past the detour limit: signals may bend more.
fn judge(scene: &Scene, w: &Weights, t: usize, units: Units) -> Option<Judged> {
    let g = scene.geometry;
    let tie = &scene.ties[t];
    let powers: Vec<usize> = tie
        .pins
        .iter()
        .filter(|p| g.symbols[p.symbol].power && !is_flag(&g.symbols[p.symbol]))
        .map(|p| p.symbol)
        .collect();
    let gs = groups(scene, tie);
    let wires = routed_wires(scene, tie);
    let same_part = gs.iter().all(|x| x.reference == gs[0].reference);
    let readable = !gs.is_empty()
        && gs.iter().map(|x| x.pins.len()).sum::<usize>() + powers.len() >= 2
        && wires.len() >= 2
        && (!powers.is_empty() || (same_part && tie.labels.is_empty()));
    if !readable {
        return None;
    }
    let power = powers.first().map(|s| &g.symbols[*s]);
    let pin = power.and_then(|s| s.pins.first());
    // The box of the tie's power symbol, to tell whether it is lined up and to score a straight drop's copy of it
    // for DRAW-34 and DRAW-36
    let template = power.map(|s| {
        let shown = s
            .fields
            .iter()
            .filter(|f| !f.hidden && !f.text.text.is_empty());
        let rect = shown.fold(s.outline(), |r, f| r.union(f.text.bbox));
        (rect, s.pins.first().map_or(s.at, |p| p.at))
    });
    let held = template.is_some_and(|(rect, at)| lined_up(scene, t, w, rect, at));
    let ends = tie
        .pins
        .iter()
        .filter(|p| !is_flag(&g.symbols[p.symbol]))
        .map(|p| g.symbols[p.symbol].pins[p.pin].at);
    let bounds = Rect::around(ends)?;
    let span = bounds.width() + bounds.height();
    let segs: Vec<Seg> = wires
        .iter()
        .map(|i| (g.wires[*i].a, g.wires[*i].b))
        .collect();
    let drawn = length(&segs);
    let ratio = drawn as f64 / span.max(1) as f64;
    let w = &w.of_class(power.map(|s| s.value.as_str()));
    let lone = matches!(&gs[..], [x] if x.pins.len() == 1) && powers.len() == 1;
    let stub_into = pin.map(|p| p.at).filter(|_| lone);
    let bent = counted_bends(&segs, stub_into);
    if span == 0 || (ratio <= w.max && (power.is_none() || bent == 0)) {
        return None;
    }
    let cost = w.len * drawn as f64 / w.step as f64
        + w.bend * bent as f64
        + crossings(scene, w, t, &segs)
        + w.symbol * powers.len().saturating_sub(1) as f64
        + w.detour * (ratio - 1.0);
    let rail = power.map_or("the first pin", |s| s.value.as_str());
    let target = pin.map_or(gs[0].pins[0].at, |p| p.at);
    // A wire reaches a symbol against the way it leaves the symbol's pin
    let to = pin.map(|p| p.outward.opposite());
    let site = Site {
        scene,
        w,
        tie: t,
        span,
        units,
    };
    let direct = joined(&site, &gs, target, to, rail, stub_into);
    // A held symbol stays where it is: only the wires to it are drawn again
    let drop = to
        .filter(|_| !held)
        .and_then(|d| straight_drops(&site, &gs, d, target, rail, template));
    let best = [direct, drop]
        .into_iter()
        .flatten()
        .min_by(|a, b| a.cost.total_cmp(&b.cost))?;
    (best.cost + w.min_saving <= cost).then_some(Judged {
        bends: bent,
        wire: drawn,
        best,
    })
}

/// A tie worth a finding: how it is drawn and the cheaper redraw
struct Judged {
    bends: usize,
    /// Drawn wire length, nm
    wire: i64,
    best: Redraw,
}

/// `1 bend`, `3 bends`
fn bends_text(n: usize) -> String {
    format!("{n} bend{}", if n == 1 { "" } else { "s" })
}

impl Check for Draw40 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Scores a tie that runs longer than the detour limit, and the two ways to draw it again: pin groups dropped
    /// to symbols of their own, or joined by L paths to the existing symbol. A candidate that would run through,
    /// or fall short of its margin to, anything already drawn (`DRAW-7`, `DRAW-9`, `DRAW-34`), or place a new
    /// symbol as a near miss of another (`DRAW-36`), is dropped. A symbol lined up with another stays where it is:
    /// only the L paths to it are tried. A suggestion only: the candidates ignore parts that would have to move.
    /// A signal tie is read branch by branch: the wires from a pin to the first joint against the router's wire
    /// from that pin to the rest of the tie.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let w = Weights::of(cx);
        let mut wiring = Wiring::of(cx, &META);
        wiring.weights.bend *= w.k_signal;
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let sheet = sheet_subject(cx, scene);
            // The ties already reported: a part's wires drawn again where it stands say nothing new on them
            let mut said: BTreeSet<usize> = BTreeSet::new();
            for t in 0..scene.ties.len() {
                let Some(j) = judge(scene, &w, t, cx.units()) else {
                    if is_signal(scene, t) {
                        let found = signal_branches(cx, scene, &wiring, &w, t);
                        if !found.is_empty() {
                            said.insert(t);
                        }
                        out.extend(found);
                    }
                    continue;
                };
                said.insert(t);
                let wire = scene.ties[t].wires[0];
                let item = scene
                    .items
                    .iter()
                    .find(|i| i.uuid == scene.geometry.wires[wire].uuid);
                let Some(item) = item else { continue };
                let pins = groups(scene, &scene.ties[t]);
                let names: Vec<String> = pins.iter().map(Group::name).collect();
                let at = scene.geometry.wires[wire].a;
                // One wire to one symbol for several parts: not a KiCad bus
                let shared = pins.iter().any(|g| g.reference != pins[0].reference);
                let what = if shared {
                    format!("shared rail {}", item.name)
                } else {
                    item.name.clone()
                };
                out.push(
                    cx.finding(&META)
                        .subject(sheet)
                        .item(sheet, format!("{} ({})", item.name, names.join(", ")))
                        .location(location(scene, item, at))
                        .message(message(cx.units(), &what, at, &j))
                        .fix("redraw the tie the cheaper way")
                        .build(),
                );
            }
            let limits = Limits {
                nets_max: cx.param(&META, NETS_MAX.name) as usize,
                pins_max: cx.param(&META, PINS_MAX.name) as usize,
                saving: cx.param(&META, PLACE_SAVING.name),
            };
            for p in placements(scene, &wiring, &limits) {
                if p.pose.stays() && p.ties.iter().any(|t| said.contains(t)) {
                    continue;
                }
                out.extend(placed(cx, scene, &p));
            }
        }
        out
    }
}

/// A part put elsewhere, in words: "R1 at x 50.8 y 45.72 has 4 bends, 1 crossing and 66.04 mm of wire on its nets;
/// turned 90° clockwise and moved to x 55.88 y 50.8, it takes 2 bends, 1 crossing and 50.8 mm"
fn placed(cx: &Ctx, scene: &Scene, p: &Placed) -> Option<Finding> {
    let units = cx.units();
    let s = &scene.geometry.symbols[p.symbol];
    let body = scene
        .items
        .iter()
        .find(|i| i.owner == Some(p.symbol) && i.kind == ItemKind::Body)?;
    let sheet = sheet_subject(cx, scene);
    let mut how: Vec<String> = Vec::new();
    // Mirrored left to right and turned half round is mirrored top to bottom
    match (p.pose.mirror, p.pose.k) {
        (true, 2) => how.push("mirrored top to bottom".to_owned()),
        (true, _) => how.push("mirrored left to right".to_owned()),
        _ => {}
    }
    if p.pose.k > 0 && !(p.pose.mirror && p.pose.k == 2) {
        how.push(format!("turned {}° clockwise", 90 * p.pose.k as i32));
    }
    let to = p.pose.pt(s.at);
    let stays = p.pose.stays();
    if stays {
        how.push("drawn again where it stands".to_owned());
    } else if to != s.at {
        let with = if p.carries {
            " with what hangs on its other pins"
        } else {
            ""
        };
        how.push(format!("moved{with} to {}", units.xy(to.x, to.y)));
    }
    let fix = if stays {
        format!("draw the wires of {} again", s.reference)
    } else {
        format!("put {} there and draw its wires again", s.reference)
    };
    let (d, b) = (&p.drawn, &p.best);
    Some(
        cx.finding(&META)
            .subject(sheet)
            .scene_item(sheet, body)
            .location(location(scene, body, s.at))
            .message(format!(
                "{} at {} has {}, {} and {} of wire on its nets; {}, it takes {}, {} and {}",
                s.reference,
                units.xy(s.at.x, s.at.y),
                bends_text(d.bends),
                crossings_text(d.crossings),
                units.len(d.length),
                how.join(", "),
                bends_text(b.bends),
                crossings_text(b.crossings),
                units.len(b.length),
            ))
            .fix(format!(
                "{fix}; that saves {:.0} on the route cost",
                d.cost - b.cost
            ))
            .build(),
    )
}

/// The drawn tie and the redraw, in words: "wire of GND at x 50.8 y 45.72 has 3 bends and 25.4 mm of wire; moving
/// GND to x 99.06 y 80.01, straight below U1.5,6,7, takes 1 bend and 15.24 mm". The redraw's text ends in a comma.
fn message(units: Units, what: &str, at: Pt, j: &Judged) -> String {
    format!(
        "{what} at {} has {} and {} of wire; {} takes {} and {}",
        units.xy(at.x, at.y),
        bends_text(j.bends),
        units.len(j.wire),
        j.best.what,
        bends_text(j.best.bends),
        units.len(j.best.wire),
    )
}

/// Whether the tie has no power or ground symbol but a `PWR_FLAG`
fn is_signal(scene: &Scene, t: usize) -> bool {
    let g = scene.geometry;
    let power = |p: &PinRef| g.symbols[p.symbol].power && !is_flag(&g.symbols[p.symbol]);
    !scene.ties[t].pins.iter().any(power)
}

/// The signal tie's branches that the router draws cheaper, a finding each
fn signal_branches(
    cx: &Ctx,
    scene: &Scene,
    wiring: &Wiring,
    w: &Weights,
    t: usize,
) -> Vec<Finding> {
    let g = scene.geometry;
    let sheet = sheet_subject(cx, scene);
    let units = cx.units();
    let mut out = Vec::new();
    for b in branches(scene, t) {
        let Some(better) = better(scene, wiring, t, &b, (w.min_saving, w.max)) else {
            continue;
        };
        let wire = &g.wires[b.first];
        let Some(item) = scene.items.iter().find(|i| i.uuid == wire.uuid) else {
            continue;
        };
        let s = &g.symbols[b.pin.symbol];
        let pin = &s.pins[b.pin.pin];
        let name = format!("{}.{}", s.reference, pin.number);
        let corners: Vec<String> = better
            .best
            .points
            .iter()
            .map(|p| units.xy(p.x, p.y))
            .collect();
        let best = &better.best.score;
        out.push(
            cx.finding(&META)
                .subject(sheet)
                .item(sheet, format!("{} ({name})", item.name))
                .location(location(scene, item, pin.at))
                .message(format!(
                    "{} from {name} at {} has {}, {} and {} of wire; a wire along {} takes {}, {} and {}",
                    item.name,
                    units.xy(pin.at.x, pin.at.y),
                    bends_text(better.drawn.bends),
                    crossings_text(better.drawn.crossings),
                    units.len(better.drawn.length),
                    corners.join(", "),
                    bends_text(best.bends),
                    crossings_text(best.crossings),
                    units.len(best.length),
                ))
                .fix("redraw the tie the cheaper way")
                .build(),
        );
    }
    out
}

/// `no crossing`, `1 crossing`, `2 crossings`
fn crossings_text(n: usize) -> String {
    match n {
        0 => "no crossing".to_string(),
        1 => "1 crossing".to_string(),
        _ => format!("{n} crossings"),
    }
}

inventory::submit!(Registered(&Draw40));

#[cfg(test)]
mod tests {
    use super::{Pt, crossing};

    #[test]
    fn a_crossing_is_past_both_ends() {
        let h = (Pt::new(0, 5), Pt::new(10, 5));
        assert_eq!(
            crossing(h, (Pt::new(5, 0), Pt::new(5, 10))),
            Some(Pt::new(5, 5))
        );
        assert_eq!(crossing(h, (Pt::new(5, 5), Pt::new(5, 10))), None);
        assert_eq!(crossing(h, (Pt::new(0, 0), Pt::new(0, 10))), None);
    }

    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw40, "draw-40_tie_detour"),
            ["DRAW-40:item wire of GND (U1.5,6,7)|sheet /"]
        );
    }

    #[test]
    fn signal_branch_dropped_straight() {
        // R4's wire runs on past R3's junction inside it: the branch ends there, and is as short as it gets
        assert_eq!(
            crate::testing::fingerprints(&super::Draw40, "draw-40_signal_branch"),
            ["DRAW-40:item wire of R1.1 (R2.1)|sheet /"]
        );
        let opts = crate::RunOptions::default();
        let report = crate::testing::report_with(&super::Draw40, "draw-40_signal_branch", &opts);
        let message = &report.findings[0].message;
        assert!(
            message.ends_with(
                "a wire along x 76.2 y 91.44, x 76.2 y 76.2 takes 0 bends, no crossing and 15.24 mm"
            ),
            "{message}"
        );
    }

    #[test]
    fn power_tie_bent_sideways() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw40, "draw-40_power_sideways"),
            ["DRAW-40:item wire of +5V (R1.1)|sheet /"]
        );
    }

    /// U1.5 runs right and bends once up into its +5V symbol, U1.7 once down into GND: a bend right before the
    /// symbol of a one-pin stub is not counted, so neither is a finding
    #[test]
    fn one_bend_before_the_symbol() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw40, "draw-40_bend_before_symbol"),
            Vec::<String>::new()
        );
    }

    /// U1.5,6,7 run 1.5 steps out to a wire down to a GND on the row of R1's GND: the wire that only lines the
    /// symbol up is no detour, and the symbol stays where it is, so no finding
    #[test]
    fn a_lined_up_symbol_stays() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw40, "draw-40_lined_up"),
            Vec::<String>::new()
        );
    }

    /// The same tie with no symbol to line up with: the redraw says where the symbol goes and counts its bends as
    /// the drawing's are counted (one, where the collector turns)
    #[test]
    fn the_redraw_says_where_the_symbol_goes() {
        assert_eq!(
            message("draw-40_stub_column"),
            "wire of GND at x 86.36 y 72.39 has 1 bend and 31.75 mm of wire; moving GND to x 88.9 y 92.71, \
             straight below U1.5,6,7, takes 1 bend and 27.94 mm"
        );
    }

    /// The symbol moved two steps sideways with a jog: more wire and a bend more, and the same redraw
    #[test]
    fn a_symbol_moved_sideways_keeps_the_redraw() {
        assert_eq!(
            message("draw-40_sideways_symbol"),
            "wire of GND at x 86.36 y 72.39 has 2 bends and 36.83 mm of wire; moving GND to x 88.9 y 92.71, \
             straight below U1.5,6,7, takes 1 bend and 27.94 mm"
        );
    }

    /// The one finding's message on a test schematic
    fn message(schematic: &str) -> String {
        let report = crate::testing::report_with(&super::Draw40, schematic, &Default::default());
        let [f] = &report.findings[..] else {
            panic!("one finding, got {}", report.findings.len());
        };
        f.message.clone()
    }

    /// A straight drop's own rail text would crowd the neighbour pin's rail label (`s10_b200a` U1020): no
    /// candidate survives, so no finding
    #[test]
    fn no_candidate_crowds_the_neighbour_pins_rail() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw40, "draw-40_power_text_clash"),
            Vec::<String>::new()
        );
    }

    /// A straight drop's own wire would run through another pin's label (`s14_adg7421f` U1513, FF): no
    /// candidate survives, so no finding
    #[test]
    fn no_candidate_runs_through_a_label() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw40, "draw-40_wire_through_label"),
            Vec::<String>::new()
        );
    }

    /// Two drops 7.62 mm apart would place two `+3V3_LDO` symbols whose texts overlap (b153b D904, D905): that
    /// redraw is no candidate. The same pair 15.24 mm apart keeps it.
    #[test]
    fn the_drops_clear_each_other() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw40, "draw-40_drops_crowd_each_other"),
            ["DRAW-40:item wire of +3V3_LDO (R3.1, R4.1)|sheet /"]
        );
    }
}
