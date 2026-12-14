//! A part put elsewhere with its wires drawn again: shifted on the grid, turned and mirrored, each of its nets routed
//! from the moved pin to what its wires joined, and scored against the wires as drawn. Read by `DRAW-40`.

use super::branch::fewer;
use super::wiring::{Away, GRID, REACH, Wiring, of_symbol, window};
use draw_check::{End, Map, Route, Score, Segment};
use erc_analysis::scene::{Item, ItemKind, Scene};
use erc_model::LabelKind;
use erc_model::Pt;
use erc_model::geometry::{Dir, Rect};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// How far a part is tried from where it stands, in grid steps each way
const SPAN: i64 = 16;

/// Most places that keep their margins whose wires are routed, the nearest estimate first
const ROUTES_MAX: usize = 32;

/// Most pieces a net's wires join: more and they are a rail's or a bus's, not the part's
const PIECES_MAX: usize = 4;

/// How far along its wires a part's pin reaches the pins and ports its wires are drawn to
const DEPTH: i64 = 3 * REACH;

/// What a part is weighed under
pub(super) struct Limits {
    /// Most nets wired to parts that stay a part may have to be weighed
    pub nets_max: usize,
    /// Most pins a part with more than `nets_max` may have to be weighed, the rest of its pins hanging on what moves
    /// with it
    pub pins_max: usize,
    /// Cost a place must save on the wires as drawn to be a finding
    pub saving: f64,
}

/// A move: mirrored left to right about `from` when `mirror`, turned `k` quarter turns clockwise about it, then
/// `from` onto `to`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Pose {
    pub from: Pt,
    pub to: Pt,
    pub k: u8,
    pub mirror: bool,
}

impl Pose {
    /// Whether the part stays where it stands, as drawn
    pub fn stays(&self) -> bool {
        self.from == self.to && self.k == 0 && !self.mirror
    }

    /// Where a point of the part lands
    pub fn pt(self, p: Pt) -> Pt {
        let (mut x, mut y) = (p.x - self.from.x, p.y - self.from.y);
        if self.mirror {
            x = -x;
        }
        for _ in 0..self.k {
            (x, y) = (-y, x);
        }
        Pt::new(self.to.x + x, self.to.y + y)
    }

    fn dir(self, d: Dir) -> Dir {
        let d = match (self.mirror, d) {
            (true, Dir::Left) => Dir::Right,
            (true, Dir::Right) => Dir::Left,
            _ => d,
        };
        (0..self.k).fold(d, |d, _| match d {
            Dir::Right => Dir::Down,
            Dir::Down => Dir::Left,
            Dir::Left => Dir::Up,
            Dir::Up => Dir::Right,
        })
    }

    /// A drawn box moved; a text keeps its size and moves with its centre
    fn rect(self, item: &Item) -> Rect {
        if item.kind.is_text() {
            let c = self.pt(item.rect.center());
            let (hw, hh) = (item.rect.width() / 2, item.rect.height() / 2);
            Rect::of(Pt::new(c.x - hw, c.y - hh), Pt::new(c.x + hw, c.y + hh))
        } else {
            Rect::of(self.pt(item.rect.min), self.pt(item.rect.max))
        }
    }
}

/// A part's net as drawn about it
struct Net {
    tie: usize,
    /// The part's pin on it, by index into the symbol's pins
    pin: usize,
    /// The stretches of wire drawn again when the part moves: those from its pin to the pins and ports near it
    wires: Vec<Segment>,
    /// The file's wires they are cut from, by UUID; what is left of them stays
    cut: Vec<String>,
    /// What is left of the cut wires past the stretches that go
    rest: Vec<Segment>,
    /// What the stretches join: a pin, a port, the wires that stay. Each set is one piece of what stays, reached once.
    goals: Vec<Vec<End>>,
    /// The stretches' corners as drawn
    bends: usize,
}

/// What moves with a part: on its pins wired to no other part, the power symbols, labels and wires
#[derive(Default)]
struct Carried {
    symbols: Vec<usize>,
    /// Wires and labels, by UUID
    drawn: Vec<String>,
}

/// An item of a part as placed: its box, its kind, its tie, and whether it is carried rather than the part's own
type Moved = (Rect, ItemKind, Option<usize>, bool);

