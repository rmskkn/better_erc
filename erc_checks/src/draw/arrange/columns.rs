//! Pass 3: the blocks in columns. A placement's estimate counts the joins left to labels when only neighbours are
//! wired: blocks in columns side by side whose pins face each other, or one above the other in a column. Flow
//! against the columns and a page overflow cost a little. Each start is improved by moving one block at a time
//! to the column (or a new column) that lowers the estimate most.

use super::ports::{self, Area, Buses};
use super::{Block, Flow, Settings, SheetNet};
use erc_model::geometry::Dir;
use erc_model::geometry::Rect;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Cost of a net whose driver sits right of a reader
const BACKWARD: f64 = 0.1;
/// Cost of a wire that leaves a fixed pin up or down to reach a neighbour column
const TURNED: f64 = 0.3;
/// Cost per share of the page a placement runs over, past `UNFIT`
const OVERFLOW: f64 = 20.0;
/// Cost of a placement that runs over the usable area at all: more than any sheet's joins, so a placement that fits
/// comes first whatever it wires
pub(super) const UNFIT: f64 = 10_000.0;
/// The column of a block with no net to another block: it takes no column
pub(super) const APART: usize = usize::MAX;

/// What the estimate needs of a net: its blocks, the sides each block's pins on it face, and its drivers and readers
pub(super) struct Ends {
    pub blocks: Vec<usize>,
    /// Per block of `blocks`: a bit per side (left, right, up, down); all four for a sheet symbol, whose pins move
    pub sides: Vec<u8>,
    pub outs: BTreeSet<usize>,
    pub ins: BTreeSet<usize>,
    /// Pairs of `blocks` indices a drawn wire joins already
    pub wired: Vec<(usize, usize)>,
    /// Joins inside one block, which no placement wires
    pub inside: usize,
}

pub(super) fn side_bit(d: Dir) -> u8 {
    match d {
        Dir::Left => 1,
        Dir::Right => 2,
        Dir::Up => 4,
        Dir::Down => 8,
    }
}

const ANY: u8 = 15;

fn pos(v: &[usize], x: usize) -> usize {
    v.iter().position(|y| *y == x).expect("a block of the net")
}

fn ends(blocks: &[Block], nets: &[SheetNet]) -> Vec<Ends> {
    nets.iter()
        .map(|n| {
            let mut sides: BTreeMap<usize, u8> = BTreeMap::new();
            let (mut outs, mut ins) = (BTreeSet::new(), BTreeSet::new());
            for t in &n.terminals {
                let bit = if blocks[t.block].fixed() {
                    side_bit(t.side)
                } else {
                    ANY
                };
                *sides.entry(t.block).or_default() |= bit;
                match t.flow {
                    Flow::Out => outs.insert(t.block),
                    Flow::In => ins.insert(t.block),
                    Flow::Both => false,
                };
            }
            Ends {
                blocks: n.blocks.clone(),
                sides: n
                    .blocks
                    .iter()
                    .map(|b| sides.get(b).copied().unwrap_or(ANY))
                    .collect(),
                outs,
                ins,
                wired: n
                    .wired
                    .iter()
                    .map(|(a, b)| (pos(&n.blocks, *a), pos(&n.blocks, *b)))
                    .collect(),
                inside: n.inside,
            }
        })
        .collect()
}

/// What a placement is judged on, worked out once per sheet
pub(super) struct Graph<'b> {
    pub blocks: &'b [Block],
    pub ends: Vec<Ends>,
    /// Per block: the blocks it shares a net with
    pub partners: Vec<Vec<usize>>,
    /// Each block's box as placed ([`super::ports::sized`])
    pub sizes: Vec<Rect>,
    pub area: Area,
}

impl<'b> Graph<'b> {
    pub fn new(blocks: &'b [Block], nets: &[SheetNet], buses: &Buses, area: Area) -> Graph<'b> {
        let ends = ends(blocks, nets);
        let mut partners: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); blocks.len()];
        for e in &ends {
            for a in &e.blocks {
                partners[*a].extend(e.blocks.iter().filter(|b| *b != a));
            }
        }
        Graph {
            blocks,
            ends,
            partners: partners
                .into_iter()
                .map(|p| p.into_iter().collect())
                .collect(),
            sizes: super::ports::sized(blocks, nets, buses),
            area,
        }
    }
}

/// A placement: each block's column, and the blocks of each column from top to bottom
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Layout {
    pub col: Vec<usize>,
    pub columns: Vec<Vec<usize>>,
}

