//! Pass 4: the blocks of each column stacked inside the page's usable area, each moved toward the height of its
//! partners, and the pins of each sheet symbol put on the side of their partners, in their partners' order from top
//! to bottom. A bus takes one pin of a sheet symbol, and one line along a part's pins with an entry for each member.
//! The pins of an IC or a connector stay where its symbol has them. Blocks with no net to another block take no
//! column: they stay where they are drawn, or go to a free place.

use super::columns::{APART, Layout};
use super::{Block, Bundle, PinOrder, Port, SheetNet};
use erc_model::Pt;
use erc_model::geometry::{Dir, Rect};
use std::collections::{BTreeMap, BTreeSet};

/// The grid blocks move on: 1.27 mm, so pins on the grid stay on it
pub(super) const GRID: i64 = 1_270_000;
/// Pitch of the pins of a sheet symbol: 2.54 mm
const PIN_PITCH: i64 = 2_540_000;
/// Room kept clear around a block's box: only wires to the block's own pins run in it
pub(super) const CLEAR: i64 = 2_540_000;
/// Room above a block for its name, past the clearance
pub(super) const NAME_BAND: i64 = 3_810_000;
/// The width of a character of a pin's name: KiCad's 1.27 mm text, with its spacing
const CHAR_WIDTH: i64 = 1_100_000;
/// Room between blocks in a column, and between columns before their wires are counted
const GAP_ROW: i64 = 12_700_000;
/// The least room between blocks in a column too tall for `GAP_ROW`: their zones apart by a grid step, room for one
/// wire between them
pub(super) const GAP_TIGHT: i64 = 2 * CLEAR + NAME_BAND + GRID;
pub(super) const GAP_COLUMN: i64 = 20_320_000;
/// Room per wire or bus that runs between two columns
const PER_WIRE: i64 = 2_540_000;
/// Rounds of moving blocks toward their partners
const ROUNDS: usize = 4;
/// KiCad's default page layout: the frame 10 mm inside the paper's edge, the title block 110 mm by 34 mm in the
/// frame's bottom right corner
const FRAME: i64 = 10_000_000;
const TITLE_BLOCK: (i64, i64) = (110_000_000, 34_000_000);
/// Room kept between the frame (or the title block) and a block's clearance
pub(super) const EDGE: i64 = 2_540_000;
/// The step free places for a block apart are looked for on
const APART_STEP: i64 = 5_080_000;

/// The page's usable area: the frame, less the title block in its bottom right corner
#[derive(Clone, Copy, Debug)]
pub(super) struct Area {
    pub frame: Rect,
    pub title: Rect,
}

impl Area {
    pub fn of(page: (i64, i64)) -> Area {
        let fits = page.0 > 2 * FRAME + TITLE_BLOCK.0 && page.1 > 2 * FRAME + TITLE_BLOCK.1;
        let frame = if fits {
            Rect::of(
                Pt::new(FRAME, FRAME),
                Pt::new(page.0 - FRAME, page.1 - FRAME),
            )
        } else {
            Rect::of(Pt::new(0, 0), Pt::new(page.0, page.1))
        };
        let title = Rect::of(
            Pt::new(frame.max.x - TITLE_BLOCK.0, frame.max.y - TITLE_BLOCK.1),
            frame.max,
        );
        Area { frame, title }
    }

    /// Whether a zone lies inside the frame, clear of the title block, with the edge's room
    pub fn holds(&self, zone: Rect) -> bool {
        let inner = self.frame.grown(-EDGE);
        inner.encloses(zone) && !self.title.grown(EDGE).overlaps(zone)
    }

    /// The page's frame a placement of `zones` needs to fit, as width and height: the frame grown to them, and taller
    /// by as much as they run into the title block
    pub fn needs(&self, zones: &[Rect]) -> (i64, i64) {
        let (f, t) = (self.frame, self.title.grown(EDGE));
        let over_title = zones
            .iter()
            .filter(|z| z.overlaps(t))
            .map(|z| z.max.y - t.min.y)
            .max()
            .unwrap_or(0);
        let all = zones.iter().fold(f, |a, z| a.union(z.grown(EDGE)));
        (all.width(), all.height().max(f.height() + over_title))
    }