/// An item that stays where it is drawn: its box, its kind, its tie
type Stays = (Rect, ItemKind, Option<usize>);

/// A part that saves on its wires put elsewhere
pub(super) struct Placed {
    pub symbol: usize,
    /// Whether power symbols, labels or their wires on its other pins move with it
    pub carries: bool,
    /// The ties of its nets
    pub ties: Vec<usize>,
    pub pose: Pose,
    pub drawn: Score,
    pub best: Score,
}

/// The parts on the sheet with at most `nets_max` nets whose wires cost `saving` less with the part where it stands
/// or put elsewhere: shifted up to [`SPAN`] grid steps each way, turned and mirrored. Each net's wires to the pins
/// and ports near the part are routed again from the placed pin, a tree joining each piece of what stays, keeping
/// the clearance margins and crossing the nets routed before at a cost. A place that keeps its margins is tried
/// nearest estimate first, and counts only where its wires take fewer bends or crossings than drawn and no more of
/// either; a part whose wires as drawn waste less than `saving` on straight lines is left as it is.
pub(super) fn placements(scene: &Scene, wiring: &Wiring, limits: &Limits) -> Vec<Placed> {
    let g = scene.geometry;
    let mut tie_of: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for (t, tie) in scene.ties.iter().enumerate() {
        for p in &tie.pins {
            tie_of.insert((p.symbol, p.pin), t);
        }
    }
    let mut out = Vec::new();
    for (i, s) in g.symbols.iter().enumerate() {
        if s.power || s.pins.is_empty() || s.pins.len() > limits.pins_max {
            continue;
        }
        let Some((nets, carried)) = nets_of(scene, i, &tie_of, limits.nets_max) else {
            continue;
        };
        if let Some(p) = weigh(scene, wiring, limits, i, (&nets, &carried)) {
            out.push(p);
        }
    }
    // Parts on one net weigh the same wires: the one that saves most speaks for them
    out.sort_by(|a, b| (b.drawn.cost - b.best.cost).total_cmp(&(a.drawn.cost - a.best.cost)));
    let mut said: BTreeSet<usize> = BTreeSet::new();
    out.retain(|p| {
        let fresh = !p.ties.iter().any(|t| said.contains(t));
        said.extend(p.ties.iter().copied());
        fresh
    });
    out
}

/// The part's nets, each on its own tie and wired at its pin, and what moves with it; `None` for a part that is
/// not so. A part with at most `nets_max` pins weighs every net; a larger one carries what hangs on a pin wired to
/// no other part, and weighs at most `nets_max` nets that are
fn nets_of(
    scene: &Scene,
    symbol: usize,
    tie_of: &BTreeMap<(usize, usize), usize>,
    nets_max: usize,
) -> Option<(Vec<Net>, Carried)> {
    let g = scene.geometry;
    let s = &g.symbols[symbol];
    let large = s.pins.len() > nets_max;
    let mut nets = Vec::new();
    let mut carried = Carried::default();
    for (k, pin) in s.pins.iter().enumerate() {
        if g.no_connects.contains(&pin.at) {
            continue;
        }
        let tie = *tie_of.get(&(symbol, k))?;
        if large && hangs(scene, tie, symbol, pin.at, &mut carried) {
            continue;
        }
        if nets.iter().any(|n: &Net| n.tie == tie) {
            return None;
        }
        nets.push(net(scene, tie, (symbol, k), large)?);
    }
    (!nets.is_empty() && nets.len() <= nets_max).then_some((nets, carried))
}

