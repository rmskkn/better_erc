//! Orthogonal wire routing on a grid: the cheapest path from a start to a goal, scored by length, bends and
//! crossings, past boxes a wire may not run through and other nets' wires it may only cross

use crate::geom::{Dir, Pt, Rect, Segment};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// Most grid points one [`Map`] covers: a bound on the memory and time one search takes
pub const CELLS_MAX: usize = 4_000_000;

/// What a wire costs: the terms a route and a drawn wire are both scored by
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weights {
    /// Cost per `step` of wire
    pub len: f64,
    /// Cost per bend
    pub bend: f64,
    /// Cost per crossing with another net's wire
    pub cross: f64,
    /// Cost of a crossing within `step` of a pin end or a junction (a [`Map::mark`])
    pub cross_near: f64,
    /// The length wire is counted in
    pub step: i64,
}

/// One end of a route
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// A point; at a start, the way the wire must leave it, at a goal, the way the wire must run as it arrives
    Point(Pt, Option<Dir>),
    /// Any grid point of a wire of the same net, left or reached on any side: a T onto it or an extension of it
    On(Segment),
}

impl End {
    /// The box the end covers
    fn bbox(self) -> Rect {
        match self {
            End::Point(p, _) => Rect::of(p, p),
            End::On(s) => s.bbox(),
        }
    }
}

/// A route found: its corners from start to goal and its score
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    /// The start, each bend, the goal
    pub points: Vec<Pt>,
    /// What the route costs
    pub score: Score,
}

/// What a drawn or routed wire costs, and the counts the cost comes from
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Score {
    /// The weighted sum of length, bends and crossings
    pub cost: f64,
    /// Wire length, in the caller's unit
    pub length: i64,
    /// Corners where the way changes
    pub bends: usize,
    /// Other nets' wires crossed
    pub crossings: usize,
}

/// The grid a route runs on and what lies on it: boxes a wire may not run through, other nets' wires it may cross
/// at a cost but never run along, turn on or end on, and points it may not touch
pub struct Map {
    pitch: i64,
    /// The grid point at column 0, row 0
    origin: Pt,
    cols: usize,
    rows: usize,
    /// Per grid point: the edge to the right neighbour is blocked
    no_right: Vec<bool>,
    /// Per grid point: the edge to the neighbour below is blocked
    no_down: Vec<bool>,
    /// Per grid point: another net's point, never touched
    hard: Vec<bool>,
    /// Per grid point: inside another net's horizontal wire
    on_flat: Vec<bool>,
    /// Per grid point: inside another net's vertical wire
    on_upright: Vec<bool>,
    /// Per grid point: a crossing here is near a pin end or a junction
    near: Vec<bool>,
    /// Other nets' wires, to score a drawn wire's crossings
    wires: Vec<Segment>,
    /// Pin ends and junctions, to score a drawn wire's crossings
    marks: Vec<Pt>,
}

/// Why a map was refused
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapError {
    /// The pitch is zero or negative
    Pitch,
    /// The window holds more than [`CELLS_MAX`] grid points
    TooLarge(usize),
}

impl std::fmt::Display for MapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MapError::Pitch => write!(f, "the grid pitch must be positive"),
            MapError::TooLarge(n) => {
                write!(f, "{n} grid points, more than {CELLS_MAX}")
            }
        }
    }
}

impl std::error::Error for MapError {}

/// A search state: a grid point and the way the wire runs into it (4: the start, no way yet)
type State = (usize, u8);

const DIRS: [Dir; 4] = [Dir::Left, Dir::Right, Dir::Up, Dir::Down];

fn dir_index(d: Dir) -> u8 {
    match d {
        Dir::Left => 0,
        Dir::Right => 1,
        Dir::Up => 2,
        Dir::Down => 3,
    }
}

/// The way a straight piece runs, `None` for an empty or slanted one
fn heading(a: Pt, b: Pt) -> Option<Dir> {
    match ((b.x - a.x).signum(), (b.y - a.y).signum()) {
        (1, 0) => Some(Dir::Right),
        (-1, 0) => Some(Dir::Left),
        (0, 1) => Some(Dir::Down),
        (0, -1) => Some(Dir::Up),
        _ => None,
    }
}