    /// The lowest a zone in the columns `x0..x1` may reach
    pub fn floor(&self, x0: i64, x1: i64) -> i64 {
        let under_title = x1 > self.title.min.x - EDGE && x0 < self.title.max.x;
        if under_title {
            self.title.min.y - EDGE
        } else {
            self.frame.max.y - EDGE
        }
    }
}

/// The room a block keeps clear: its box grown by the clearance, the name's band above it, out to the grid
pub(super) fn zone(r: Rect) -> Rect {
    let down = |v: i64| v.div_euclid(GRID) * GRID;
    let up = |v: i64| -(-v).div_euclid(GRID) * GRID;
    Rect::of(
        Pt::new(down(r.min.x - CLEAR), down(r.min.y - CLEAR - NAME_BAND)),
        Pt::new(up(r.max.x + CLEAR), up(r.max.y + CLEAR)),
    )
}

/// Where a wire from a pin leaving `d` meets the edge of the block's zone
pub(super) fn stub_end(zone: Rect, p: Pt, d: Dir) -> Pt {
    match d {
        Dir::Left => Pt::new(zone.min.x, p.y),
        Dir::Right => Pt::new(zone.max.x, p.y),
        Dir::Up => Pt::new(p.x, zone.min.y),
        Dir::Down => Pt::new(p.x, zone.max.y),
    }
}

/// Where a bus meets one of its blocks: the members it carries there, each by net and terminal
#[derive(Clone, Debug)]
pub(super) struct Attach {
    pub block: usize,
    pub members: Vec<(usize, usize)>,
}

/// The bundles drawn as buses, and the terminals they carry
pub(super) struct Buses {
    /// Per bundle: where it meets its blocks; empty for a bundle drawn as single wires
    pub attach: Vec<Vec<Attach>>,
    /// Terminals (net, terminal) a bus carries
    pub covered: BTreeSet<(usize, usize)>,
    /// Per block: the ports a sheet symbol's pins carry, in net and bus order; empty for a part
    pub ports: Vec<Vec<Port>>,
    /// Per bundle: its name, which a sheet's bus pin carries
    names: Vec<String>,
}

impl Buses {
    /// Each bundle met at each block where `bus_members` of its members leave together: all of them at a sheet
    /// symbol, those on the side most of them are on at a part. A bundle met at fewer than two blocks is no bus.
    pub fn new(
        blocks: &[Block],
        nets: &[SheetNet],
        bundles: &[Bundle],
        bus_members: usize,
    ) -> Buses {
        let mut attach = Vec::new();
        let mut covered = BTreeSet::new();
        for bundle in bundles {
            let at: Vec<Attach> = if bundle.on_bus {
                Vec::new()
            } else {
                bundle
                    .blocks
                    .iter()
                    .filter_map(|b| meet(blocks, nets, &bundle.nets, *b))
                    .filter(|a| a.members.len() >= bus_members)
                    .collect()
            };
            if at.len() >= 2 {
                for a in &at {
                    covered.extend(a.members.iter().copied());
                }
                attach.push(at);
            } else {
                attach.push(Vec::new());
            }
        }
        let mut ports: Vec<Vec<Port>> = vec![Vec::new(); blocks.len()];
        for (b, block) in blocks.iter().enumerate() {
            if block.fixed() {
                continue;
            }
            for (k, at) in attach.iter().enumerate() {
                if at.iter().any(|a| a.block == b) {
                    ports[b].push(Port::Bus(k));
                }
            }
            for (i, n) in nets.iter().enumerate() {
                let own = n
                    .terminals
                    .iter()
                    .enumerate()
                    .any(|(t, term)| term.block == b && !covered.contains(&(i, t)));
                if own {
                    ports[b].push(Port::Net(i));
                }
            }
        }
        Buses {
            attach,
            covered,
            ports,
            names: bundles.iter().map(|b| b.name.clone()).collect(),
        }
    }