/// Whether the wires at the pin join no other part's pin and no sheet pin, only power symbols, labels and the part's
/// own pins, and stay within [`REACH`] of its body: then they, their power symbols and labels go into `carried`
fn hangs(scene: &Scene, tie: usize, symbol: usize, at: Pt, carried: &mut Carried) -> bool {
    let g = scene.geometry;
    let t = &scene.ties[tie];
    let mut points: Vec<Pt> = vec![at];
    let mut wires: BTreeSet<usize> = BTreeSet::new();
    let mut grew = true;
    while grew {
        grew = false;
        for w in &t.wires {
            let seg = g.wires[*w].segment();
            let meets = |q: &usize| {
                let o = g.wires[*q].segment();
                o.contains(seg.a) || o.contains(seg.b)
            };
            let joins = points.iter().any(|q| seg.contains(*q)) || wires.iter().any(meets);
            if joins && wires.insert(*w) {
                points.extend([seg.a, seg.b]);
                grew = true;
            }
        }
    }
    let on = |q: Pt| points.contains(&q) || wires.iter().any(|w| g.wires[*w].segment().contains(q));
    let others = t
        .pins
        .iter()
        .filter(|p| on(g.symbols[p.symbol].pins[p.pin].at));
    let mut symbols = Vec::new();
    for p in others {
        let other = &g.symbols[p.symbol];
        if other.power {
            symbols.push(p.symbol);
        } else if p.symbol != symbol {
            return false;
        }
    }
    let sheet = g.sheets.iter().flat_map(|s| &s.pins).any(|q| on(q.at));
    // Stubs only: a wire that runs off far from the part is a line of its own
    let body = scene
        .items
        .iter()
        .filter(|i| i.owner == Some(symbol) && i.kind == ItemKind::Body);
    let Some(near) = Rect::around(body.flat_map(|i| [i.rect.min, i.rect.max])) else {
        return false;
    };
    let near = near.grown(REACH);
    let far = points.iter().any(|q| !near.contains(*q));
    if sheet || far {
        return false;
    }
    for s in symbols {
        if !carried.symbols.contains(&s) {
            carried.symbols.push(s);
        }
    }
    let labels = t.labels.iter().map(|l| &g.labels[*l]).filter(|l| on(l.at));
    let drawn = wires
        .iter()
        .map(|w| &g.wires[*w].uuid)
        .chain(labels.map(|l| &l.uuid));
    for u in drawn {
        if !carried.drawn.contains(u) {
            carried.drawn.push(u.clone());
        }
    }
    true
}

/// The window a part's wires are routed in: the part, its wires that go and [`REACH`] around them, on the paper
fn wide(scene: &Scene, symbol: usize, nets: &[Net]) -> Option<Rect> {
    let items = scene.items.iter().filter(|i| i.owner == Some(symbol));
    let wires = nets.iter().flat_map(|n| &n.wires).flat_map(|w| [w.a, w.b]);
    window(
        scene,
        items.flat_map(|i| [i.rect.min, i.rect.max]).chain(wires),
    )
}

/// A stretch of a tie's wire between two points where something meets it, and the wire it is cut from
type Stretch = (Pt, Pt, usize);

