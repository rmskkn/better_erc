//! A signal wire from a part's pin to the first joint of its net, and the cheapest wire the router finds from that
//! pin to the rest of the net: read by `DRAW-40`

use super::wiring::{Away, Wiring, window};
use draw_check::{End, Route, Score, Segment};
use erc_analysis::scene::{PinRef, Scene};
use erc_model::Pt;

/// The wires from a pin up to the first point where something else joins them
pub(super) struct Branch {
    pub pin: PinRef,
    /// The pin, each corner, the joint
    pub points: Vec<Pt>,
    /// The wire at the pin, by index into the geometry's wires
    pub first: usize,
    /// The wires walked whole, by index into the geometry's wires
    pub wires: Vec<usize>,
    /// The wire the branch ends inside, and what is left of it past the joint
    pub tail: Option<(usize, Segment)>,
}

/// A branch drawn dearer than a wire the router finds
pub(super) struct Better {
    pub drawn: Score,
    pub best: Route,
}

/// The tie's branches with a bend: from each part's pin along wires that nothing else meets, to the first junction,
/// pin, sheet pin, fork or T, at a wire's end or inside it. A pin in the middle of a wire, a pin with two wires, and
/// a stub that ends at a label or nowhere have none. Two pins wired to each other give one branch, from the first.
pub(super) fn branches(scene: &Scene, tie: usize) -> Vec<Branch> {
    let g = scene.geometry;
    let t = &scene.ties[tie];
    let pin_at = |p: &PinRef| g.symbols[p.symbol].pins[p.pin].at;
    let mut out: Vec<Branch> = Vec::new();
    for p in t.pins.iter().filter(|p| !g.symbols[p.symbol].power) {
        let Some(b) = walk(scene, tie, *p) else {
            continue;
        };
        let end = *b.points.last().unwrap_or(&pin_at(p));
        let back = t
            .pins
            .iter()
            .any(|q| pin_at(q) == end && (q.symbol, q.pin) < (p.symbol, p.pin));
        if b.points.len() >= 3 && !back {
            out.push(b);
        }
    }
    out
}

/// The branch from `pin`, or `None` when it has none
fn walk(scene: &Scene, tie: usize, pin: PinRef) -> Option<Branch> {
    let g = scene.geometry;
    let t = &scene.ties[tie];
    let start = g.symbols[pin.symbol].pins[pin.pin].at;
    let pins = t
        .pins
        .iter()
        .filter(|q| (q.symbol, q.pin) != (pin.symbol, pin.pin))
        .map(|q| g.symbols[q.symbol].pins[q.pin].at);
    let sheet_pins = g.sheets.iter().flat_map(|s| s.pins.iter().map(|p| p.at));
    let stops: Vec<Pt> = pins
        .chain(sheet_pins)
        .chain(g.junctions.iter().copied())
        .collect();
    if stops.contains(&start) {
        return None;
    }
    let mut b = Branch {
        pin,
        points: vec![start],
        first: usize::MAX,
        wires: Vec::new(),
        tail: None,
    };
    let mut at = start;
    for _ in 0..t.wires.len() {
        let on: Vec<usize> = t
            .wires
            .iter()
            .copied()
            .filter(|w| !b.wires.contains(w) && g.wires[*w].segment().contains(at))
            .collect();
        let [w] = on[..] else {
            // A fork ends the branch; a dead end, or a fork right at the pin, is no branch
            return (on.len() >= 2 && at != start).then_some(b);
        };
        let s = g.wires[w].segment();
        if at != s.a && at != s.b {
            // A T onto the middle of a wire
            return (at != start).then_some(b);
        }
        if b.first == usize::MAX {
            b.first = w;
        }
        let far = if at == s.a { s.b } else { s.a };
        // The first joint along the wire: a stop, or another wire's end on it
        let ends = t
            .wires
            .iter()
            .filter(|o| **o != w)
            .flat_map(|o| [g.wires[*o].a, g.wires[*o].b]);
        let next = stops
            .iter()
            .copied()
            .chain(ends)
            .filter(|p| *p != at && s.contains(*p))
            .min_by_key(|p| (p.x - at.x).abs() + (p.y - at.y).abs())
            .unwrap_or(far);
        let n = b.points.len();
        if n >= 2 && straight(b.points[n - 2], at, next) {
            b.points[n - 1] = next;
        } else {
            b.points.push(next);
        }
        if next != far {
            b.tail = Some((w, Segment::new(next, far)));
            return Some(b);
        }
        b.wires.push(w);
        at = next;
        if stops.contains(&at) {
            return Some(b);
        }
    }
    None
}

/// Whether `b` lies on the line from `a` through `c`, running on the same way
fn straight(a: Pt, b: Pt, c: Pt) -> bool {
    let same = |u: i64, v: i64| u.signum() == v.signum();
    (a.x == b.x && b.x == c.x && same(b.y - a.y, c.y - b.y))
        || (a.y == b.y && b.y == c.y && same(b.x - a.x, c.x - b.x))
}

/// The cheapest wire from the branch's pin to the rest of its tie, when it saves `min_saving` on the branch as drawn,
/// the branch runs more than `detour_max` times its length, and it takes fewer bends or crossings and no more of
/// either: a shorter wire alone is no fault
pub(super) fn better(
    scene: &Scene,
    wiring: &Wiring,
    tie: usize,
    b: &Branch,
    (min_saving, detour_max): (f64, f64),
) -> Option<Better> {
    let g = scene.geometry;
    let t = &scene.ties[tie];
    let pin = &g.symbols[b.pin.symbol].pins[b.pin.pin];
    let from = [End::Point(pin.at, Some(pin.outward))];
    let wires = t
        .wires
        .iter()
        .filter(|w| !b.wires.contains(w) && b.tail.is_none_or(|(t, _)| t != **w))
        .map(|w| End::On(g.wires[*w].segment()))
        .chain(b.tail.map(|(_, rest)| End::On(rest)));
    let pins = t
        .pins
        .iter()
        .filter(|q| (q.symbol, q.pin) != (b.pin.symbol, b.pin.pin) && !g.symbols[q.symbol].power)
        .map(|q| &g.symbols[q.symbol].pins[q.pin])
        .map(|q| End::Point(q.at, Some(q.outward.opposite())));
    let to: Vec<End> = wires.chain(pins).collect();
    if to.is_empty() {
        return None;
    }
    // A cheaper wire is shorter than the branch, so it stays near it
    let w = window(scene, b.points.iter().copied())?;
    let map = wiring.map(scene, &[tie], &Away::default(), w, pin.at)?;
    let drawn = map.score(&wiring.weights, &b.points);
    let limit = drawn.cost - min_saving;
    if limit <= 0.0 {
        return None;
    }
    let best = map.route(&wiring.weights, &from, &to, limit)?;
    let detour = drawn.length as f64 > detour_max * best.score.length as f64;
    let simpler = fewer(&best.score, &drawn);
    (detour && simpler && best.score.cost + min_saving <= drawn.cost)
        .then_some(Better { drawn, best })
}

/// Whether `new` takes fewer bends or fewer crossings than `old`, and no more of either
pub(super) fn fewer(new: &Score, old: &Score) -> bool {
    let less = new.bends < old.bends || new.crossings < old.crossings;
    less && new.bends <= old.bends && new.crossings <= old.crossings
}
