//! Passes 5 and 6: each bus, then each net, routed between neighbour blocks on the grid with the `DRAW-56` router.
//! A wire starts where its pin's stub leaves the block's zone, so no wire runs on a block's outline or through its
//! name; a bus starts on the line along its members' pins. A join with no route under the cost limit keeps its
//! labels. The proposal of each start is scored, and the cheapest is kept when it leaves fewer joins to labels than
//! the drawing does.

use super::columns::{self, Graph, Layout};
use super::ports::{self, Area, Buses, CLEAR, GRID, Placed};
use super::{
    Block, Bundle, BusDrawn, Drawn, LabelStub, PinTag, Port, Proposal, Settings, SheetNet,
};
use draw_check::{End, Map, Segment, Weights};
use erc_model::Pt;
use erc_model::geometry::{Dir, Rect};
use std::collections::{BTreeMap, BTreeSet};

/// A route may cost this many times the straight distance between its ends, plus `SLACK` steps
const DETOUR: f64 = 2.0;
const SLACK: f64 = 8.0;
/// Weights of the proposal's cost past its joins: per bend, per wire step, per crossing
const PER_BEND: f64 = 0.01;
const PER_STEP: f64 = 0.0005;
const PER_CROSSING: f64 = 0.05;
/// Room a route may take around its ends: 25.4 mm
const ROOM: i64 = 25_400_000;

/// The best placement of a sheet's blocks, or the drawing as it is when none leaves fewer joins to labels
pub(super) fn propose(
    blocks: &[Block],
    nets: &[SheetNet],
    bundles: &[Bundle],
    page: (i64, i64),
    s: &Settings,
) -> Proposal {
    let before: usize = nets.iter().map(|n| n.joins).sum();
    let area = Area::of(page);
    let at: Vec<Rect> = blocks.iter().map(|b| b.rect).collect();
    let extent = at.iter().copied().reduce(Rect::union).unwrap_or(area.frame);
    let needs = area.needs(&at);
    let drawn_fits = at.iter().all(|r| area.frame.encloses(*r));
    let as_drawn = Proposal {
        columns: Vec::new(),
        apart: Vec::new(),
        fits: at.iter().all(|r| area.holds(*r)),
        at,
        pins: Vec::new(),
        tags: Vec::new(),
        nets: nets
            .iter()
            .enumerate()
            .map(|(i, n)| Drawn {
                net: i,
                runs: Vec::new(),
                joins: n.joins,
            })
            .collect(),
        buses: Vec::new(),
        labels: Vec::new(),
        frame: area.frame,
        title_block: area.title,
        extent,
        needs,
        joins: before,
        cost: before as f64,
        start: "as drawn".to_owned(),
    };
    if blocks.len() < 2 || before == 0 {
        return as_drawn;
    }
    let buses = Buses::new(blocks, nets, bundles, s.bus_members);
    let g = Graph::new(blocks, nets, &buses, area);
    let mut tried: Vec<(f64, Layout, String)> = Vec::new();
    for start in columns::starts(&g, s) {
        let (l, cost) = columns::improve(&start.col, &g, s);
        if !tried.iter().any(|t| t.1 == l) {
            tried.push((cost, l, start.name));
        }
    }
    // Routing is the slow part: only the starts with the best estimates are routed
    tried.sort_by(|a, b| a.0.total_cmp(&b.0));
    tried
        .into_iter()
        .take(s.routed)
        .map(|(_, l, name)| routed(&l, &g, nets, &buses, &s.weights, name))
        .reduce(|a, b| if b.cost < a.cost - 1e-9 { b } else { a })
        // A placement that spills off the page does not beat a drawing that stays on it
        .filter(|p| p.joins < before && (p.fits || !drawn_fits))
        .unwrap_or(as_drawn)
}

/// Where a wire of one terminal starts: the pin, the way it leaves, and where its stub meets the block's zone
#[derive(Clone, Copy)]
struct Stub {
    pin: Pt,
    side: Dir,
    end: Pt,
}