/// The net at the pin: the stretches of wire from it to each pin and port near the part it reaches within [`DEPTH`]
/// along the wires, and what stays grouped by the pieces it is joined in without them; `None` when the pin has no
/// wire, another of the part's pins is on the net, it reaches nothing near, or more than [`PIECES_MAX`] pieces.
/// A part that `taps` lines drawn between others leaves their wires: only its own branch goes.
fn net(scene: &Scene, tie: usize, (symbol, pin): (usize, usize), taps: bool) -> Option<Net> {
    let g = scene.geometry;
    let t = &scene.ties[tie];
    let at = g.symbols[symbol].pins[pin].at;
    if t.pins.iter().any(|p| p.symbol == symbol && p.pin != pin) {
        return None;
    }
    // What the wires join: other parts' pins, met against the way they point, ports and sheet pins; each with the
    // box that stands for it, a part's body or the point itself
    let body = |k: usize| {
        let items = scene
            .items
            .iter()
            .filter(|i| i.owner == Some(k) && i.kind == ItemKind::Body);
        Rect::around(items.flat_map(|i| [i.rect.min, i.rect.max]))
    };
    let mut stops: Vec<(Pt, End, Rect)> = Vec::new();
    for p in t.pins.iter().filter(|p| p.symbol != symbol) {
        let q = &g.symbols[p.symbol].pins[p.pin];
        let what = body(p.symbol).unwrap_or(Rect::of(q.at, q.at));
        stops.push((q.at, End::Point(q.at, Some(q.outward.opposite())), what));
    }
    for l in t.labels.iter().map(|l| &g.labels[*l]) {
        if matches!(l.kind, LabelKind::Global | LabelKind::Hierarchical) {
            stops.push((l.at, End::Point(l.at, None), Rect::of(l.at, l.at)));
        }
    }
    let on_tie = |q: Pt| t.wires.iter().any(|w| g.wires[*w].segment().contains(q));
    for q in g.sheets.iter().flat_map(|s| s.pins.iter().map(|p| p.at)) {
        if on_tie(q) {
            stops.push((q, End::Point(q, None), Rect::of(q, q)));
        }
    }
    let ends: Vec<(Pt, End)> = stops.iter().map(|(p, e, _)| (*p, *e)).collect();
    let stretches = stretches(scene, tie, &ends, at);
    let (dist, prev) = walk(&stretches, at, None)?;
    // Only what stands near the part is wired to it: a far end of the net stays where its wire runs out
    let part = body(symbol)?.grown(REACH);
    let near: Vec<(Pt, End)> = stops
        .iter()
        .filter(|(p, _, what)| dist.contains_key(p) && what.overlaps(part))
        .map(|(p, e, _)| (*p, *e))
        .collect();
    if near.is_empty() {
        return None;
    }
    let mut go: BTreeSet<usize> = BTreeSet::new();
    for (p, _) in &near {
        go.extend(path(&stretches, &prev, *p));
    }
    // On a part that taps the lines of others, the wires between the other stops, not through the pin, are theirs
    // and stay: only the part's branch goes
    for (p, _) in near.iter().filter(|_| taps) {
        let Some((dist, prev)) = walk(&stretches, *p, Some(at)) else {
            continue;
        };
        for (q, _) in near.iter().filter(|(q, _)| dist.contains_key(q)) {
            for e in path(&stretches, &prev, *q) {
                go.remove(&e);
            }
        }
    }
    let goals = pieces(&stretches, &go, &near);
    if goals.is_empty() || goals.len() > PIECES_MAX {
        return None;
    }
    let cut: BTreeSet<usize> = go.iter().map(|e| stretches[*e].2).collect();
    let rest = (0..stretches.len())
        .filter(|e| !go.contains(e) && cut.contains(&stretches[*e].2))
        .map(|e| Segment::new(stretches[e].0, stretches[e].1))
        .collect();
    let stop_at: BTreeSet<Pt> = ends.iter().map(|(p, _)| *p).collect();
    Some(Net {
        tie,
        pin,
        wires: go
            .iter()
            .map(|e| Segment::new(stretches[*e].0, stretches[*e].1))
            .collect(),
        cut: cut.iter().map(|w| g.wires[*w].uuid.clone()).collect(),
        rest,
        goals,
        bends: corners(scene, &stretches, &go, &stop_at),
    })
}

/// The tie's wires cut at every point where something meets them: a wire's end, a junction, a pin, a port, the pin
/// the walk starts from
fn stretches(scene: &Scene, tie: usize, stops: &[(Pt, End)], from: Pt) -> Vec<Stretch> {
    let g = scene.geometry;
    let t = &scene.ties[tie];
    let mut points: BTreeSet<Pt> = t
        .wires
        .iter()
        .flat_map(|w| [g.wires[*w].a, g.wires[*w].b])
        .collect();
    points.extend(g.junctions.iter().copied());
    points.extend(stops.iter().map(|(p, _)| *p));
    points.insert(from);
    let mut out = Vec::new();
    for w in &t.wires {
        let seg = g.wires[*w].segment();
        let mut on: Vec<Pt> = points
            .iter()
            .copied()
            .filter(|p| seg.contains(*p))
            .collect();
        on.sort_by_key(|p| (p.x - seg.a.x).abs() + (p.y - seg.a.y).abs());
        out.extend(on.windows(2).map(|p| (p[0], p[1], *w)));
    }
    out
}

/// The stretches back from `to` along `prev` of a [`walk`]
fn path(stretches: &[Stretch], prev: &BTreeMap<Pt, usize>, to: Pt) -> Vec<usize> {
    let mut out = Vec::new();
    let mut q = to;
    while let Some(e) = prev.get(&q) {
        out.push(*e);
        let (a, b, _) = stretches[*e];
        q = if a == q { b } else { a };
    }
    out
}