impl Layout {
    /// The layout of these columns per block, with empty columns dropped and each column ordered; a block with no
    /// net to another block takes no column
    pub fn of(col: &[usize], g: &Graph) -> Layout {
        let linked = |b: usize| !g.partners[b].is_empty();
        let used: BTreeSet<usize> = (0..col.len())
            .filter(|b| linked(*b))
            .map(|b| col[b])
            .collect();
        let renumber: BTreeMap<usize, usize> =
            used.iter().enumerate().map(|(i, c)| (*c, i)).collect();
        let col: Vec<usize> = (0..col.len())
            .map(|b| if linked(b) { renumber[&col[b]] } else { APART })
            .collect();
        let mut columns = vec![Vec::new(); used.len()];
        for (b, c) in col.iter().enumerate() {
            if *c != APART {
                columns[*c].push(b);
            }
        }
        for c in &mut columns {
            c.sort_by_key(|b| (g.blocks[*b].rect.center().y, *b));
        }
        let mut l = Layout { col, columns };
        l.order(g);
        l
    }

    /// Orders each column by the mean row of the partners in the columns beside it, twice over
    fn order(&mut self, g: &Graph) {
        for _ in 0..2 {
            let row = self.rows();
            let col = &self.col;
            for c in &mut self.columns {
                let key = |b: usize| {
                    let beside = g.partners[b]
                        .iter()
                        .filter(|p| col[**p].abs_diff(col[b]) == 1);
                    let (sum, n) =
                        beside.fold((0.0, 0usize), |(s, n), p| (s + row[*p] as f64, n + 1));
                    if n == 0 {
                        row[b] as f64
                    } else {
                        sum / n as f64
                    }
                };
                let mut keyed: Vec<(f64, usize, usize)> =
                    c.iter().map(|b| (key(*b), row[*b], *b)).collect();
                keyed.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
                *c = keyed.into_iter().map(|k| k.2).collect();
            }
        }
    }

    /// Each block's place in its column, by block index
    pub fn rows(&self) -> Vec<usize> {
        let mut row = vec![0; self.col.len()];
        for c in &self.columns {
            for (i, b) in c.iter().enumerate() {
                row[*b] = i;
            }
        }
        row
    }
}

/// Whether a wire may join the net's `x`th and `y`th blocks as neighbours, and what turning off a pin costs on the
/// way; `None` when they are not neighbours or their pins face away
pub(super) fn neighbours(l: &Layout, row: &[usize], e: &Ends, x: usize, y: usize) -> Option<f64> {
    let (a, b) = (e.blocks[x], e.blocks[y]);
    let (sa, sb) = (e.sides[x], e.sides[y]);
    let (ca, cb) = (l.col[a], l.col[b]);
    let vertical = side_bit(Dir::Up) | side_bit(Dir::Down);
    if ca.abs_diff(cb) == 1 {
        let (left, right) = if ca < cb { (sa, sb) } else { (sb, sa) };
        let l_ok = left & side_bit(Dir::Right) != 0;
        let r_ok = right & side_bit(Dir::Left) != 0;
        let l_turn = !l_ok && left & vertical != 0;
        let r_turn = !r_ok && right & vertical != 0;
        return ((l_ok || l_turn) && (r_ok || r_turn))
            .then(|| TURNED * f64::from(u8::from(l_turn) + u8::from(r_turn)));
    }
    if ca == cb && row[a].abs_diff(row[b]) == 1 {
        let (top, bottom) = if row[a] < row[b] { (sa, sb) } else { (sb, sa) };
        let facing = top & side_bit(Dir::Down) != 0 && bottom & side_bit(Dir::Up) != 0;
        let beside = top & bottom & (side_bit(Dir::Left) | side_bit(Dir::Right)) != 0;
        return (facing || beside).then_some(0.0);
    }
    None
}

/// Joins a net keeps on labels when only neighbours are wired, and what turning costs
pub(super) fn net_joins(l: &Layout, row: &[usize], e: &Ends) -> (usize, f64) {
    let mut comp = drawn_groups(e);
    let (mut joins, mut turned) = (count(&comp) - 1, 0.0);
    for x in 0..e.blocks.len() {
        for y in x + 1..e.blocks.len() {
            if comp[x] == comp[y] {
                continue;
            }
            if let Some(t) = neighbours(l, row, e, x, y) {
                merge(&mut comp, x, y);
                joins -= 1;
                turned += t;
            }
        }
    }
    (e.inside + joins, turned)
}

