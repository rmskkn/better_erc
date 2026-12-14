//! Passes 5 and 6: each net routed between neighbour blocks on the grid, with the `DRAW-56` router; a join with no
//! route under the cost limit keeps its labels. The proposal of each start is scored, and the cheapest is kept
//! when it leaves fewer joins to labels than the drawing does.

use super::columns::{self, Graph, Layout};
use super::ports::{self, GRID};
use super::{Block, Drawn, Proposal, Settings, SheetNet};
use draw_check::{End, Map, Segment, Weights};
use erc_model::Pt;
use erc_model::geometry::{Dir, Rect};
use std::collections::BTreeSet;

/// A route may cost this many times the straight distance between its ends, plus `SLACK` steps
const DETOUR: f64 = 2.0;
const SLACK: f64 = 8.0;
/// Weights of the proposal's cost past its joins: per bend, per wire step, per crossing
const PER_BEND: f64 = 0.01;
const PER_STEP: f64 = 0.0005;
const PER_CROSSING: f64 = 0.05;
/// Starts routed, those with the best estimates
const ROUTED: usize = 3;
/// Room a route may take around the pins of its net: 25.4 mm
const ROOM: i64 = 25_400_000;

/// The best placement of a sheet's blocks, or the drawing as it is when none leaves fewer joins to labels
pub(super) fn propose(
    blocks: &[Block],
    nets: &[SheetNet],
    page: (i64, i64),
    s: &Settings,
) -> Proposal {
    let before: usize = nets.iter().map(|n| n.joins).sum();
    let as_drawn = Proposal {
        columns: Vec::new(),
        at: blocks.iter().map(|b| b.rect).collect(),
        pins: Vec::new(),
        nets: nets
            .iter()
            .enumerate()
            .map(|(i, n)| Drawn {
                net: i,
                runs: Vec::new(),
                joins: n.joins,
            })
            .collect(),
        joins: before,
        cost: before as f64,
        start: "as drawn".to_owned(),
    };
    if blocks.len() < 2 || before == 0 {
        return as_drawn;
    }
    let g = Graph::new(blocks, nets, page);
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
        .take(ROUTED)
        .map(|(_, l, name)| routed(&l, &g, nets, &s.weights, name))
        .reduce(|a, b| if b.cost < a.cost - 1e-9 { b } else { a })
        .filter(|p| p.joins < before)
        .unwrap_or(as_drawn)
}

/// A layout placed and routed, with its cost
fn routed(l: &Layout, g: &Graph, nets: &[SheetNet], w: &Weights, start: String) -> Proposal {
    let placed = ports::place(l, g.blocks, nets);
    let ends = &g.ends;
    let page_box = Rect::of(Pt::new(0, 0), Pt::new(g.page.0, g.page.1));
    let window = placed
        .at
        .iter()
        .fold(page_box, |a, r| a.union(r.grown(columns::MARGIN)));
    let row = l.rows();
    let mut wires: Vec<(usize, Segment)> = Vec::new();
    let mut drawn: Vec<Drawn> = Vec::new();
    let (mut bends, mut steps, mut crossings) = (0usize, 0i64, 0usize);
    // Nets with the fewest blocks first: they have the least choice
    let mut order: Vec<usize> = (0..nets.len()).collect();
    order.sort_by_key(|i| (nets[*i].blocks.len(), *i));
    for i in order {
        let n = &nets[i];
        let near = Rect::around(placed.ends[i].iter().map(|e| e.0))
            .and_then(|r| r.grown(ROOM).intersection(window))
            .expect("a net's pins lie in the window");
        let map = map(near, &placed, i, &wires);
        let mut runs: Vec<Vec<Pt>> = Vec::new();
        // Which blocks of the net are wired together so far: as drawn, then by the routes
        let mut comp: Vec<usize> = columns::drawn_groups(&ends[i])
            .into_iter()
            .map(|k| n.blocks[k])
            .collect();
        let mut pairs: Vec<(i64, usize, usize)> = Vec::new();
        for x in 0..n.blocks.len() {
            for y in x + 1..n.blocks.len() {
                if columns::neighbours(l, &row, &ends[i], x, y).is_some() {
                    let (a, b) = (n.blocks[x], n.blocks[y]);
                    pairs.push((distance(&placed.ends[i], n, a, b), a, b));
                }
            }
        }
        pairs.sort_unstable();
        for (_, a, b) in pairs {
            let (ca, cb) = (comp_of(&comp, n, a), comp_of(&comp, n, b));
            if ca == cb {
                continue;
            }
            let from = terminals(&placed.ends[i], n, &comp, ca, &runs, false);
            let to = terminals(&placed.ends[i], n, &comp, cb, &[], true);
            let reach = distance(&placed.ends[i], n, a, b) as f64 / w.step.max(1) as f64;
            let limit = w.len * (DETOUR * reach + SLACK) + 2.0 * w.bend;
            if let Some(r) = map.route(w, &from, &to, limit) {
                bends += r.score.bends;
                steps += r.score.length / w.step.max(1);
                crossings += r.score.crossings;
                for s in r.points.windows(2) {
                    wires.push((i, Segment::new(s[0], s[1])));
                }
                runs.push(r.points);
                for c in &mut comp {
                    if *c == cb {
                        *c = ca;
                    }
                }
            }
        }
        let groups: BTreeSet<usize> = comp.iter().copied().collect();
        drawn.push(Drawn {
            net: i,
            runs,
            joins: n.inside + groups.len() - 1,
        });
    }
    drawn.sort_by_key(|d| d.net);
    let joins: usize = drawn.iter().map(|d| d.joins).sum();
    let cost = joins as f64
        + PER_BEND * bends as f64
        + PER_STEP * steps as f64
        + PER_CROSSING * crossings as f64
        + columns::rest(l, g);
    Proposal {
        columns: l.columns.clone(),
        at: placed.at,
        pins: placed.pins,
        nets: drawn,
        joins,
        cost,
        start,
    }
}