/// The shortest way along the stretches from `from` to each point within [`DEPTH`]: its length, and the stretch it
/// is reached by, never going on past `past`; `None` when no wire meets `from`
fn walk(
    stretches: &[Stretch],
    from: Pt,
    past: Option<Pt>,
) -> Option<(BTreeMap<Pt, i64>, BTreeMap<Pt, usize>)> {
    let mut at: BTreeMap<Pt, Vec<usize>> = BTreeMap::new();
    for (e, (a, b, _)) in stretches.iter().enumerate() {
        at.entry(*a).or_default().push(e);
        at.entry(*b).or_default().push(e);
    }
    at.get(&from)?;
    let mut dist: BTreeMap<Pt, i64> = BTreeMap::from([(from, 0)]);
    let mut prev: BTreeMap<Pt, usize> = BTreeMap::new();
    let mut heap = BinaryHeap::from([Reverse((0, from))]);
    while let Some(Reverse((d, p))) = heap.pop() {
        if dist.get(&p).is_some_and(|x| *x < d) || past == Some(p) {
            continue;
        }
        for e in at.get(&p).into_iter().flatten() {
            let (a, b, _) = stretches[*e];
            let q = if a == p { b } else { a };
            let nd = d + (a.x - b.x).abs() + (a.y - b.y).abs();
            if nd <= DEPTH && dist.get(&q).is_none_or(|x| nd < *x) {
                dist.insert(q, nd);
                prev.insert(q, *e);
                heap.push(Reverse((nd, q)));
            }
        }
    }
    dist.remove(&from);
    Some((dist, prev))
}

/// What stays, grouped: the stretches that stay by the pieces they touch each other in, those that meet the
/// stretches that go; and each stop reached, with the piece it lies on or alone
fn pieces(stretches: &[Stretch], go: &BTreeSet<usize>, near: &[(Pt, End)]) -> Vec<Vec<End>> {
    let stay: Vec<usize> = (0..stretches.len()).filter(|e| !go.contains(e)).collect();
    let mut root: Vec<usize> = (0..stay.len()).collect();
    let find = |root: &Vec<usize>, mut i: usize| {
        while root[i] != i {
            i = root[i];
        }
        i
    };
    let mut by_point: BTreeMap<Pt, Vec<usize>> = BTreeMap::new();
    for (k, e) in stay.iter().enumerate() {
        let (a, b, _) = stretches[*e];
        by_point.entry(a).or_default().push(k);
        by_point.entry(b).or_default().push(k);
    }
    for ks in by_point.values() {
        for pair in ks.windows(2) {
            let (x, y) = (find(&root, pair[0]), find(&root, pair[1]));
            root[x] = y;
        }
    }
    let touched: BTreeSet<Pt> = go
        .iter()
        .flat_map(|e| [stretches[*e].0, stretches[*e].1])
        .collect();
    let mut sets: BTreeMap<usize, Vec<End>> = BTreeMap::new();
    let mut meets: BTreeSet<usize> = BTreeSet::new();
    for p in &touched {
        for k in by_point.get(p).into_iter().flatten() {
            meets.insert(find(&root, *k));
        }
    }
    for (k, e) in stay.iter().enumerate() {
        let r = find(&root, k);
        if meets.contains(&r) {
            let (a, b, _) = stretches[*e];
            sets.entry(r).or_default().push(End::On(Segment::new(a, b)));
        }
    }
    let mut out: Vec<Vec<End>> = Vec::new();
    for (p, end) in near {
        let on = by_point
            .get(p)
            .and_then(|ks| ks.first())
            .map(|k| find(&root, *k));
        match on.filter(|r| sets.contains_key(r)) {
            Some(r) => sets.entry(r).or_default().push(*end),
            None => out.push(vec![*end]),
        }
    }
    out.extend(sets.into_values());
    out
}