/// What a route must keep clear of, and what is laid so far
struct Scene {
    zones: Vec<Rect>,
    title: Rect,
    window: Rect,
    /// Wires laid so far, by owner: a net's index, or the nets' count plus a bus's index
    wires: Vec<(usize, Segment)>,
    /// Stub ends, by owner: never touched by another
    points: Vec<(usize, Pt)>,
}

impl Scene {
    /// The grid for one owner's route between `ends`: zones and the title block closed, others' stub ends
    /// untouchable, others' wires crossed at a cost
    fn map(&self, owner: usize, ends: &[Pt]) -> Option<Map> {
        let near = Rect::around(ends.iter().copied())?
            .grown(ROOM)
            .intersection(self.window)?;
        let mut m = Map::new(GRID, Pt::new(0, 0), near).ok()?;
        for z in &self.zones {
            if z.overlaps(near) {
                m.block(*z);
            }
        }
        m.block(self.title);
        for (o, p) in &self.points {
            if *o == owner {
                m.mark(*p, GRID);
            } else {
                m.point(*p);
            }
        }
        for (o, s) in &self.wires {
            if *o != owner && s.bbox().overlaps(near) {
                m.wire(*s);
            }
        }
        Some(m)
    }
}

/// What a proposal's routes add up to
#[derive(Default)]
struct Tally {
    bends: usize,
    steps: i64,
    crossings: usize,
}

impl Tally {
    fn add(&mut self, r: &draw_check::Route) {
        self.bends += r.score.bends;
        self.steps += r.score.length / GRID;
        self.crossings += r.score.crossings;
    }
}

/// A layout placed and routed, with its cost
fn routed(
    l: &Layout,
    g: &Graph,
    nets: &[SheetNet],
    buses: &Buses,
    w: &Weights,
    start: String,
) -> Proposal {
    let placed = ports::place(l, g.blocks, nets, buses, &g.area);
    let zones: Vec<Rect> = placed.at.iter().map(|r| ports::zone(*r)).collect();
    let (stubs, bus_stubs) = all_stubs(&placed, &zones, nets, buses);
    let mut scene = Scene {
        title: g.area.title,
        window: g.area.frame.union(placed.extent.grown(ROOM)),
        zones,
        wires: Vec::new(),
        points: Vec::new(),
    };
    for (i, s) in stubs.iter().enumerate() {
        for (t, st) in s.iter().enumerate() {
            if !buses.covered.contains(&(i, t)) {
                scene.points.push((i, st.end));
            }
        }
    }
    let mut spines: Vec<Vec<Vec<Pt>>> = vec![Vec::new(); buses.attach.len()];
    for (k, at) in bus_stubs.iter().enumerate() {
        let owner = nets.len() + k;
        for s in at {
            for x in s {
                scene.points.push((owner, x.end));
            }
            if s.len() > 1
                && let Some(r) = Rect::around(s.iter().map(|x| x.end))
            {
                scene.wires.push((owner, Segment::new(r.min, r.max)));
                spines[k].push(vec![r.min, r.max]);
            }
        }
    }
    let row = l.rows();
    let mut tally = Tally::default();
    // Per net: the group of each of its blocks, joined by buses first
    let mut comps: Vec<Vec<usize>> = nets.iter().map(|n| (0..n.blocks.len()).collect()).collect();
    let mut bus_drawn = Vec::new();
    for (k, attach) in buses.attach.iter().enumerate() {
        if attach.is_empty() {
            continue;
        }
        let ctx = Route {
            l,
            row: &row,
            w,
            owner: nets.len() + k,
        };
        let (runs, groups) = route_bus(&ctx, attach, &bus_stubs[k], &mut scene, &mut tally);
        for group in groups {
            join_members(attach, &group, nets, &mut comps);
        }
        bus_drawn.push(BusDrawn {
            bundle: k,
            runs,
            spines: std::mem::take(&mut spines[k]),
            entries: entries(&bus_stubs[k]),
        });
    }
    let mut drawn: Vec<Drawn> = Vec::new();
    let mut labels: Vec<LabelStub> = Vec::new();
    // Nets with the fewest blocks first: they have the least choice
    let mut order: Vec<usize> = (0..nets.len()).collect();
    order.sort_by_key(|i| (nets[*i].blocks.len(), *i));
    for i in order {
        let n = &nets[i];
        let ctx = Route {
            l,
            row: &row,
            w,
            owner: i,
        };
        let own: Vec<usize> = (0..stubs[i].len())
            .filter(|t| !buses.covered.contains(&(i, *t)))
            .collect();
        let net = NetRoute {
            n,
            ends: &g.ends[i],
            stubs: &stubs[i],
            own: &own,
        };
        let runs = route_net(&ctx, &net, &mut comps[i], &mut scene, &mut tally);
        // A pair a drawn wire joins counts as joined, routed or not
        for (a, b) in &n.wired {
            let (x, y) = (pos(&n.blocks, *a), pos(&n.blocks, *b));
            columns::merge(&mut comps[i], x, y);
        }
        let groups = columns::count(&comps[i]);
        labels.extend(label_stubs(i, &net, &comps[i], groups));
        drawn.push(Drawn {
            net: i,
            runs,
            joins: n.inside + groups - 1,
        });
    }
    drawn.sort_by_key(|d| d.net);
    labels.sort_by_key(|x| (x.net, x.pin));
    let joins: usize = drawn.iter().map(|d| d.joins).sum();
    let cost = joins as f64
        + PER_BEND * tally.bends as f64
        + PER_STEP * tally.steps as f64
        + PER_CROSSING * tally.crossings as f64
        + columns::rest(l, g)
        + if placed.fits { 0.0 } else { columns::UNFIT };
    let frame = g.area.frame;
    let e = placed.extent;
    let needs = g.area.needs(&scene.zones);
    Proposal {
        columns: l.columns.clone(),
        apart: placed.apart,
        at: placed.at,
        pins: placed.pins,
        tags: tags(&stubs, &bus_stubs, buses),
        nets: drawn,
        buses: bus_drawn,
        labels,
        frame,
        title_block: g.area.title,
        extent: e,
        fits: placed.fits,
        needs,
        joins,
        cost,
        start,
    }
}

