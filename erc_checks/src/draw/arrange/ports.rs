//! Pass 4: the blocks of each column stacked on the page, each moved toward the height of its partners, and the
//! pins of each sheet symbol put on the side of their partner, in their partners' order from top to bottom. The
//! pins of an IC or a connector stay where its symbol has them.

use super::columns::{Layout, MARGIN};
use super::{Block, PinOrder, SheetNet};
use erc_model::Pt;
use erc_model::geometry::{Dir, Rect};
use std::collections::BTreeMap;

/// The grid blocks move on: 1.27 mm, so pins on the grid stay on it
pub(super) const GRID: i64 = 1_270_000;
/// Pitch of the pins of a sheet symbol: 2.54 mm
const PIN_PITCH: i64 = 2_540_000;
/// Room between blocks in a column, and between columns before their wires are counted
const GAP_ROW: i64 = 10_160_000;
const GAP_COLUMN: i64 = 20_320_000;
/// Room per wire that runs between two columns
const PER_WIRE: i64 = 2_540_000;
/// Rounds of moving blocks toward their partners
const ROUNDS: usize = 4;

/// Blocks on the page, and where each pin of a block on a net is
pub(super) struct Placed {
    /// Each block's box, by block index
    pub at: Vec<Rect>,
    pub pins: Vec<PinOrder>,
    /// Per net, per terminal (in the net's order): where the pin is, and the way a wire leaves it
    pub ends: Vec<Vec<(Pt, Dir)>>,
}

/// Each block's box as it is placed: a sheet symbol grows to hold its pins on one side
pub(super) fn sized(blocks: &[Block], nets: &[SheetNet]) -> Vec<Rect> {
    let mut at: Vec<Rect> = blocks.iter().map(|b| b.rect).collect();
    for (b, block) in blocks.iter().enumerate() {
        if !block.fixed() {
            let n = nets.iter().filter(|n| n.blocks.contains(&b)).count() as i64;
            let need = PIN_PITCH * (n + 1);
            if at[b].height() < need {
                at[b].max.y = at[b].min.y + snap(need);
            }
        }
    }
    at
}

pub(super) fn place(l: &Layout, blocks: &[Block], nets: &[SheetNet]) -> Placed {
    let mut at = sized(blocks, nets);
    let mut x = MARGIN;
    for (c, column) in l.columns.iter().enumerate() {
        let width = column.iter().map(|b| at[*b].width()).max().unwrap_or(0);
        for b in column {
            let w = at[*b].width();
            at[*b] = moved(at[*b], Pt::new(x + (width - w) / 2, at[*b].min.y));
        }
        let crossing = nets
            .iter()
            .filter(|n| {
                n.blocks.iter().any(|b| l.col[*b] <= c) && n.blocks.iter().any(|b| l.col[*b] > c)
            })
            .count() as i64;
        x += width + GAP_COLUMN + PER_WIRE * crossing;
    }
    let mut y: Vec<i64> = vec![0; blocks.len()];
    for column in &l.columns {
        let mut top = MARGIN;
        for b in column {
            y[*b] = top;
            top += at[*b].height() + GAP_ROW;
        }
    }
    let mut pins = sheet_pins(l, blocks, nets, &at, &y);
    for _ in 0..ROUNDS {
        let ends = terminal_ends(blocks, nets, &at, &y, &pins);
        let want = wanted(l, blocks, nets, &y, &ends);
        for column in &l.columns {
            let mut floor = MARGIN;
            for b in column {
                y[*b] = snap(want[*b].max(floor));
                floor = y[*b] + at[*b].height() + GAP_ROW;
            }
        }
        pins = sheet_pins(l, blocks, nets, &at, &y);
    }
    // The rounds pull blocks toward each other, not to the top: the highest goes back to the margin
    let lift = y.iter().min().map_or(0, |top| snap(top - MARGIN));
    for (b, r) in at.iter_mut().enumerate() {
        *r = moved(*r, Pt::new(snap(r.min.x), y[b] - lift));
    }
    let ends = terminal_ends(blocks, nets, &at, &vec_min_y(&at), &pins);
    Placed { at, pins, ends }
}

fn vec_min_y(at: &[Rect]) -> Vec<i64> {
    at.iter().map(|r| r.min.y).collect()
}

/// `r` moved so its top left corner is at `to`
fn moved(r: Rect, to: Pt) -> Rect {
    let (dx, dy) = (to.x - r.min.x, to.y - r.min.y);
    Rect {
        min: Pt::new(r.min.x + dx, r.min.y + dy),
        max: Pt::new(r.max.x + dx, r.max.y + dy),
    }
}