/// The corners of the stretches that go: a point where exactly two stretches meet, both going, at a right angle,
/// with no junction, pin or port there
fn corners(
    scene: &Scene,
    stretches: &[Stretch],
    go: &BTreeSet<usize>,
    stops: &BTreeSet<Pt>,
) -> usize {
    let mut at: BTreeMap<Pt, Vec<usize>> = BTreeMap::new();
    for (e, (a, b, _)) in stretches.iter().enumerate() {
        at.entry(*a).or_default().push(e);
        at.entry(*b).or_default().push(e);
    }
    at.iter()
        .filter(|(p, es)| {
            let [x, y] = es[..] else { return false };
            let upright = |e: usize| stretches[e].0.x == stretches[e].1.x;
            go.contains(&x)
                && go.contains(&y)
                && upright(x) != upright(y)
                && !stops.contains(p)
                && !scene.geometry.junctions.contains(p)
        })
        .count()
}

/// The wires as drawn: each net scored on its own, crossing the nets after it and the rest of the sheet
fn drawn(scene: &Scene, wiring: &Wiring, nets: &[Net], window: Rect, anchor: Pt) -> Option<Score> {
    let mut total = Score::default();
    let mut gone: Vec<String> = Vec::new();
    let mut rest: Vec<Segment> = Vec::new();
    for n in nets {
        let away = Away {
            gone: &gone,
            ..Away::default()
        };
        let mut map = wiring.map(scene, &[n.tie], &away, window, anchor)?;
        for seg in &rest {
            map.wire(*seg);
        }
        for w in &n.wires {
            add(&mut total, map.score(&wiring.weights, &[w.a, w.b]));
        }
        total.bends += n.bends;
        total.cost += wiring.weights.bend * n.bends as f64;
        gone.extend(n.cut.iter().cloned());
        rest.extend(n.rest.iter().copied());
    }
    Some(total)
}

fn add(total: &mut Score, s: Score) {
    total.cost += s.cost;
    total.length += s.length;
    total.bends += s.bends;
    total.crossings += s.crossings;
}

/// How far a point is from an end, along the grid
fn reach(p: Pt, e: &End) -> i64 {
    let r = match e {
        End::Point(q, _) => Rect::of(*q, *q),
        End::On(s) => s.bbox(),
    };
    let dx = (r.min.x - p.x).max(p.x - r.max.x).max(0);
    let dy = (r.min.y - p.y).max(p.y - r.max.y).max(0);
    dx + dy
}

/// The least wire the nets take from these pins: for each net, the farthest of its pieces from the pin
fn least(nets: &[Net], pins: &[Pt]) -> i64 {
    nets.iter()
        .zip(pins)
        .map(|(n, p)| {
            let near = |set: &Vec<End>| set.iter().map(|e| reach(*p, e)).min().unwrap_or(0);
            n.goals.iter().map(near).max().unwrap_or(0)
        })
        .sum()
}