/// The group of each of a net's blocks, by index, with the drawn wires joined
pub(super) fn drawn_groups(e: &Ends) -> Vec<usize> {
    let mut comp: Vec<usize> = (0..e.blocks.len()).collect();
    for (x, y) in &e.wired {
        merge(&mut comp, *x, *y);
    }
    comp
}

/// Joins the groups of the `x`th and `y`th blocks
pub(super) fn merge(comp: &mut [usize], x: usize, y: usize) {
    let (from, to) = (comp[y], comp[x]);
    for c in comp.iter_mut() {
        if *c == from {
            *c = to;
        }
    }
}

/// How many groups there are
pub(super) fn count(comp: &[usize]) -> usize {
    let mut c = comp.to_vec();
    c.sort_unstable();
    c.dedup();
    c.len()
}

/// The estimate a placement is chosen by
pub(super) fn estimate(l: &Layout, g: &Graph) -> f64 {
    let row = l.rows();
    let mut cost = 0.0;
    for e in &g.ends {
        let (joins, turned) = net_joins(l, &row, e);
        cost += joins as f64 + turned;
    }
    cost + rest(l, g)
}

/// The estimate past joins and turns: flow against the columns and the page overflow
pub(super) fn rest(l: &Layout, g: &Graph) -> f64 {
    let backward = g
        .ends
        .iter()
        .filter(|e| {
            e.outs
                .iter()
                .any(|o| e.ins.iter().any(|i| l.col[*o] > l.col[*i]))
        })
        .count();
    let over = overflow(l, &g.sizes, &g.area);
    let unfit = if over > 0.0 {
        UNFIT + OVERFLOW * over
    } else {
        0.0
    };
    BACKWARD * backward as f64 + unfit
}

/// How far a placement runs over the usable area, as a share of it: across, plus the column that runs furthest
/// down, stacked as tight as the placement may stack it
fn overflow(l: &Layout, sizes: &[Rect], area: &Area) -> f64 {
    let room_x = area.frame.width().max(1) as f64;
    let room_y = area.frame.height().max(1) as f64;
    let mut x = area.frame.min.x + ports::EDGE + ports::CLEAR;
    let mut down: f64 = 0.0;
    for c in &l.columns {
        let width = c.iter().map(|b| sizes[*b].width()).max().unwrap_or(0);
        let h: i64 = c
            .iter()
            .map(|b| sizes[*b].height() + ports::GAP_TIGHT)
            .sum::<i64>()
            - ports::GAP_TIGHT;
        let top = area.frame.min.y + ports::EDGE + ports::CLEAR + ports::NAME_BAND;
        let floor = area.floor(x - ports::CLEAR, x + width + ports::CLEAR) - ports::CLEAR;
        down = down.max((top + h - floor) as f64 / room_y);
        x += width + ports::GAP_COLUMN;
    }
    let across =
        (x - ports::GAP_COLUMN + ports::CLEAR + ports::EDGE - area.frame.max.x) as f64 / room_x;
    across.max(0.0) + down.max(0.0)
}

/// A named start for the placement search
pub(super) struct Start {
    pub name: String,
    pub col: Vec<usize>,
}

/// The starts: the drawing's own columns, the signal flow, rings around the busiest block, then shuffles of the
/// drawing, `s.starts` in all
pub(super) fn starts(g: &Graph, s: &Settings) -> Vec<Start> {
    let drawn = drawn(g.blocks);
    let mut out = vec![
        Start {
            name: "drawing".to_owned(),
            col: drawn.clone(),
        },
        Start {
            name: "flow".to_owned(),
            col: flow(g.blocks.len(), &g.ends),
        },
        Start {
            name: "hub".to_owned(),
            col: hub(g.blocks.len(), &g.ends),
        },
    ];
    let columns = drawn.iter().max().map_or(1, |m| m + 1);
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    for k in 0..s.starts.saturating_sub(out.len()) {
        let mut col = drawn.clone();
        for c in &mut col {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            if (seed >> 33).is_multiple_of(3) {
                *c = ((seed >> 40) as usize) % (columns + 1);
            }
        }
        out.push(Start {
            name: format!("shuffle {}", k + 1),
            col,
        });
    }
    out.truncate(s.starts.max(1));
    out
}