impl Map {
    /// An empty map of the grid of `pitch` through `anchor`, over the grid points inside `window`
    pub fn new(pitch: i64, anchor: Pt, window: Rect) -> Result<Map, MapError> {
        if pitch <= 0 {
            return Err(MapError::Pitch);
        }
        let snap_down = |v: i64, a: i64| a + (v - a).div_euclid(pitch) * pitch;
        let origin = Pt::new(
            snap_down(window.min.x + pitch - 1, anchor.x),
            snap_down(window.min.y + pitch - 1, anchor.y),
        );
        let span = |lo: i64, hi: i64| {
            if hi < lo {
                0
            } else {
                ((hi - lo) / pitch + 1) as usize
            }
        };
        let cols = span(origin.x, window.max.x);
        let rows = span(origin.y, window.max.y);
        let n = cols.saturating_mul(rows);
        if n > CELLS_MAX {
            return Err(MapError::TooLarge(n));
        }
        Ok(Map {
            pitch,
            origin,
            cols,
            rows,
            no_right: vec![false; n],
            no_down: vec![false; n],
            hard: vec![false; n],
            on_flat: vec![false; n],
            on_upright: vec![false; n],
            near: vec![false; n],
            wires: Vec::new(),
            marks: Vec::new(),
        })
    }

    /// The grid point at `p`, when `p` is one inside the window
    fn cell(&self, p: Pt) -> Option<usize> {
        let (dx, dy) = (p.x - self.origin.x, p.y - self.origin.y);
        if dx < 0 || dy < 0 || dx % self.pitch != 0 || dy % self.pitch != 0 {
            return None;
        }
        let (c, r) = ((dx / self.pitch) as usize, (dy / self.pitch) as usize);
        (c < self.cols && r < self.rows).then_some(r * self.cols + c)
    }

    fn at(&self, cell: usize) -> Pt {
        let (c, r) = (cell % self.cols, cell / self.cols);
        Pt::new(
            self.origin.x + c as i64 * self.pitch,
            self.origin.y + r as i64 * self.pitch,
        )
    }

    /// The columns (or rows) whose coordinate `v` satisfies `lo <= v <= hi`, clipped to the window
    fn range(&self, lo: i64, hi: i64, origin: i64, count: usize) -> std::ops::Range<usize> {
        let first = (lo - origin + self.pitch - 1).div_euclid(self.pitch).max(0);
        let last = (hi - origin).div_euclid(self.pitch).min(count as i64 - 1);
        if last < first {
            0..0
        } else {
            first as usize..last as usize + 1
        }
    }

    /// No wire runs through the inside of `r`; along its edges it may
    pub fn block(&mut self, r: Rect) {
        // A horizontal edge at row y from x to x + pitch: y strictly inside, the edge sharing length with the box
        let rows = self.range(r.min.y + 1, r.max.y - 1, self.origin.y, self.rows);
        let cols = self.range(
            r.min.x - self.pitch + 1,
            r.max.x - 1,
            self.origin.x,
            self.cols,
        );
        for row in rows {
            for col in cols.clone() {
                self.no_right[row * self.cols + col] = true;
            }
        }
        let cols = self.range(r.min.x + 1, r.max.x - 1, self.origin.x, self.cols);
        let rows = self.range(
            r.min.y - self.pitch + 1,
            r.max.y - 1,
            self.origin.y,
            self.rows,
        );
        for row in rows {
            for col in cols.clone() {
                self.no_down[row * self.cols + col] = true;
            }
        }
    }