/// The part's best place, where it stands or elsewhere, when it saves `saving` on the wires as drawn
fn weigh(
    scene: &Scene,
    wiring: &Wiring,
    limits: &Limits,
    symbol: usize,
    (nets, carried): (&[Net], &Carried),
) -> Option<Placed> {
    let g = scene.geometry;
    let s = &g.symbols[symbol];
    let mut symbols = vec![symbol];
    symbols.extend(carried.symbols.iter().copied());
    // The part and what moves with it
    let moves = |i: &Item| {
        let owned = i.owner.is_some_and(|o| symbols.contains(&o)) && of_symbol(i.kind);
        owned || carried.drawn.contains(&i.uuid)
    };
    let part: Vec<&Item> = scene.items.iter().filter(|i| moves(i)).collect();
    let span = Rect::around(part.iter().flat_map(|i| [i.rect.min, i.rect.max]))?;
    let w = wide(scene, symbol, nets)?;
    let pin_at = |n: &Net| s.pins[n.pin].at;
    let here: Vec<Pt> = nets.iter().map(pin_at).collect();
    let drawn = drawn(scene, wiring, nets, w, here[0])?;
    let per = |nm: i64| wiring.weights.len * nm as f64 / wiring.weights.step.max(1) as f64;
    // Wires near straight from where the part stands leave nothing a move could save
    if drawn.cost - per(least(nets, &here)) < limits.saving {
        return None;
    }
    let mut gone: Vec<String> = nets.iter().flat_map(|n| n.cut.iter().cloned()).collect();
    let ties: Vec<usize> = nets.iter().map(|n| n.tie).collect();
    let labels = ties.iter().flat_map(|t| &scene.ties[*t].labels);
    for l in labels.map(|l| &g.labels[*l]) {
        let local = l.kind == LabelKind::Local;
        let on = nets.iter().flat_map(|n| &n.wires).any(|w| w.contains(l.at));
        if local && on {
            gone.push(l.uuid.clone());
        }
    }
    gone.extend(carried.drawn.iter().cloned());
    let away = Away {
        symbols: &symbols,
        gone: &gone,
        ..Away::default()
    };
    // The wires drawn again with the part where it stands: a move must do better than that
    let stand = Pose {
        from: s.at,
        to: s.at,
        k: 0,
        mirror: false,
    };
    let still: Vec<Moved> = part
        .iter()
        .map(|i| (i.rect, i.kind, i.tie, i.owner != Some(symbol)))
        .collect();
    let redrawn = rewired(
        scene,
        wiring,
        (nets, s),
        &away,
        &still,
        stand,
        w,
        drawn.cost,
    );
    let mut best: Option<(Score, Pose)> = redrawn.filter(|r| fewer(r, &drawn)).map(|r| (r, stand));
    let mut tries: Vec<(f64, i64, Pose)> = Vec::new();
    let mut layouts: BTreeSet<Vec<(Pt, u8)>> = BTreeSet::from([layout(s, nets, stand)]);
    // A power symbol carried keeps pointing the way it is drawn: the part only shifts or mirrors left to right
    let turns = if carried.symbols.is_empty() { 4 } else { 1 };
    for mirror in [false, true] {
        for k in 0..turns {
            for dx in -SPAN..=SPAN {
                for dy in -SPAN..=SPAN {
                    let to = Pt::new(s.at.x + dx * GRID, s.at.y + dy * GRID);
                    let pose = Pose {
                        from: s.at,
                        to,
                        k,
                        mirror,
                    };
                    let pins: Vec<Pt> = here.iter().map(|p| pose.pt(*p)).collect();
                    let lower = per(least(nets, &pins));
                    if lower + limits.saving > drawn.cost || !w.contains(pins[0]) {
                        continue;
                    }
                    tries.push((lower, dx.abs() + dy.abs(), pose));
                }
            }
        }
    }
    tries.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let near = w.grown(span.width().max(span.height()));
    let mut fixed: Vec<Stays> = scene
        .items
        .iter()
        .filter(|i| !moves(i) && !gone.contains(&i.uuid) && i.rect.overlaps(near))
        .map(|i| (i.rect, i.kind, i.tie))
        .collect();
    // What is left of the cut wires stays too
    for n in nets {
        let rest = n
            .rest
            .iter()
            .map(|w| (Rect::of(w.a, w.b), ItemKind::Wire, Some(n.tie)));
        fixed.extend(rest);
    }
    let mut routed = 0;
    for (_, _, pose) in tries {
        if routed >= ROUTES_MAX {
            break;
        }
        if !layouts.insert(layout(s, nets, pose)) {
            continue;
        }
        let moved: Vec<Moved> = part
            .iter()
            .map(|i| (pose.rect(i), i.kind, i.tie, i.owner != Some(symbol)))
            .collect();
        if !fits(wiring, &moved, &fixed, &ties) {
            continue;
        }
        routed += 1;
        let limit = [best.as_ref().map(|b| b.0.cost), redrawn.map(|r| r.cost)]
            .into_iter()
            .flatten()
            .fold(drawn.cost - limits.saving, f64::min);
        let Some(score) = rewired(scene, wiring, (nets, s), &away, &moved, pose, w, limit) else {
            continue;
        };
        let cheaper = redrawn.is_none_or(|r| score.cost < r.cost);
        if cheaper && fewer(&score, &drawn) {
            best = Some((score, pose));
        }
    }
    let (best, pose) = best?;
    (best.cost + limits.saving <= drawn.cost).then_some(Placed {
        symbol,
        carries: !carried.symbols.is_empty() || !carried.drawn.is_empty(),
        ties,
        pose,
        drawn,
        best,
    })
}