/// The drawing's columns: blocks whose spans across the page overlap share one
fn drawn(blocks: &[Block]) -> Vec<usize> {
    let mut by_x: Vec<usize> = (0..blocks.len()).collect();
    by_x.sort_by_key(|b| (blocks[*b].rect.min.x, *b));
    let mut col = vec![0; blocks.len()];
    let (mut c, mut reach) = (0, i64::MIN);
    for (i, b) in by_x.iter().enumerate() {
        let r = blocks[*b].rect;
        if i > 0 && r.min.x >= reach {
            c += 1;
        }
        reach = if i == 0 || r.min.x >= reach {
            r.max.x
        } else {
            reach.max(r.max.x)
        };
        col[*b] = c;
    }
    col
}

/// Columns by signal flow: each block one right of the farthest block that drives it; back edges are dropped
fn flow(n: usize, ends: &[Ends]) -> Vec<usize> {
    let mut drives: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for e in ends {
        for o in &e.outs {
            for i in &e.ins {
                if o != i {
                    drives.entry(*o).or_default().insert(*i);
                }
            }
        }
    }
    // Depth-first from each block in index order; an edge back into the current path is a cycle and is dropped
    let mut order = Vec::new();
    let mut state = vec![0u8; n];
    for b in 0..n {
        visit(b, &drives, &mut state, &mut order);
    }
    let mut col = vec![0; n];
    for b in order.iter().rev() {
        for d in drives.get(b).into_iter().flatten() {
            if order.iter().position(|x| x == d) < order.iter().position(|x| x == b) {
                col[*d] = col[*d].max(col[*b] + 1);
            }
        }
    }
    col
}

fn visit(
    b: usize,
    drives: &BTreeMap<usize, BTreeSet<usize>>,
    state: &mut [u8],
    order: &mut Vec<usize>,
) {
    if state[b] != 0 {
        return;
    }
    state[b] = 1;
    for d in drives.get(&b).into_iter().flatten() {
        if state[*d] == 0 {
            visit(*d, drives, state, order);
        }
    }
    state[b] = 2;
    order.push(b);
}

/// Columns by rings: the block on most nets in the first, its partners in the next, and so on
fn hub(n: usize, ends: &[Ends]) -> Vec<usize> {
    let mut adj: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    let mut count = vec![0usize; n];
    for e in ends {
        for a in &e.blocks {
            count[*a] += 1;
            for b in &e.blocks {
                if a != b {
                    adj.entry(*a).or_default().insert(*b);
                }
            }
        }
    }
    let mut col = vec![usize::MAX; n];
    let mut by_count: Vec<usize> = (0..n).collect();
    by_count.sort_by_key(|b| (std::cmp::Reverse(count[*b]), *b));
    let mut base = 0;
    for start in by_count {
        if col[start] != usize::MAX {
            continue;
        }
        col[start] = base;
        let mut queue = VecDeque::from([start]);
        let mut far = base;
        while let Some(a) = queue.pop_front() {
            for b in adj.get(&a).into_iter().flatten() {
                if col[*b] == usize::MAX {
                    col[*b] = col[a] + 1;
                    far = far.max(col[*b]);
                    queue.push_back(*b);
                }
            }
        }
        base = far + 1;
    }
    col
}

/// A start improved by moving one block at a time, `s.passes` rounds at most
pub(super) fn improve(start: &[usize], g: &Graph, s: &Settings) -> (Layout, f64) {
    let mut best = Layout::of(start, g);
    let mut cost = estimate(&best, g);
    if g.blocks.len() > super::BLOCKS_MAX {
        return (best, cost);
    }
    for _ in 0..s.passes {
        let mut moved = false;
        for b in 0..g.blocks.len() {
            if best.col[b] == APART {
                continue;
            }
            // Slot 2k + 1 is column k; slot 2k a new column left of it
            let slots = 2 * best.columns.len() + 1;
            let mut pick: Option<(f64, Layout)> = None;
            for slot in 0..slots {
                if slot == 2 * best.col[b] + 1 {
                    continue;
                }
                let col: Vec<usize> = best
                    .col
                    .iter()
                    .enumerate()
                    // A block apart keeps no column: `Layout::of` sets it apart again
                    .map(|(i, c)| match *c {
                        _ if i == b => slot,
                        APART => 0,
                        c => 2 * c + 1,
                    })
                    .collect();
                let l = Layout::of(&col, g);
                let c = estimate(&l, g);
                if c < cost - 1e-9 && pick.as_ref().is_none_or(|p| c < p.0 - 1e-9) {
                    pick = Some((c, l));
                }
            }
            if let Some((c, l)) = pick {
                cost = c;
                best = l;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    (best, cost)
}