    /// Another net's wire: crossed at a cost, never run along, turned on or ended on. A wire off the grid, or a
    /// slanted one, cannot be crossed cleanly and blocks the edges through it.
    pub fn wire(&mut self, s: Segment) {
        if s.is_empty() {
            self.point(s.a);
            return;
        }
        self.wires.push(s);
        let flat = s.a.y == s.b.y;
        let upright = s.a.x == s.b.x;
        let on_grid = |v: i64, o: i64| (v - o).rem_euclid(self.pitch) == 0;
        let gridded = if flat {
            on_grid(s.a.y, self.origin.y)
        } else {
            upright && on_grid(s.a.x, self.origin.x)
        };
        if !gridded {
            self.block(s.bbox().grown(1));
            return;
        }
        self.point(s.a);
        self.point(s.b);
        let r = s.bbox();
        if flat {
            let Some(row) = self
                .range(r.min.y, r.max.y, self.origin.y, self.rows)
                .next()
            else {
                return;
            };
            for col in self.range(r.min.x + 1, r.max.x - 1, self.origin.x, self.cols) {
                self.on_flat[row * self.cols + col] = true;
            }
            // The wire runs between grid points too: no edge along it
            for col in self.range(
                r.min.x - self.pitch + 1,
                r.max.x - 1,
                self.origin.x,
                self.cols,
            ) {
                self.no_right[row * self.cols + col] = true;
            }
        } else {
            let Some(col) = self
                .range(r.min.x, r.max.x, self.origin.x, self.cols)
                .next()
            else {
                return;
            };
            for row in self.range(r.min.y + 1, r.max.y - 1, self.origin.y, self.rows) {
                self.on_upright[row * self.cols + col] = true;
            }
            for row in self.range(
                r.min.y - self.pitch + 1,
                r.max.y - 1,
                self.origin.y,
                self.rows,
            ) {
                self.no_down[row * self.cols + col] = true;
            }
        }
    }

    /// A point of another net (a pin end, a label's connection point, a wire end): never touched
    pub fn point(&mut self, p: Pt) {
        if let Some(c) = self.cell(p) {
            self.hard[c] = true;
        }
    }

    /// A pin end or a junction: a crossing within one `step` of it costs [`Weights::cross_near`]
    pub fn mark(&mut self, p: Pt, step: i64) {
        self.marks.push(p);
        let r = Rect::of(p, p).grown(step);
        for row in self.range(r.min.y, r.max.y, self.origin.y, self.rows) {
            for col in self.range(r.min.x, r.max.x, self.origin.x, self.cols) {
                let c = row * self.cols + col;
                let q = self.at(c);
                if (q.x - p.x).abs() + (q.y - p.y).abs() <= step {
                    self.near[c] = true;
                }
            }
        }
    }

    /// The neighbour of `cell` one pitch `d`, when the edge to it is open
    fn step_from(&self, cell: usize, d: Dir) -> Option<usize> {
        let (c, r) = (cell % self.cols, cell / self.cols);
        match d {
            Dir::Right => (c + 1 < self.cols && !self.no_right[cell]).then(|| cell + 1),
            Dir::Left => (c > 0 && !self.no_right[cell - 1]).then(|| cell - 1),
            Dir::Down => (r + 1 < self.rows && !self.no_down[cell]).then(|| cell + self.cols),
            Dir::Up => (r > 0 && !self.no_down[cell - self.cols]).then(|| cell - self.cols),
        }
    }

    /// Whether a wire running `d` lies along another net's wire at `cell`
    fn along(&self, cell: usize, d: Dir) -> bool {
        if d.is_horizontal() {
            self.on_flat[cell]
        } else {
            self.on_upright[cell]
        }
    }

    /// Whether a wire running `d` crosses another net's wire at `cell`
    fn across(&self, cell: usize, d: Dir) -> bool {
        if d.is_horizontal() {
            self.on_upright[cell]
        } else {
            self.on_flat[cell]
        }
    }