/// Where the part's wired pins stand and which way they point, as placed
fn layout(s: &erc_model::geometry::DrawnSymbol, nets: &[Net], pose: Pose) -> Vec<(Pt, u8)> {
    nets.iter()
        .map(|n| {
            let p = &s.pins[n.pin];
            (pose.pt(p.at), pose.dir(p.outward) as u8)
        })
        .collect()
}

/// Whether the moved part keeps its margins to everything that stays; a pin may meet the wires of its own net that
/// stay, the body, another pin and what the part carries may not
fn fits(wiring: &Wiring, moved: &[Moved], fixed: &[Stays], ties: &[usize]) -> bool {
    !fixed.iter().any(|(rect, fkind, ftie)| {
        let own = fkind.is_wire() && ftie.is_some_and(|t| ties.contains(&t));
        moved.iter().any(|(r, kind, tie, carried)| {
            if kind.is_wire() && fkind.is_wire() {
                // A carried wire would join or cross what stays
                return r.touches(*rect);
            }
            if own && !carried {
                return match kind {
                    ItemKind::Body => r.overlaps(*rect),
                    ItemKind::Pin => tie != ftie && r.touches(*rect),
                    _ => false,
                };
            }
            let m = wiring.margin(*kind).max(wiring.margin(*fkind));
            r.grown(m).overlaps(*rect)
        })
    })
}

/// The nets routed again from the part placed by `pose`, each a tree from the moved pin to every piece of what
/// stays, crossing the nets routed before it; `None` when one has no route or the total passes `limit`
#[expect(clippy::too_many_arguments)]
fn rewired(
    scene: &Scene,
    wiring: &Wiring,
    (nets, s): (&[Net], &erc_model::geometry::DrawnSymbol),
    away: &Away,
    moved: &[Moved],
    pose: Pose,
    window: Rect,
    limit: f64,
) -> Option<Score> {
    let mut total = Score::default();
    let mut drawn: Vec<Segment> = Vec::new();
    for n in nets {
        let pin = &s.pins[n.pin];
        let at = pose.pt(pin.at);
        let mut map = wiring.map(scene, &[n.tie], away, window, at)?;
        for (r, kind, _, _) in moved {
            if kind.is_wire() {
                map.wire(Segment::new(r.min, r.max));
            } else if !kind.is_text() {
                map.block(*r);
            }
        }
        for seg in drawn.iter().chain(nets.iter().flat_map(|m| &m.rest)) {
            map.wire(*seg);
        }
        let tree = tree(
            &map,
            wiring,
            (at, pose.dir(pin.outward)),
            &n.goals,
            limit - total.cost,
        )?;
        for r in tree {
            drawn.extend(r.points.windows(2).map(|p| Segment::new(p[0], p[1])));
            add(&mut total, r.score);
        }
        if total.cost > limit {
            return None;
        }
    }
    Some(total)
}

/// Routes from the pin to each piece in turn, the nearest first, each starting anywhere on the tree so far or on
/// the wires of a piece it has joined
fn tree(
    map: &Map,
    wiring: &Wiring,
    (at, out): (Pt, Dir),
    goals: &[Vec<End>],
    limit: f64,
) -> Option<Vec<Route>> {
    let mut starts = vec![End::Point(at, Some(out))];
    let mut left: Vec<&Vec<End>> = goals.iter().collect();
    let mut routes: Vec<Route> = Vec::new();
    let mut spent = 0.0;
    while !left.is_empty() {
        let to: Vec<End> = left.iter().flat_map(|s| s.iter().copied()).collect();
        let r = map.route(&wiring.weights, &starts, &to, limit - spent)?;
        let end = *r.points.last()?;
        let hit = left
            .iter()
            .position(|set| set.iter().any(|e| reach(end, e) == 0))?;
        let joined = left.remove(hit);
        starts.extend(joined.iter().filter(|e| matches!(e, End::On(_))).copied());
        spent += r.score.cost;
        starts.extend(
            r.points
                .windows(2)
                .map(|p| End::On(Segment::new(p[0], p[1]))),
        );
        if r.points.len() == 1 {
            starts.push(End::Point(end, None));
        }
        routes.push(r);
    }
    Some(routes)
}