/// Each placed pin and what it carries: a net's own pins, a sheet's bus pin, and the members' pins of a bus on a part
fn tags(stubs: &[Vec<Stub>], bus_stubs: &[Vec<Vec<Stub>>], buses: &Buses) -> Vec<PinTag> {
    let mut out: Vec<PinTag> = Vec::new();
    for (i, s) in stubs.iter().enumerate() {
        for (t, st) in s.iter().enumerate() {
            if !buses.covered.contains(&(i, t)) {
                out.push(PinTag {
                    at: st.pin,
                    side: st.side,
                    port: Port::Net(i),
                });
            }
        }
    }
    for (k, at) in bus_stubs.iter().enumerate() {
        for (j, s) in at.iter().enumerate() {
            if let [one] = s.as_slice() {
                out.push(PinTag {
                    at: one.pin,
                    side: one.side,
                    port: Port::Bus(k),
                });
                continue;
            }
            for (st, (i, _)) in s.iter().zip(&buses.attach[k][j].members) {
                out.push(PinTag {
                    at: st.pin,
                    side: st.side,
                    port: Port::Net(*i),
                });
            }
        }
    }
    out.sort_by_key(|t| (t.at, t.port));
    out.dedup_by_key(|t| (t.at, t.port));
    out
}

type Stubs = (Vec<Vec<Stub>>, Vec<Vec<Vec<Stub>>>);

/// The stub of each terminal of each net, and of each bus at each block it meets
fn all_stubs(placed: &Placed, zones: &[Rect], nets: &[SheetNet], buses: &Buses) -> Stubs {
    let stub = |b: usize, (pin, side): (Pt, Dir)| Stub {
        pin,
        side,
        end: ports::stub_end(zones[b], pin, side),
    };
    let stubs = nets
        .iter()
        .enumerate()
        .map(|(i, n)| {
            n.terminals
                .iter()
                .enumerate()
                .map(|(t, term)| stub(term.block, placed.ends[i][t]))
                .collect()
        })
        .collect();
    let bus_stubs = buses
        .attach
        .iter()
        .enumerate()
        .map(|(k, at)| {
            at.iter()
                .enumerate()
                .map(|(j, a)| {
                    placed.bus_ends[k][j]
                        .iter()
                        .map(|e| stub(a.block, *e))
                        .collect()
                })
                .collect()
        })
        .collect();
    (stubs, bus_stubs)
}