    /// The length of the name a port's pin carries, in characters
    fn name_len(&self, nets: &[SheetNet], p: Port) -> usize {
        match p {
            Port::Net(i) => nets[i].name.chars().count(),
            Port::Bus(k) => self.names[k].chars().count(),
        }
    }

    /// The blocks a port runs to past its own
    pub fn partners(&self, nets: &[SheetNet], b: usize, p: Port) -> Vec<usize> {
        let all: Vec<usize> = match p {
            Port::Net(i) => nets[i].blocks.clone(),
            Port::Bus(k) => self.attach[k].iter().map(|a| a.block).collect(),
        };
        all.into_iter().filter(|x| *x != b).collect()
    }

    /// Per block, the number of pins its sheet symbol needs when they are split between its sides
    pub fn pins_needed(&self, b: usize) -> usize {
        self.ports[b].len().div_ceil(2)
    }
}

/// The members of a bundle that leave block `b` together: all at a sheet symbol, those on the side most are on at a
/// part, each by its first terminal there
fn meet(blocks: &[Block], nets: &[SheetNet], members: &[usize], b: usize) -> Option<Attach> {
    let on_b = |i: usize| {
        nets[i]
            .terminals
            .iter()
            .enumerate()
            .filter(move |(_, t)| t.block == b)
    };
    let side = if blocks[b].fixed() {
        let mut count: BTreeMap<u8, usize> = BTreeMap::new();
        for i in members {
            let sides: BTreeSet<u8> = on_b(*i)
                .map(|(_, t)| super::columns::side_bit(t.side))
                .collect();
            for s in sides {
                *count.entry(s).or_default() += 1;
            }
        }
        let most = count.values().copied().max()?;
        count.into_iter().find(|c| c.1 == most).map(|c| c.0)
    } else {
        None
    };
    let members: Vec<(usize, usize)> = members
        .iter()
        .filter_map(|i| {
            on_b(*i)
                .find(|(_, t)| side.is_none_or(|s| super::columns::side_bit(t.side) == s))
                .map(|(t, _)| (*i, t))
        })
        .collect();
    Some(Attach { block: b, members })
}

/// Blocks on the page, and where each pin of a block on a net is
pub(super) struct Placed {
    /// Each block's box, by block index
    pub at: Vec<Rect>,
    pub pins: Vec<PinOrder>,
    /// Per net, per terminal (in the net's order): where the pin is, and the way a wire leaves it
    pub ends: Vec<Vec<(Pt, Dir)>>,
    /// Per bundle, per attach: where its bus pin is on a sheet symbol, or its members' pins on a part
    pub bus_ends: Vec<Vec<Vec<(Pt, Dir)>>>,
    pub apart: Vec<usize>,
    /// What the blocks' zones take
    pub extent: Rect,
    pub fits: bool,
}

/// Each block's box as an estimate sees it: a sheet symbol grows to hold its pins on two sides
pub(super) fn sized(blocks: &[Block], nets: &[SheetNet], buses: &Buses) -> Vec<Rect> {
    let mut at: Vec<Rect> = blocks.iter().map(|b| b.rect).collect();
    for (b, block) in blocks.iter().enumerate() {
        if !block.fixed() {
            at[b].max.y = at[b].min.y + snap(PIN_PITCH * (buses.pins_needed(b) as i64 + 1));
            // The two longest names, as if they faced each other
            let mut lens: Vec<usize> = buses.ports[b]
                .iter()
                .map(|p| buses.name_len(nets, *p))
                .collect();
            lens.sort_unstable_by(|x, y| y.cmp(x));
            let width = names_width(
                lens.first().copied().unwrap_or(0),
                lens.get(1).copied().unwrap_or(0),
            );
            at[b].max.x = at[b].min.x + at[b].width().max(width);
        }
    }
    at
}