fn pos(v: &[usize], x: usize) -> usize {
    v.iter().position(|y| *y == x).expect("a block of the net")
}

/// The component of block `b` of the net
fn comp_of(comp: &[usize], n: &SheetNet, b: usize) -> usize {
    comp[pos(&n.blocks, b)]
}

/// The ends a route may start or stop at for one component: its pins, the wire leaving the way they point (into
/// them, for a `goal`), and its wires
fn terminals(
    ends: &[(Pt, Dir)],
    n: &SheetNet,
    comp: &[usize],
    c: usize,
    runs: &[Vec<Pt>],
    goal: bool,
) -> Vec<End> {
    let pins = n
        .terminals
        .iter()
        .zip(ends)
        .filter(|(t, _)| comp_of(comp, n, t.block) == c)
        .map(|(_, (p, d))| End::Point(*p, Some(if goal { d.opposite() } else { *d })));
    let wires = runs
        .iter()
        .flat_map(|r| r.windows(2).map(|s| End::On(Segment::new(s[0], s[1]))));
    pins.chain(wires).collect()
}

/// The shortest distance between a pin of `a` and a pin of `b` on the net
fn distance(ends: &[(Pt, Dir)], n: &SheetNet, a: usize, b: usize) -> i64 {
    let of = |x: usize| {
        n.terminals
            .iter()
            .zip(ends)
            .filter(move |(t, _)| t.block == x)
            .map(|(_, e)| e.0)
    };
    of(a)
        .flat_map(|p| of(b).map(move |q| (p.x - q.x).abs() + (p.y - q.y).abs()))
        .min()
        .unwrap_or(i64::MAX / 4)
}

/// The grid for net `net`: blocks closed, other nets' pins untouchable, wires routed so far crossed at a cost
fn map(window: Rect, placed: &ports::Placed, net: usize, wires: &[(usize, Segment)]) -> Map {
    let mut m = match Map::new(GRID, Pt::new(0, 0), window) {
        Ok(m) => m,
        Err(_) => Map::new(GRID * 4, Pt::new(0, 0), window).expect("a page fits a coarse grid"),
    };
    for r in &placed.at {
        m.block(*r);
    }
    for (i, e) in placed.ends.iter().enumerate() {
        for (p, _) in e {
            if i == net {
                m.mark(*p, GRID);
            } else {
                m.point(*p);
            }
        }
    }
    for (i, s) in wires {
        if *i != net {
            m.wire(*s);
        }
    }
    m
}