fn snap(v: i64) -> i64 {
    (v as f64 / GRID as f64).round() as i64 * GRID
}

/// Each sheet symbol's pins: on the side of the columns their partners are in, in the order of their partners'
/// heights; a pin with partners in its own column keeps its side
fn sheet_pins(
    l: &Layout,
    blocks: &[Block],
    nets: &[SheetNet],
    at: &[Rect],
    y: &[i64],
) -> Vec<PinOrder> {
    let mut out = Vec::new();
    for (b, block) in blocks.iter().enumerate() {
        if block.fixed() {
            continue;
        }
        let mut left: Vec<(i64, usize)> = Vec::new();
        let mut right: Vec<(i64, usize)> = Vec::new();
        for (i, n) in nets.iter().enumerate() {
            if !n.blocks.contains(&b) {
                continue;
            }
            let partners: Vec<usize> = n.blocks.iter().copied().filter(|p| *p != b).collect();
            let height = |p: &usize| y[*p] + at[*p].height() / 2;
            let mean_y = if partners.is_empty() {
                y[b]
            } else {
                partners.iter().map(height).sum::<i64>() / partners.len() as i64
            };
            let leftward = partners.iter().filter(|p| l.col[**p] < l.col[b]).count();
            let rightward = partners.iter().filter(|p| l.col[**p] > l.col[b]).count();
            let drawn_left = n
                .terminals
                .iter()
                .any(|t| t.block == b && t.side == Dir::Left);
            let on_left = leftward > rightward || (leftward == rightward && drawn_left);
            if on_left {
                left.push((mean_y, i));
            } else {
                right.push((mean_y, i));
            }
        }
        left.sort_unstable();
        right.sort_unstable();
        out.push(PinOrder {
            block: b,
            left: left.into_iter().map(|p| p.1).collect(),
            right: right.into_iter().map(|p| p.1).collect(),
        });
    }
    out
}

/// Where each terminal of each net is with the blocks at their heights `y`
fn terminal_ends(
    blocks: &[Block],
    nets: &[SheetNet],
    at: &[Rect],
    y: &[i64],
    pins: &[PinOrder],
) -> Vec<Vec<(Pt, Dir)>> {
    let mut sheet_pin: BTreeMap<(usize, usize), (Pt, Dir)> = BTreeMap::new();
    for p in pins {
        let r = at[p.block];
        for (k, n) in p.left.iter().enumerate() {
            let at = Pt::new(r.min.x, y[p.block] + PIN_PITCH * (k as i64 + 1));
            sheet_pin.insert((p.block, *n), (at, Dir::Left));
        }
        for (k, n) in p.right.iter().enumerate() {
            let at = Pt::new(r.max.x, y[p.block] + PIN_PITCH * (k as i64 + 1));
            sheet_pin.insert((p.block, *n), (at, Dir::Right));
        }
    }
    nets.iter()
        .enumerate()
        .map(|(i, n)| {
            n.terminals
                .iter()
                .map(|t| {
                    if let Some(e) = sheet_pin.get(&(t.block, i)) {
                        return *e;
                    }
                    let from = blocks[t.block].rect.min;
                    let to = Pt::new(at[t.block].min.x, y[t.block]);
                    (
                        Pt::new(t.at.x - from.x + to.x, t.at.y - from.y + to.y),
                        t.side,
                    )
                })
                .collect()
        })
        .collect()
}

/// The top each block would take to line its pins up with its partners' in the columns beside it
fn wanted(
    l: &Layout,
    blocks: &[Block],
    nets: &[SheetNet],
    y: &[i64],
    ends: &[Vec<(Pt, Dir)>],
) -> Vec<i64> {
    let mut sum: Vec<(i64, i64)> = vec![(0, 0); blocks.len()];
    for (i, n) in nets.iter().enumerate() {
        for (k, t) in n.terminals.iter().enumerate() {
            let own = ends[i][k].0.y - y[t.block];
            for (j, u) in n.terminals.iter().enumerate() {
                if u.block != t.block && l.col[u.block].abs_diff(l.col[t.block]) == 1 {
                    sum[t.block].0 += ends[i][j].0.y - own;
                    sum[t.block].1 += 1;
                }
            }
        }
    }
    (0..blocks.len())
        .map(|b| {
            if sum[b].1 == 0 {
                y[b]
            } else {
                sum[b].0 / sum[b].1
            }
        })
        .collect()
}