/// The width a sheet symbol needs for its longest pin names on the left and the right not to meet
fn names_width(left: usize, right: usize) -> i64 {
    let w = CHAR_WIDTH * (left + right) as i64 + 2 * PIN_PITCH;
    -(-w).div_euclid(GRID) * GRID
}

pub(super) fn place(
    l: &Layout,
    blocks: &[Block],
    nets: &[SheetNet],
    buses: &Buses,
    area: &Area,
) -> Placed {
    let sides = sheet_sides(l, blocks, nets, buses);
    let mut at: Vec<Rect> = blocks.iter().map(|b| b.rect).collect();
    for (b, s) in &sides {
        let tallest = s
            .values()
            .filter(|left| **left)
            .count()
            .max(s.values().filter(|l| !**l).count());
        at[*b].max.y = at[*b].min.y + snap(PIN_PITCH * (tallest as i64 + 1));
        let longest = |left: bool| {
            s.iter()
                .filter(|(_, l)| **l == left)
                .map(|(p, _)| buses.name_len(nets, *p))
                .max()
                .unwrap_or(0)
        };
        let width = names_width(longest(true), longest(false));
        at[*b].max.x = at[*b].min.x + at[*b].width().max(width);
    }
    // Columns left to right from the frame's left edge, the room for their wires less when the page is too narrow
    let widths: Vec<i64> = l
        .columns
        .iter()
        .map(|c| c.iter().map(|b| at[*b].width()).max().unwrap_or(0))
        .collect();
    let wires: Vec<i64> = (0..l.columns.len())
        .map(|c| PER_WIRE * crossing(l, nets, buses, c) as i64)
        .collect();
    let gaps = l.columns.len().saturating_sub(1);
    let room = area.frame.width()
        - 2 * (EDGE + CLEAR)
        - widths.iter().sum::<i64>()
        - GAP_COLUMN * gaps as i64;
    let asked: i64 = wires.iter().take(gaps).sum();
    let share = if asked > room {
        room.max(0) as f64 / asked as f64
    } else {
        1.0
    };
    let mut x = area.frame.min.x + EDGE + CLEAR;
    for (c, column) in l.columns.iter().enumerate() {
        let width = widths[c];
        for b in column {
            let w = at[*b].width();
            at[*b] = moved(at[*b], Pt::new(x + (width - w) / 2, at[*b].min.y));
        }
        x += width + GAP_COLUMN + (wires[c] as f64 * share) as i64 / GRID * GRID;
    }
    let top = area.frame.min.y + EDGE + CLEAR + NAME_BAND;
    let mut y: Vec<i64> = vec![0; blocks.len()];
    for column in &l.columns {
        let mut t = top;
        for b in column {
            y[*b] = t;
            t += at[*b].height() + GAP_ROW;
        }
    }
    let mut pins = sheet_pins(nets, buses, &at, &y, &sides);
    for _ in 0..ROUNDS {
        let ends = terminal_ends(blocks, nets, buses, &at, &y, &pins);
        let want = wanted(l, blocks, nets, &y, &ends.0);
        for column in &l.columns {
            let mut floor = i64::MIN;
            for b in column {
                y[*b] = snap(want[*b].max(floor));
                floor = y[*b] + at[*b].height() + GAP_ROW;
            }
        }
        pins = sheet_pins(nets, buses, &at, &y, &sides);
    }
    // The rounds pull blocks toward each other, not to the top: the highest goes back to the top
    let lift = l
        .columns
        .iter()
        .flatten()
        .map(|b| y[*b])
        .min()
        .map_or(0, |m| snap(m - top));
    for b in l.columns.iter().flatten() {
        y[*b] -= lift;
    }
    for column in &l.columns {
        fit_column(column, &at, &mut y, area, top);
    }
    for b in l.columns.iter().flatten() {
        at[*b] = moved(at[*b], Pt::new(at[*b].min.x, y[*b]));
    }
    let apart: Vec<usize> = (0..blocks.len()).filter(|b| l.col[*b] == APART).collect();
    place_apart(&apart, blocks, &mut at, l, area);
    let pins = sheet_pins(nets, buses, &at, &vec_min_y(&at), &sides);
    let (ends, bus_ends) = terminal_ends(blocks, nets, buses, &at, &vec_min_y(&at), &pins);
    let extent = at
        .iter()
        .map(|r| zone(*r))
        .reduce(Rect::union)
        .unwrap_or(area.frame);
    let fits = at.iter().all(|r| area.holds(zone(*r)));
    Placed {
        at,
        pins,
        ends,
        bus_ends,
        apart,
        extent,
        fits,
    }
}