    /// Scores a drawn wire, given by its corners, the way a route is scored: length, bends at each corner where the
    /// way changes, crossings with this map's wires past both ends
    pub fn score(&self, w: &Weights, points: &[Pt]) -> Score {
        let mut s = Score::default();
        let pieces: Vec<Segment> = points
            .windows(2)
            .map(|p| Segment::new(p[0], p[1]))
            .filter(|p| !p.is_empty())
            .collect();
        for p in &pieces {
            s.length += p.len();
            for o in &self.wires {
                let Some(x) = crossing(*p, *o) else { continue };
                s.crossings += 1;
                let near = self
                    .marks
                    .iter()
                    .any(|m| (m.x - x.x).abs() + (m.y - x.y).abs() <= w.step);
                s.cost += if near { w.cross_near } else { w.cross };
            }
        }
        for pair in pieces.windows(2) {
            if heading(pair[0].a, pair[0].b) != heading(pair[1].a, pair[1].b) {
                s.bends += 1;
            }
        }
        s.cost += w.len * s.length as f64 / w.step.max(1) as f64 + w.bend * s.bends as f64;
        s
    }

    /// The grid points an end covers, each with the way the wire must run there
    fn cells(&self, end: End) -> Vec<(usize, Option<Dir>)> {
        match end {
            End::Point(p, d) => self.cell(p).map(|c| (c, d)).into_iter().collect(),
            End::On(s) => {
                let r = s.bbox();
                let mut out = Vec::new();
                for row in self.range(r.min.y, r.max.y, self.origin.y, self.rows) {
                    for col in self.range(r.min.x, r.max.x, self.origin.x, self.cols) {
                        let c = row * self.cols + col;
                        if s.contains(self.at(c)) {
                            out.push((c, None));
                        }
                    }
                }
                out
            }
        }
    }

    /// The cheapest route from any of `starts` to any of `goals` that costs at most `limit`, `None` when there is
    /// none. Ties between routes of equal cost are broken the same way on every run.
    pub fn route(&self, w: &Weights, starts: &[End], goals: &[End], limit: f64) -> Option<Route> {
        let n = self.cols * self.rows;
        let goal_boxes: Vec<Rect> = goals.iter().map(|g| g.bbox()).collect();
        let per_nm = w.len / w.step.max(1) as f64;
        let estimate = |p: Pt| {
            let d = goal_boxes
                .iter()
                .map(|b| {
                    let dx = (b.min.x - p.x).max(p.x - b.max.x).max(0);
                    let dy = (b.min.y - p.y).max(p.y - b.max.y).max(0);
                    dx + dy
                })
                .min()
                .unwrap_or(0);
            d as f64 * per_nm
        };
        let mut goal_at: Vec<Option<Option<Dir>>> = vec![None; n];
        for (c, d) in goals.iter().flat_map(|g| self.cells(*g)) {
            goal_at[c] = Some(d);
        }
        let index = |(cell, d): State| cell * 5 + d as usize;
        let mut best = vec![f64::INFINITY; n * 5];
        let mut from: Vec<Option<State>> = vec![None; n * 5];
        let mut heap = BinaryHeap::new();
        let mut leave: Vec<Option<Dir>> = vec![None; n];
        for (c, d) in starts.iter().flat_map(|s| self.cells(*s)) {
            leave[c] = d;
            best[index((c, 4))] = 0.0;
            heap.push(Open {
                f: estimate(self.at(c)),
                g: 0.0,
                state: (c, 4),
            });
        }
        let step_cost = w.len * self.pitch as f64 / w.step.max(1) as f64;
        while let Some(Open { g, state, .. }) = heap.pop() {
            if g > best[index(state)] || g > limit {
                continue;
            }
            let (cell, d) = state;
            let running = (d < 4).then(|| DIRS[d as usize]);
            if let (Some(want), Some(run)) = (goal_at[cell], running)
                && want.is_none_or(|x| x == run)
            {
                return Some(self.trace(w, &from, state, index));
            }
            for next in DIRS {
                if running.is_some_and(|r| r == next.opposite()) {
                    continue;
                }
                if running.is_none() && leave[cell].is_some_and(|l| l != next) {
                    continue;
                }
                let turning = running.is_some_and(|r| r != next);
                // Another net's wire is only ever crossed straight: a turn on it would join the nets
                if turning && (self.on_flat[cell] || self.on_upright[cell]) {
                    continue;
                }
                let Some(to) = self.step_from(cell, next) else {
                    continue;
                };
                let at_goal = goal_at[to].is_some();
                if self.hard[to] && !at_goal {
                    continue;
                }
                if self.along(to, next) {
                    continue;
                }
                let mut cost = g + step_cost + if turning { w.bend } else { 0.0 };
                if self.across(to, next) {
                    if at_goal {
                        continue;
                    }
                    cost += if self.near[to] { w.cross_near } else { w.cross };
                }
                let st = (to, dir_index(next));
                if cost < best[index(st)] && cost <= limit {
                    best[index(st)] = cost;
                    from[index(st)] = Some(state);
                    heap.push(Open {
                        f: cost + estimate(self.at(to)),
                        g: cost,
                        state: st,
                    });
                }
            }
        }
        None
    }