/// What every route of one owner shares
struct Route<'a> {
    l: &'a Layout,
    row: &'a [usize],
    w: &'a Weights,
    owner: usize,
}

/// Whether two blocks may be joined directly: in columns side by side, or one above the other in a column
fn beside(l: &Layout, row: &[usize], a: usize, b: usize) -> bool {
    let (ca, cb) = (l.col[a], l.col[b]);
    ca.abs_diff(cb) == 1 || (ca == cb && row[a].abs_diff(row[b]) == 1)
}

/// One bus routed between the blocks it meets: its runs, and the groups of attaches the runs join
fn route_bus(
    ctx: &Route,
    attach: &[ports::Attach],
    stubs: &[Vec<Stub>],
    scene: &mut Scene,
    tally: &mut Tally,
) -> (Vec<Vec<Pt>>, Vec<Vec<usize>>) {
    let mut comp: Vec<usize> = (0..attach.len()).collect();
    let mut runs: Vec<Vec<Pt>> = Vec::new();
    // Each laid piece with an attach of the group it belongs to
    let mut laid: Vec<(usize, Segment)> = Vec::new();
    let mut pairs: Vec<(i64, usize, usize)> = Vec::new();
    for x in 0..attach.len() {
        for y in x + 1..attach.len() {
            if beside(ctx.l, ctx.row, attach[x].block, attach[y].block) {
                pairs.push((gap(&stubs[x], &stubs[y]), x, y));
            }
        }
    }
    pairs.sort_unstable();
    for (dist, x, y) in pairs {
        let (cx, cy) = (comp[x], comp[y]);
        if cx == cy {
            continue;
        }
        let side = |c: usize, goal: bool| -> Vec<End> {
            let points = (0..attach.len())
                .filter(|j| comp[*j] == c)
                .flat_map(|j| spine_points(&stubs[j]))
                .map(move |(p, d)| End::Point(p, Some(if goal { d.opposite() } else { d })));
            let on = laid
                .iter()
                .filter(|(j, _)| comp[*j] == c)
                .map(|(_, s)| End::On(*s));
            points.chain(on).collect()
        };
        let (from, to) = (side(cx, false), side(cy, true));
        let ends: Vec<Pt> = stubs[x].iter().chain(&stubs[y]).map(|s| s.end).collect();
        let Some(r) = route(scene, ctx, &ends, &from, &to, dist) else {
            continue;
        };
        tally.add(&r);
        for s in r.points.windows(2) {
            let seg = Segment::new(s[0], s[1]);
            laid.push((x, seg));
            scene.wires.push((ctx.owner, seg));
        }
        let mut run = r.points;
        // A sheet's bus pin: the run starts or ends at the pin, past its stub
        if let Some(pin) = [x, y].iter().find_map(|j| sheet_pin(&stubs[*j], run[0])) {
            run.insert(0, pin);
        }
        if let Some(pin) = run
            .last()
            .and_then(|p| [x, y].iter().find_map(|j| sheet_pin(&stubs[*j], *p)))
        {
            run.push(pin);
        }
        runs.push(run);
        for c in comp.iter_mut() {
            if *c == cy {
                *c = cx;
            }
        }
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (j, c) in comp.iter().enumerate() {
        groups.entry(*c).or_default().push(j);
    }
    (runs, groups.into_values().filter(|g| g.len() > 1).collect())
}

/// The pin of a sheet's bus pin whose stub ends at `p`
fn sheet_pin(stubs: &[Stub], p: Pt) -> Option<Pt> {
    match stubs {
        [one] if one.end == p => Some(one.pin),
        _ => None,
    }
}

/// The grid points along a bus's line at one block, each with the way the bus leaves it
fn spine_points(stubs: &[Stub]) -> Vec<(Pt, Dir)> {
    let (Some(first), Some(r)) = (stubs.first(), Rect::around(stubs.iter().map(|s| s.end))) else {
        return Vec::new();
    };
    let mut out = vec![(r.min, first.side)];
    let mut p = r.min;
    while p != r.max {
        p = if r.min.x == r.max.x {
            Pt::new(p.x, (p.y + GRID).min(r.max.y))
        } else {
            Pt::new((p.x + GRID).min(r.max.x), p.y)
        };
        out.push((p, first.side));
    }
    out
}

/// The entries of a bus on parts: from each member's pin to the bus's line
fn entries(stubs: &[Vec<Stub>]) -> Vec<Vec<Pt>> {
    stubs
        .iter()
        .filter(|s| s.len() > 1)
        .flatten()
        .map(|s| vec![s.pin, s.end])
        .collect()
}

/// The members a bus carries between the attaches of one group, joined in each member's groups
fn join_members(
    attach: &[ports::Attach],
    group: &[usize],
    nets: &[SheetNet],
    comps: &mut [Vec<usize>],
) {
    let mut by_net: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for j in group {
        for (i, _) in &attach[*j].members {
            by_net.entry(*i).or_default().push(attach[*j].block);
        }
    }
    for (i, blocks) in by_net {
        for pair in blocks.windows(2) {
            let (x, y) = (pos(&nets[i].blocks, pair[0]), pos(&nets[i].blocks, pair[1]));
            columns::merge(&mut comps[i], x, y);
        }
    }
}

/// One net as its route sees it: its terminals' stubs, and those no bus carries
struct NetRoute<'a> {
    n: &'a SheetNet,
    ends: &'a columns::Ends,
    stubs: &'a [Stub],
    own: &'a [usize],
}