/// Wires and buses that run past column `c`: a bus counts once
fn crossing(l: &Layout, nets: &[SheetNet], buses: &Buses, c: usize) -> usize {
    let past = |blocks: &mut dyn Iterator<Item = usize>| {
        let cols: Vec<usize> = blocks.map(|b| l.col[b]).filter(|x| *x != APART).collect();
        cols.iter().any(|x| *x <= c) && cols.iter().any(|x| *x > c)
    };
    let in_bus: BTreeSet<usize> = buses.covered.iter().map(|(i, _)| *i).collect();
    let singles = nets
        .iter()
        .enumerate()
        .filter(|(i, n)| !in_bus.contains(i) && past(&mut n.blocks.iter().copied()))
        .count();
    let bused = buses
        .attach
        .iter()
        .filter(|a| !a.is_empty() && past(&mut a.iter().map(|x| x.block)))
        .count();
    singles + bused
}

/// A column moved up off the title block or the frame's bottom, and stacked tight from the top when it is still too
/// tall
fn fit_column(column: &[usize], at: &[Rect], y: &mut [i64], area: &Area, top: i64) {
    let Some(first) = column.first() else {
        return;
    };
    let x0 = at[*first].min.x - CLEAR;
    let x1 = column.iter().map(|b| at[*b].max.x).max().unwrap_or(x0) + CLEAR;
    let mut ceiling = area.floor(x0, x1) - CLEAR;
    for b in column.iter().rev() {
        if y[*b] + at[*b].height() > ceiling {
            y[*b] = (ceiling - at[*b].height()).div_euclid(GRID) * GRID;
        }
        ceiling = y[*b] - GAP_ROW;
    }
    if y[*first] < top {
        let room = area.floor(x0, x1) - CLEAR - top;
        let boxes: i64 = column.iter().map(|b| at[*b].height()).sum();
        let gaps = column.len().saturating_sub(1).max(1) as i64;
        let gap = ((room - boxes) / gaps).div_euclid(GRID) * GRID;
        let gap = gap.clamp(GAP_TIGHT, GAP_ROW);
        let mut t = top;
        for b in column {
            y[*b] = t;
            t += at[*b].height() + gap;
        }
    }
}

/// Blocks apart kept where they are drawn when that place is free and usable, else put in the first free place
/// from the usable area's corners inward, else right of everything
fn place_apart(apart: &[usize], blocks: &[Block], at: &mut [Rect], l: &Layout, area: &Area) {
    let mut taken: Vec<Rect> = l.columns.iter().flatten().map(|b| zone(at[*b])).collect();
    for b in apart {
        let r = blocks[*b].rect;
        let free = |z: Rect, taken: &[Rect]| area.holds(z) && !taken.iter().any(|t| t.overlaps(z));
        let spot = if free(zone(r), &taken) {
            Some(r)
        } else {
            candidates(r, area).find(|c| free(zone(*c), &taken))
        };
        let spot = spot.unwrap_or_else(|| {
            let right = taken
                .iter()
                .map(|t| t.max.x)
                .max()
                .unwrap_or(area.frame.max.x);
            moved(
                r,
                Pt::new(
                    right + CLEAR + EDGE,
                    area.frame.min.y + EDGE + CLEAR + NAME_BAND,
                ),
            )
        });
        at[*b] = spot;
        taken.push(zone(spot));
    }
}

