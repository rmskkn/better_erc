//! Points, boxes, straight segments and directions on integer coordinates, y down

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// A point, y down, in the unit the caller draws in (KiCad: nanometres)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Pt {
    pub x: i64,
    pub y: i64,
}

impl Pt {
    pub const fn new(x: i64, y: i64) -> Pt {
        Pt { x, y }
    }
}

/// One of the four directions on the sheet
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

impl Dir {
    /// The unit step, y down
    pub fn step(self) -> (i64, i64) {
        match self {
            Dir::Left => (-1, 0),
            Dir::Right => (1, 0),
            Dir::Up => (0, -1),
            Dir::Down => (0, 1),
        }
    }

    pub fn opposite(self) -> Dir {
        match self {
            Dir::Left => Dir::Right,
            Dir::Right => Dir::Left,
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
        }
    }

    pub fn is_horizontal(self) -> bool {
        matches!(self, Dir::Left | Dir::Right)
    }

    pub fn name(self) -> &'static str {
        match self {
            Dir::Left => "left",
            Dir::Right => "right",
            Dir::Up => "up",
            Dir::Down => "down",
        }
    }
}

/// A box, y down; `min` is its top left corner
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Rect {
    pub min: Pt,
    pub max: Pt,
}

impl Rect {
    /// The box of two corners, in any order
    pub fn of(a: Pt, b: Pt) -> Rect {
        Rect {
            min: Pt::new(a.x.min(b.x), a.y.min(b.y)),
            max: Pt::new(a.x.max(b.x), a.y.max(b.y)),
        }
    }

    /// The box around points; `None` for no points
    pub fn around(points: impl IntoIterator<Item = Pt>) -> Option<Rect> {
        let mut it = points.into_iter();
        let first = it.next()?;
        Some(it.fold(Rect::of(first, first), |r, p| r.union(Rect::of(p, p))))
    }

    /// The box around both
    pub fn union(self, o: Rect) -> Rect {
        Rect {
            min: Pt::new(self.min.x.min(o.min.x), self.min.y.min(o.min.y)),
            max: Pt::new(self.max.x.max(o.max.x), self.max.y.max(o.max.y)),
        }
    }

    /// Grown by `margin` on every side
    pub fn grown(self, margin: i64) -> Rect {
        Rect {
            min: Pt::new(self.min.x - margin, self.min.y - margin),
            max: Pt::new(self.max.x + margin, self.max.y + margin),
        }
    }

    /// Whether the two boxes share area or an edge
    pub fn touches(self, o: Rect) -> bool {
        self.min.x <= o.max.x
            && o.min.x <= self.max.x
            && self.min.y <= o.max.y
            && o.min.y <= self.max.y
    }

    /// Whether the two boxes share area; boxes that only touch do not
    pub fn overlaps(self, o: Rect) -> bool {
        self.min.x < o.max.x && o.min.x < self.max.x && self.min.y < o.max.y && o.min.y < self.max.y
    }

    /// The box both share, when they share area
    pub fn intersection(self, o: Rect) -> Option<Rect> {
        self.overlaps(o).then(|| Rect {
            min: Pt::new(self.min.x.max(o.min.x), self.min.y.max(o.min.y)),
            max: Pt::new(self.max.x.min(o.max.x), self.max.y.min(o.max.y)),
        })
    }

    /// How far apart the two boxes are on the axis they are farthest apart on: negative when they share area, 0
    /// when they only touch
    pub fn separation(self, o: Rect) -> i64 {
        let dx = (o.min.x - self.max.x).max(self.min.x - o.max.x);
        let dy = (o.min.y - self.max.y).max(self.min.y - o.max.y);
        dx.max(dy)
    }

    /// Whether `o` lies wholly inside, clear of the edges
    pub fn encloses(self, o: Rect) -> bool {
        self.min.x < o.min.x && self.min.y < o.min.y && o.max.x < self.max.x && o.max.y < self.max.y
    }

    /// The gap between the two boxes, 0 when they touch or overlap
    pub fn gap(self, o: Rect) -> i64 {
        self.separation(o).max(0)
    }

    pub fn width(self) -> i64 {
        self.max.x - self.min.x
    }

    pub fn height(self) -> i64 {
        self.max.y - self.min.y
    }

    pub fn center(self) -> Pt {
        Pt::new((self.min.x + self.max.x) / 2, (self.min.y + self.max.y) / 2)
    }

    /// Whether `p` is inside or on an edge
    pub fn contains(self, p: Pt) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }
}