    /// The route that ends in `end`, back along `from`, as corners
    fn trace(
        &self,
        w: &Weights,
        from: &[Option<State>],
        end: State,
        index: impl Fn(State) -> usize,
    ) -> Route {
        let mut cells = vec![end.0];
        let mut at = end;
        while let Some(prev) = from[index(at)] {
            cells.push(prev.0);
            at = prev;
        }
        cells.reverse();
        let pts: Vec<Pt> = cells.iter().map(|c| self.at(*c)).collect();
        let mut points = vec![pts[0]];
        for i in 1..pts.len() {
            let last = i + 1 == pts.len();
            if last || heading(pts[i - 1], pts[i]) != heading(pts[i], pts[i + 1]) {
                points.push(pts[i]);
            }
        }
        let score = self.score(w, &points);
        Route { points, score }
    }
}

/// Where a horizontal and a vertical piece cross, each past the other's ends
fn crossing(a: Segment, b: Segment) -> Option<Pt> {
    let flat = |s: Segment| s.a.y == s.b.y && s.a.x != s.b.x;
    let upright = |s: Segment| s.a.x == s.b.x && s.a.y != s.b.y;
    let (h, v) = if flat(a) && upright(b) {
        (a, b)
    } else if flat(b) && upright(a) {
        (b, a)
    } else {
        return None;
    };
    let (x, y) = (v.a.x, h.a.y);
    let inside = |p: i64, q: i64, r: i64| p.min(q) < r && r < p.max(q);
    (inside(h.a.x, h.b.x, x) && inside(v.a.y, v.b.y, y)).then_some(Pt::new(x, y))
}

/// An entry of the open list: cheapest estimate first, then the cheapest so far, then the lowest state
#[derive(Clone, Copy, Debug)]
struct Open {
    f: f64,
    g: f64,
    state: State,
}

impl PartialEq for Open {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}

impl Eq for Open {}