/// Places for a block in the usable area: its four corners first, then rows from the top left
fn candidates(r: Rect, area: &Area) -> impl Iterator<Item = Rect> {
    let inner = area.frame.grown(-EDGE);
    let (w, h) = (r.width(), r.height());
    let (x0, y0) = (inner.min.x + CLEAR, inner.min.y + CLEAR + NAME_BAND);
    let x1 = inner.max.x - CLEAR - w;
    let y1 = inner.max.y - CLEAR - h;
    let title_top = area.title.min.y - EDGE - CLEAR - h;
    let corners = [(x1, y0), (x0, y0), (x0, y1), (x1, title_top)];
    let rows = (0..)
        .map(move |k| y0 + k * APART_STEP)
        .take_while(move |y| *y <= y1)
        .flat_map(move |y| {
            (0..)
                .map(move |k| x0 + k * APART_STEP)
                .take_while(move |x| *x <= x1)
                .map(move |x| (x, y))
        });
    corners
        .into_iter()
        .chain(rows)
        .map(move |(x, y)| moved(r, Pt::new(x, y)))
}

fn vec_min_y(at: &[Rect]) -> Vec<i64> {
    at.iter().map(|r| r.min.y).collect()
}

/// `r` moved so its top left corner is near `to`, by a whole number of grid steps, so pins on the grid stay on it
fn moved(r: Rect, to: Pt) -> Rect {
    let (dx, dy) = (snap(to.x - r.min.x), snap(to.y - r.min.y));
    Rect {
        min: Pt::new(r.min.x + dx, r.min.y + dy),
        max: Pt::new(r.max.x + dx, r.max.y + dy),
    }
}

fn snap(v: i64) -> i64 {
    (v as f64 / GRID as f64).round() as i64 * GRID
}

/// Per sheet symbol in a column, per port: whether its pin goes on the left side. A pin goes on the side of the
/// columns its partners are in; one with partners as many on both sides keeps the side it is drawn on, and one with
/// partners only in its own column goes on the column's outer side.
fn sheet_sides(
    l: &Layout,
    blocks: &[Block],
    nets: &[SheetNet],
    buses: &Buses,
) -> BTreeMap<usize, BTreeMap<Port, bool>> {
    let mut out = BTreeMap::new();
    for (b, block) in blocks.iter().enumerate() {
        if block.fixed() || l.col[b] == APART {
            continue;
        }
        let mut sides = BTreeMap::new();
        for p in &buses.ports[b] {
            let partners = buses.partners(nets, b, *p);
            let col = |x: &usize| l.col[*x];
            let leftward = partners.iter().filter(|x| col(x) < l.col[b]).count();
            let rightward = partners
                .iter()
                .filter(|x| col(x) > l.col[b] && col(x) != APART)
                .count();
            let net = match p {
                Port::Net(i) => *i,
                Port::Bus(k) => buses.attach[*k]
                    .iter()
                    .find(|a| a.block == b)
                    .and_then(|a| a.members.first())
                    .map_or(0, |m| m.0),
            };
            let drawn_left = nets.get(net).is_some_and(|n| {
                n.terminals
                    .iter()
                    .any(|t| t.block == b && t.side == Dir::Left)
            });
            // Partners only in its own column: the column's outer side, the same for both ends
            let outer_left = 2 * l.col[b] + 1 < l.columns.len();
            let left = if leftward + rightward == 0 {
                outer_left
            } else {
                leftward > rightward || (leftward == rightward && drawn_left)
            };
            sides.insert(*p, left);
        }
        out.insert(b, sides);
    }
    out
}