impl NetRoute<'_> {
    /// The net's index of the block of terminal `t`
    fn at(&self, t: usize) -> usize {
        pos(&self.n.blocks, self.n.terminals[t].block)
    }
}

/// One net routed between its neighbour blocks that no bus joins yet: its runs, from a pin where one starts or ends
/// at a pin
fn route_net(
    ctx: &Route,
    net: &NetRoute,
    comp: &mut [usize],
    scene: &mut Scene,
    tally: &mut Tally,
) -> Vec<Vec<Pt>> {
    let n = net.n;
    let mut runs: Vec<Vec<Pt>> = Vec::new();
    // Each laid piece with a block of the group it belongs to
    let mut laid: Vec<(usize, Segment)> = Vec::new();
    let mut pairs: Vec<(i64, usize, usize)> = Vec::new();
    let of = |b: usize| -> Vec<Stub> {
        net.own
            .iter()
            .filter(|t| net.at(**t) == b)
            .map(|t| net.stubs[*t])
            .collect()
    };
    for x in 0..n.blocks.len() {
        for y in x + 1..n.blocks.len() {
            if columns::neighbours(ctx.l, ctx.row, net.ends, x, y).is_some() {
                pairs.push((gap(&of(x), &of(y)), x, y));
            }
        }
    }
    pairs.sort_unstable();
    let by_end: BTreeMap<Pt, Pt> = net
        .own
        .iter()
        .map(|t| (net.stubs[*t].end, net.stubs[*t].pin))
        .collect();
    for (dist, x, y) in pairs {
        let (cx, cy) = (comp[x], comp[y]);
        if cx == cy || dist == i64::MAX {
            continue;
        }
        let side = |c: usize, goal: bool| -> Vec<End> {
            let pins = net.own.iter().filter(|t| comp[net.at(**t)] == c).map(|t| {
                let s = net.stubs[*t];
                End::Point(s.end, Some(if goal { s.side.opposite() } else { s.side }))
            });
            let on = laid
                .iter()
                .filter(|(b, _)| comp[*b] == c)
                .map(|(_, s)| End::On(*s));
            pins.chain(on).collect()
        };
        let (from, to) = (side(cx, false), side(cy, true));
        let ends: Vec<Pt> = net
            .own
            .iter()
            .filter(|t| {
                let c = comp[net.at(**t)];
                c == cx || c == cy
            })
            .map(|t| net.stubs[*t].end)
            .collect();
        let Some(r) = route(scene, ctx, &ends, &from, &to, dist) else {
            continue;
        };
        tally.add(&r);
        for s in r.points.windows(2) {
            let seg = Segment::new(s[0], s[1]);
            laid.push((x, seg));
            scene.wires.push((ctx.owner, seg));
        }
        let mut run = r.points;
        if let Some(pin) = by_end.get(&run[0]) {
            run.insert(0, *pin);
        }
        if let Some(pin) = run.last().and_then(|p| by_end.get(p)) {
            run.push(*pin);
        }
        runs.push(run);
        columns::merge(comp, x, y);
    }
    runs
}