impl PartialOrd for Open {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Open {
    /// Reversed, so the max-heap pops the cheapest first
    fn cmp(&self, o: &Self) -> Ordering {
        o.f.total_cmp(&self.f)
            .then(o.g.total_cmp(&self.g))
            .then(o.state.cmp(&self.state))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: Weights = Weights {
        len: 1.0,
        bend: 2.0,
        cross: 4.0,
        cross_near: 8.0,
        step: 10,
    };

    fn p(x: i64, y: i64) -> Pt {
        Pt::new(x, y)
    }

    fn map() -> Map {
        Map::new(5, p(0, 0), Rect::of(p(0, 0), p(100, 100))).expect("small window")
    }

    #[test]
    fn a_straight_route_has_no_bend() {
        let r = map()
            .route(
                &W,
                &[End::Point(p(10, 50), Some(Dir::Right))],
                &[End::Point(p(60, 50), Some(Dir::Right))],
                f64::INFINITY,
            )
            .expect("open field");
        assert_eq!(r.points, [p(10, 50), p(60, 50)]);
        assert_eq!((r.score.length, r.score.bends), (50, 0));
        assert_eq!(r.score.cost, 5.0);
    }

    #[test]
    fn a_box_is_walked_around() {
        let mut m = map();
        m.block(Rect::of(p(30, 40), p(40, 60)));
        let r = m
            .route(
                &W,
                &[End::Point(p(10, 50), Some(Dir::Right))],
                &[End::Point(p(60, 50), None)],
                f64::INFINITY,
            )
            .expect("room above and below");
        // Right, up or down past the box, right, back to the row of the goal
        assert_eq!(r.score.bends, 3, "{:?}", r.points);
        // Along the box's edge is allowed
        assert!(
            r.points.iter().any(|q| q.y == 40 || q.y == 60),
            "{:?}",
            r.points
        );
    }

    #[test]
    fn the_ends_set_the_way_in_and_out() {
        // Leaving up and arriving running down forces a U over the top
        let r = map()
            .route(
                &W,
                &[End::Point(p(10, 50), Some(Dir::Up))],
                &[End::Point(p(30, 50), Some(Dir::Down))],
                f64::INFINITY,
            )
            .expect("open field");
        assert_eq!(r.score.bends, 2, "{:?}", r.points);
        assert_eq!(r.points[0], p(10, 50));
        assert!(r.points[1].y < 50);
    }

    #[test]
    fn another_wire_is_crossed_at_a_cost_never_joined() {
        let mut m = map();
        m.wire(Segment::new(p(30, 0), p(30, 100)));
        let r = m
            .route(
                &W,
                &[End::Point(p(10, 50), None)],
                &[End::Point(p(60, 50), None)],
                f64::INFINITY,
            )
            .expect("crossing allowed");
        assert_eq!(r.score.crossings, 1);
        assert_eq!(r.score.cost, 5.0 + 4.0);
        // Near a junction the crossing costs more
        m.mark(p(30, 45), 10);
        let r = m
            .route(
                &W,
                &[End::Point(p(10, 50), None)],
                &[End::Point(p(60, 50), None)],
                f64::INFINITY,
            )
            .expect("crossing allowed");
        assert_eq!(r.score.cost, 5.0 + 8.0);
        // A goal on the other wire is never reached: it would join the nets
        assert!(
            m.route(
                &W,
                &[End::Point(p(10, 50), None)],
                &[End::Point(p(30, 70), None)],
                f64::INFINITY,
            )
            .is_none()
        );
    }

    #[test]
    fn a_wire_of_the_same_net_is_reached_anywhere() {
        let r = map()
            .route(
                &W,
                &[End::Point(p(10, 50), Some(Dir::Right))],
                &[End::On(Segment::new(p(40, 0), p(40, 100)))],
                f64::INFINITY,
            )
            .expect("open field");
        assert_eq!(r.points, [p(10, 50), p(40, 50)]);
    }

    #[test]
    fn a_route_may_leave_a_wire_anywhere() {
        let r = map()
            .route(
                &W,
                &[End::On(Segment::new(p(10, 20), p(10, 80)))],
                &[End::Point(p(40, 50), Some(Dir::Right))],
                f64::INFINITY,
            )
            .expect("open field");
        assert_eq!(r.points, [p(10, 50), p(40, 50)]);
    }

    #[test]
    fn the_limit_cuts_the_search() {
        let goal = [End::Point(p(60, 50), None)];
        let start = [End::Point(p(10, 50), None)];
        assert!(map().route(&W, &start, &goal, 4.0).is_none());
        assert!(map().route(&W, &start, &goal, 5.0).is_some());
    }

    #[test]
    fn a_drawn_wire_scores_as_a_route() {
        let mut m = map();
        m.wire(Segment::new(p(30, 0), p(30, 100)));
        let s = m.score(&W, &[p(10, 50), p(10, 20), p(60, 20), p(60, 50)]);
        assert_eq!((s.length, s.bends, s.crossings), (110, 2, 1));
        assert_eq!(s.cost, 11.0 + 4.0 + 4.0);
    }

    #[test]
    fn a_huge_window_is_refused() {
        let big = Rect::of(p(0, 0), p(10_000_000, 10_000_000));
        assert!(matches!(
            Map::new(1, p(0, 0), big),
            Err(MapError::TooLarge(_))
        ));
        assert_eq!(Map::new(0, p(0, 0), big).err(), Some(MapError::Pitch));
    }
}
