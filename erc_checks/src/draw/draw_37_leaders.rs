//! Leaders: dotted or dashed lines from the border of a note box to what the note is about, in any colour

use erc_analysis::scene::{Item, ItemKind as K, Scene};
use erc_model::Pt;
use erc_model::geometry::{DrawnGraphic, Rect, Segment};

/// How far off a note box's border a leader may start and still count as starting on it, in nanometres
const BORDER_SLACK: i64 = 150_000;

/// A leader, from its note box to its tip
#[derive(Debug)]
pub(super) struct Leader<'s> {
    /// The note box it starts at
    pub note: &'s Item,
    /// Two points or more, the one on the note box first
    pub points: Vec<Pt>,
}

impl Leader<'_> {
    /// The end away from the note box
    pub fn tip(&self) -> Option<Pt> {
        self.points.last().copied()
    }

    /// Its straight pieces, the one at the note box first
    pub fn legs(&self) -> impl Iterator<Item = Segment> + '_ {
        self.points.windows(2).map(|w| Segment::new(w[0], w[1]))
    }
}

/// Whether a graphic can be a piece of a leader: an open broken line. A solid line is an underline, a strike-out or
/// a drawing of its own.
fn is_line(g: &DrawnGraphic) -> bool {
    let broken = matches!(
        g.stroke.style.as_str(),
        "dot" | "dash" | "dash_dot" | "dash_dot_dot"
    );
    g.kind == "polyline"
        && g.fill.is_none()
        && broken
        && g.points.len() >= 2
        && g.points.first() != g.points.last()
}

fn on_border(p: Pt, r: Rect) -> bool {
    r.grown(BORDER_SLACK).contains(p) && !r.grown(-BORDER_SLACK).contains(p)
}

/// The note box a line starts at and the line's points from there; `None` for a line that touches no note box, or
/// joins two
fn start<'s>(line: &[Pt], notes: &[&'s Item]) -> Option<(&'s Item, Vec<Pt>)> {
    let note_at = |p: Option<&Pt>| {
        let p = *p?;
        notes.iter().copied().find(|n| on_border(p, n.rect))
    };
    match (note_at(line.first()), note_at(line.last())) {
        (Some(note), None) => Some((note, line.to_vec())),
        (None, Some(note)) => Some((note, line.iter().rev().copied().collect())),
        _ => None,
    }
}

/// The line drawn on over the pieces that start where it ends; they are taken out of `left`
fn follow(mut points: Vec<Pt>, left: &mut Vec<&[Pt]>) -> Vec<Pt> {
    while let Some(end) = points.last().copied() {
        let joins = |l: &&[Pt]| l.first() == Some(&end) || l.last() == Some(&end);
        let Some(i) = left.iter().position(joins) else {
            break;
        };
        let next = left.remove(i);
        if next.first() == Some(&end) {
            points.extend(next.iter().skip(1).copied());
        } else {
            points.extend(next.iter().rev().skip(1).copied());
        }
    }
    points
}

/// The leaders of a sheet, in file order of the piece at the note box
pub(super) fn leaders<'s>(scene: &'s Scene) -> Vec<Leader<'s>> {
    let boxes = scene.items.iter().filter(|i| i.kind == K::TextBox);
    let notes: Vec<&Item> = boxes.collect();
    let lines = scene.geometry.graphics.iter().filter(|g| is_line(g));
    let mut left: Vec<&[Pt]> = lines.map(|g| g.points.as_slice()).collect();
    let mut out = Vec::new();
    loop {
        let mut lines = left.iter().enumerate();
        let first = lines.find_map(|(i, l)| Some((i, start(l, &notes)?)));
        let Some((i, (note, points))) = first else {
            return out;
        };
        left.remove(i);
        let points = follow(points, &mut left);
        out.push(Leader { note, points });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(x: i64, y: i64) -> Pt {
        Pt::new(x * 1_000_000, y * 1_000_000)
    }

    #[test]
    fn pieces_are_followed_either_way_round() {
        let (b, c) = ([pt(9, 9), pt(5, 5)], [pt(9, 9), pt(9, 20)]);
        let far = [pt(50, 50), pt(60, 60)];
        let mut left: Vec<&[Pt]> = vec![&c, &far, &b];
        let points = follow(vec![pt(0, 5), pt(5, 5)], &mut left);
        assert_eq!(points, [pt(0, 5), pt(5, 5), pt(9, 9), pt(9, 20)]);
        assert_eq!(left.len(), 1);
    }

    #[test]
    fn a_point_on_the_border() {
        let r = Rect::of(pt(0, 0), pt(20, 10));
        assert!(on_border(pt(20, 5), r));
        assert!(on_border(pt(0, 0), r));
        assert!(!on_border(pt(10, 5), r));
        assert!(!on_border(pt(21, 5), r));
    }
}