/// A straight segment between two points
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Segment {
    pub a: Pt,
    pub b: Pt,
}

impl Segment {
    pub const fn new(a: Pt, b: Pt) -> Segment {
        Segment { a, b }
    }

    pub fn bbox(self) -> Rect {
        Rect::of(self.a, self.b)
    }

    /// Manhattan length (the diagonal of a diagonal segment counts both ways)
    pub fn len(self) -> i64 {
        (self.a.x - self.b.x).abs() + (self.a.y - self.b.y).abs()
    }

    pub fn is_empty(self) -> bool {
        self.a == self.b
    }

    /// Whether `p` lies on the segment, ends included
    pub fn contains(self, p: Pt) -> bool {
        orient(self.a, self.b, p) == 0 && self.bbox().contains(p)
    }

    /// Whether the two cross at a point inside both, not at an end
    pub fn crosses(self, o: Segment) -> bool {
        let (d1, d2) = (orient(self.a, self.b, o.a), orient(self.a, self.b, o.b));
        let (d3, d4) = (orient(o.a, o.b, self.a), orient(o.a, o.b, self.b));
        d1.signum() * d2.signum() < 0 && d3.signum() * d4.signum() < 0
    }

    /// Whether the two meet: cross, or one ends on the other
    pub fn touches(self, o: Segment) -> bool {
        self.crosses(o)
            || self.contains(o.a)
            || self.contains(o.b)
            || o.contains(self.a)
            || o.contains(self.b)
    }

    /// The straight distance from `p` to the segment
    pub fn distance_to(self, p: Pt) -> f64 {
        let (a, b) = (self.a, self.b);
        let (dx, dy) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
        let (px, py) = ((p.x - a.x) as f64, (p.y - a.y) as f64);
        let len2 = dx * dx + dy * dy;
        let t = if len2 == 0.0 {
            0.0
        } else {
            ((px * dx + py * dy) / len2).clamp(0.0, 1.0)
        };
        let (ex, ey) = (px - t * dx, py - t * dy);
        (ex * ex + ey * ey).sqrt()
    }

    /// The straight distance between the two, 0 where they meet
    pub fn distance(self, o: Segment) -> f64 {
        if self.crosses(o) {
            return 0.0;
        }
        [
            o.distance_to(self.a),
            o.distance_to(self.b),
            self.distance_to(o.a),
            self.distance_to(o.b),
        ]
        .into_iter()
        .fold(f64::INFINITY, f64::min)
    }
}

/// Twice the signed area of the triangle `a`, `b`, `c`: which side of `a`-`b` the point `c` is on
fn orient(a: Pt, b: Pt, c: Pt) -> i128 {
    (b.x - a.x) as i128 * (c.y - a.y) as i128 - (b.y - a.y) as i128 * (c.x - a.x) as i128
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_apart_touching_and_sharing_area() {
        let a = Rect::of(Pt::new(10, 10), Pt::new(0, 0));
        assert_eq!(a.min, Pt::new(0, 0));
        let beside = Rect::of(Pt::new(15, 0), Pt::new(20, 10));
        assert_eq!(a.separation(beside), 5);
        assert_eq!(a.gap(beside), 5);
        let touching = Rect::of(Pt::new(10, 0), Pt::new(20, 10));
        assert!(a.touches(touching) && !a.overlaps(touching));
        let inside = Rect::of(Pt::new(2, 2), Pt::new(4, 4));
        assert!(a.encloses(inside));
        assert_eq!(a.separation(inside), -4);
        assert_eq!(a.gap(inside), 0);
        assert_eq!(a.intersection(inside), Some(inside));
    }

    #[test]
    fn segments_cross_only_inside_both() {
        let s = |a: (i64, i64), b: (i64, i64)| Segment::new(Pt::new(a.0, a.1), Pt::new(b.0, b.1));
        assert!(s((0, 0), (10, 10)).crosses(s((0, 10), (10, 0))));
        assert!(!s((0, 0), (10, 0)).crosses(s((10, 0), (10, 10))));
        assert!(s((0, 0), (10, 0)).touches(s((10, 0), (10, 10))));
        assert!(!s((0, 0), (10, 0)).touches(s((11, 0), (11, 10))));
        assert!(s((0, 0), (10, 0)).contains(Pt::new(10, 0)));
        assert!(!s((0, 0), (10, 0)).contains(Pt::new(11, 0)));
        assert_eq!(s((0, 0), (0, 10)).distance(s((3, 0), (3, 10))), 3.0);
        assert_eq!(s((0, 0), (3, 4)).len(), 7);
    }
}