/// Each sheet symbol's pins on their sides, in the order of their partners' heights
fn sheet_pins(
    nets: &[SheetNet],
    buses: &Buses,
    at: &[Rect],
    y: &[i64],
    sides: &BTreeMap<usize, BTreeMap<Port, bool>>,
) -> Vec<PinOrder> {
    let mut out = Vec::new();
    for (b, ports) in sides {
        let mut left: Vec<(i64, Port)> = Vec::new();
        let mut right: Vec<(i64, Port)> = Vec::new();
        for (p, on_left) in ports {
            let partners = buses.partners(nets, *b, *p);
            let height = |x: &usize| y[*x] + at[*x].height() / 2;
            let mean_y = if partners.is_empty() {
                y[*b]
            } else {
                partners.iter().map(height).sum::<i64>() / partners.len() as i64
            };
            if *on_left {
                left.push((mean_y, *p));
            } else {
                right.push((mean_y, *p));
            }
        }
        left.sort_unstable();
        right.sort_unstable();
        out.push(PinOrder {
            block: *b,
            left: left.into_iter().map(|p| p.1).collect(),
            right: right.into_iter().map(|p| p.1).collect(),
        });
    }
    out
}

type Ends = (Vec<Vec<(Pt, Dir)>>, Vec<Vec<Vec<(Pt, Dir)>>>);

/// Where each terminal of each net is with the blocks at their heights `y`, and where each bus meets its blocks
fn terminal_ends(
    blocks: &[Block],
    nets: &[SheetNet],
    buses: &Buses,
    at: &[Rect],
    y: &[i64],
    pins: &[PinOrder],
) -> Ends {
    let mut sheet_pin: BTreeMap<(usize, Port), (Pt, Dir)> = BTreeMap::new();
    for p in pins {
        let r = at[p.block];
        // Snapped: a sheet symbol drawn off the grid still gets its pins on it
        let top = snap(y[p.block]);
        for (k, port) in p.left.iter().enumerate() {
            let at = Pt::new(snap(r.min.x), top + PIN_PITCH * (k as i64 + 1));
            sheet_pin.insert((p.block, *port), (at, Dir::Left));
        }
        for (k, port) in p.right.iter().enumerate() {
            let at = Pt::new(snap(r.max.x), top + PIN_PITCH * (k as i64 + 1));
            sheet_pin.insert((p.block, *port), (at, Dir::Right));
        }
    }
    let part_pin = |b: usize, t: &super::Terminal| {
        let from = blocks[b].rect.min;
        let to = Pt::new(at[b].min.x, y[b]);
        (
            Pt::new(t.at.x - from.x + to.x, t.at.y - from.y + to.y),
            t.side,
        )
    };
    let ends = nets
        .iter()
        .enumerate()
        .map(|(i, n)| {
            n.terminals
                .iter()
                .enumerate()
                .map(|(k, t)| {
                    let port = if buses.covered.contains(&(i, k)) {
                        buses
                            .attach
                            .iter()
                            .position(|a| {
                                a.iter()
                                    .any(|x| x.block == t.block && x.members.contains(&(i, k)))
                            })
                            .map(Port::Bus)
                    } else {
                        Some(Port::Net(i))
                    };
                    port.and_then(|p| sheet_pin.get(&(t.block, p)).copied())
                        .unwrap_or_else(|| part_pin(t.block, t))
                })
                .collect()
        })
        .collect();
    let bus_ends = buses
        .attach
        .iter()
        .enumerate()
        .map(|(k, attach)| {
            attach
                .iter()
                .map(|a| match sheet_pin.get(&(a.block, Port::Bus(k))) {
                    Some(e) => vec![*e],
                    None => a
                        .members
                        .iter()
                        .map(|(i, t)| part_pin(a.block, &nets[*i].terminals[*t]))
                        .collect(),
                })
                .collect()
        })
        .collect();
    (ends, bus_ends)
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
            if l.col[t.block] == APART {
                continue;
            }
            let own = ends[i][k].0.y - y[t.block];
            for (j, u) in n.terminals.iter().enumerate() {
                if u.block != t.block
                    && l.col[u.block] != APART
                    && l.col[u.block].abs_diff(l.col[t.block]) == 1
                {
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