/// A route between two sides within the detour limit for ends `dist` apart
fn route(
    scene: &Scene,
    ctx: &Route,
    ends: &[Pt],
    from: &[End],
    to: &[End],
    dist: i64,
) -> Option<draw_check::Route> {
    let map = scene.map(ctx.owner, ends)?;
    let w = ctx.w;
    let reach = dist as f64 / w.step.max(1) as f64;
    let limit = w.len * (DETOUR * reach + SLACK) + 2.0 * w.bend;
    map.route(w, from, to, limit)
}

/// The labels a net keeps: one at a pin of each group of blocks when the groups are more than one, and at each pin
/// of a block whose pins are joined by a label
fn label_stubs(i: usize, net: &NetRoute, comp: &[usize], groups: usize) -> Vec<LabelStub> {
    let n = net.n;
    let mut at: BTreeSet<usize> = BTreeSet::new();
    if groups > 1 {
        let mut seen = BTreeSet::new();
        for t in net.own {
            if seen.insert(comp[net.at(*t)]) {
                at.insert(*t);
            }
        }
    }
    if n.inside > 0 {
        for t in net.own {
            let block = n.terminals[*t].block;
            if n.terminals.iter().filter(|u| u.block == block).count() > 1 {
                at.insert(*t);
            }
        }
    }
    at.into_iter()
        .map(|t| {
            let s = net.stubs[t];
            let (dx, dy) = s.side.step();
            LabelStub {
                net: i,
                pin: s.pin,
                at: Pt::new(s.pin.x + dx * CLEAR, s.pin.y + dy * CLEAR),
                side: s.side,
            }
        })
        .collect()
}

fn pos(v: &[usize], x: usize) -> usize {
    v.iter().position(|y| *y == x).expect("a block of the net")
}

/// The shortest distance between a stub end of one side and one of the other; `i64::MAX` when either has none
fn gap(a: &[Stub], b: &[Stub]) -> i64 {
    a.iter()
        .flat_map(|p| {
            b.iter()
                .map(move |q| (p.end.x - q.end.x).abs() + (p.end.y - q.end.y).abs())
        })
        .min()
        .unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(k: i64) -> i64 {
        k * GRID
    }

    /// Whether the segment `a`-`b` runs inside `z`, past its outline
    fn enters(a: Pt, b: Pt, z: Rect) -> bool {
        let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
        let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
        x0 < z.max.x && x1 > z.min.x && y0 < z.max.y && y1 > z.min.y
    }

    /// A block between two stub ends: the route goes round its zone, so not along its outline, within its
    /// clearance or through its name
    #[test]
    fn routes_round_a_block_and_its_name() {
        let block = Rect::of(Pt::new(g(20), g(10)), Pt::new(g(30), g(20)));
        let z = ports::zone(block);
        let (a, b) = (Pt::new(g(10), g(9)), Pt::new(g(40), g(9)));
        let far = Pt::new(g(1000), g(1000));
        let scene = Scene {
            zones: vec![z],
            title: Rect::of(far, Pt::new(far.x + GRID, far.y + GRID)),
            window: Rect::of(Pt::new(0, 0), Pt::new(g(60), g(40))),
            wires: Vec::new(),
            points: vec![(0, a), (0, b)],
        };
        let w = Weights {
            len: 1.0,
            bend: 2.0,
            cross: 4.0,
            cross_near: 8.0,
            step: GRID,
        };
        let map = scene.map(0, &[a, b]).expect("a map");
        let from = [End::Point(a, Some(Dir::Right))];
        let to = [End::Point(b, Some(Dir::Right))];
        let r = map.route(&w, &from, &to, 1e9).expect("a route");
        // The straight line runs through the block's name, above its outline
        assert!(enters(a, b, z));
        for s in r.points.windows(2) {
            assert!(!enters(s[0], s[1], z), "{s:?} enters {z:?}");
        }
    }
}
