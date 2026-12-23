//! The copper of one net as a graph, for the checks that follow a current through it (`LAY-16`, `ANA-23`): pads, vias
//! and the filled polygons of zones conduct as one node each, tracks are cut where something touches them.

use super::copper::{Copper, Pour, nearest, pad_copper, pours, stack, via_on};
use super::lay_12::lists;
use crate::Ctx;
use draw_check::Rect;
use erc_model::layout::{Layout, Pad, PadId, Pt, Track, Via};
use erc_model::{NetId, PinId};
use std::collections::BTreeSet;

/// Copper closer than this touches, nm
const TOUCHING_NM: f64 = 1_000.0;

/// How far apart the places are at which a track is held against the copper it runs over, nm, and the most of them
const STEP_NM: f64 = 100_000.0;
const STEPS_MAX: f64 = 2_000.0;

/// What conducts as one
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Node {
    Pad(PadId),
    Via,
    /// One filled polygon of a zone
    Pour,
    /// A place on a track where another one meets it
    Spot,
}

/// A piece of a track between two nodes
#[derive(Clone, Copy)]
pub(crate) struct Run<'l> {
    pub track: &'l Track,
    /// nm
    pub length: f64,
}

/// What joins two nodes: a piece of a track, or copper on copper
#[derive(Clone, Copy)]
pub(crate) struct Link<'l> {
    pub ends: [usize; 2],
    /// Where it meets each end
    pub at: [Pt; 2],
    pub run: Option<Run<'l>>,
}

impl Link<'_> {
    /// The other end from `node`
    pub fn far(&self, node: usize) -> usize {
        self.ends[usize::from(self.ends[0] == node)]
    }

    /// Where it meets `node`
    pub fn place(&self, node: usize) -> Pt {
        self.at[usize::from(self.ends[0] != node)]
    }

    pub fn middle(&self) -> Pt {
        Rect::of(self.at[0], self.at[1]).center()
    }
}

/// A board with the fills of its zones ready to look at
pub(crate) struct BoardCopper<'l> {
    layout: &'l Layout,
    pours: Vec<Pour<'l>>,
    layers: Vec<&'l str>,
}

impl<'l> BoardCopper<'l> {
    pub fn of(layout: &'l Layout) -> BoardCopper<'l> {
        BoardCopper {
            layout,
            pours: pours(layout),
            layers: stack(layout),
        }
    }

    /// The copper of a schematic net; `None` for a net without a pad on the board
    pub fn net(&self, net: NetId) -> Option<NetCopper<'l>> {
        let pads = || {
            let all = self.layout.pads.iter().enumerate();
            all.filter(move |(_, p)| p.net == Some(net) && p.kind != "np_thru_hole")
        };
        let name = pads().find_map(|(_, p)| p.net_name.as_deref())?;
        let mut places: Vec<Place> = pads()
            .filter_map(|(i, pad)| Place::of(Body::Pad(PadId::from_index(i), pad)))
            .collect();
        let vias = self.layout.vias.iter();
        places.extend(
            vias.filter(|v| v.net_name.as_deref() == Some(name))
                .filter_map(|v| Place::of(Body::Via(v))),
        );
        let poured = || {
            let all = self.pours.iter();
            all.filter(move |p| p.zone.net_name.as_deref() == Some(name))
        };
        places.extend(poured().filter_map(|p| Place::of(Body::Pour(p))));
        let tracks = self.layout.tracks.iter();
        let lines: Vec<Line> = tracks
            .filter(|t| t.net_name.as_deref() == Some(name))
            .filter_map(Line::of)
            .collect();
        Some(NetCopper::joined(
            self,
            &places,
            &lines,
            poured().all(|p| p.filled),
        ))
    }

    /// The thickness of the copper of a layer, where the board's stackup states it, nm
    pub fn thickness(&self, layer: &str) -> Option<i64> {
        let mut layers = self.layout.stackup.iter();
        layers
            .find(|l| l.name == layer && l.kind == "copper")?
            .thickness
            .filter(|t| *t > 0)
    }
}

/// The copper of a net and what joins it
pub(crate) struct NetCopper<'l> {
    layout: &'l Layout,
    pub nodes: Vec<Node>,
    pub links: Vec<Link<'l>>,
    /// No zone of the net waits for its fill, so what the graph joins is joined
    pub filled: bool,
}

impl<'l> NetCopper<'l> {
    fn joined(
        board: &BoardCopper<'l>,
        places: &[Place<'_, 'l>],
        lines: &[Line<'l>],
        filled: bool,
    ) -> NetCopper<'l> {
        let mut out = NetCopper {
            layout: board.layout,
            nodes: places.iter().map(Place::node).collect(),
            links: Vec::new(),
            filled,
        };
        for (i, a) in places.iter().enumerate() {
            for (j, b) in places.iter().enumerate().skip(i + 1) {
                if a.bbox.touches(b.bbox)
                    && board.layers.iter().any(|l| a.is_on(l) && b.is_on(l))
                    && let Some(at) = a.joint(b)
                {
                    out.links.push(Link {
                        ends: [i, j],
                        at: [at, at],
                        run: None,
                    });
                }
            }
        }
        // The places along each track where a node touches it
        let mut cuts: Vec<Vec<(f64, usize)>> = lines
            .iter()
            .map(|line| {
                let near = places
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.is_on(&line.track.layer) && p.bbox.touches(line.bbox));
                near.flat_map(|(i, p)| line.contacts(p).into_iter().map(move |s| (s, i)))
                    .collect()
            })
            .collect();
        for (i, a) in lines.iter().enumerate() {
            for (j, b) in lines.iter().enumerate().skip(i + 1) {
                if a.track.layer != b.track.layer || !a.bbox.touches(b.bbox) {
                    continue;
                }
                for (on_a, on_b) in a.meets(b) {
                    cuts[i].push((on_a, out.nodes.len()));
                    cuts[j].push((on_b, out.nodes.len()));
                    out.nodes.push(Node::Spot);
                }
            }
        }
        for (line, mut cuts) in lines.iter().zip(cuts) {
            cuts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            for pair in cuts.windows(2) {
                let [(from, a), (to, b)] = [pair[0], pair[1]];
                if a != b {
                    let length = to - from;
                    out.links.push(Link {
                        ends: [a, b],
                        at: [line.at(from), line.at(to)],
                        run: (length > 0.0).then_some(Run {
                            track: line.track,
                            length,
                        }),
                    });
                }
            }
        }
        out
    }

    /// The nodes of a pin's pads
    pub fn of_pin(&self, cx: &Ctx, pin: PinId) -> Vec<usize> {
        let p = cx.board().pin(pin);
        let is_pin = |id: PadId| {
            let pad = self.layout.pad(id);
            pad.number == p.number && self.layout.footprint(pad.footprint).part == Some(p.part)
        };
        (0..self.nodes.len())
            .filter(|i| matches!(self.nodes[*i], Node::Pad(id) if is_pin(id)))
            .collect()
    }

    /// The links at each node, by index
    pub fn by_node(&self) -> Vec<Vec<usize>> {
        let mut out = vec![Vec::new(); self.nodes.len()];
        for (i, link) in self.links.iter().enumerate() {
            for end in link.ends {
                out[end].push(i);
            }
        }
        out
    }

    /// The nodes that hang together with any of `from`
    pub fn reached(&self, from: &[usize]) -> BTreeSet<usize> {
        let at = self.by_node();
        let mut seen: BTreeSet<usize> = from.iter().copied().collect();
        let mut open: Vec<usize> = from.to_vec();
        while let Some(node) = open.pop() {
            for link in &at[node] {
                let far = self.links[*link].far(node);
                if seen.insert(far) {
                    open.push(far);
                }
            }
        }
        seen
    }
}

/// A pad, a via or a pour
enum Body<'p, 'l> {
    Pad(PadId, &'l Pad),
    Via(&'l Via),
    Pour(&'p Pour<'l>),
}

struct Place<'p, 'l> {
    body: Body<'p, 'l>,
    /// Its pieces; empty for a pour, which has an area
    copper: Vec<Copper>,
    bbox: Rect,
}

impl<'p, 'l> Place<'p, 'l> {
    /// `None` for a pad without copper
    fn of(body: Body<'p, 'l>) -> Option<Place<'p, 'l>> {
        let copper = match &body {
            Body::Pad(_, pad) => pad_copper(pad),
            Body::Via(via) => vec![Copper::via(via)],
            Body::Pour(_) => Vec::new(),
        };
        let bbox = match &body {
            Body::Pour(pour) => pour.area.bbox(),
            _ => super::copper::bbox(&copper)?,
        };
        Some(Place { body, copper, bbox })
    }

    fn node(&self) -> Node {
        match self.body {
            Body::Pad(id, _) => Node::Pad(id),
            Body::Via(_) => Node::Via,
            Body::Pour(_) => Node::Pour,
        }
    }

    fn is_on(&self, layer: &str) -> bool {
        match self.body {
            Body::Pad(_, pad) => lists(&pad.layers, layer),
            Body::Via(via) => via_on(via, layer),
            Body::Pour(pour) => pour.layer == layer,
        }
    }

    /// Where the two touch, when they do: at the middle of a pad or via on a pour
    fn joint(&self, other: &Place) -> Option<Pt> {
        let on_pour = |pour: &Pour, item: &Place, at: Pt| {
            let near = pour.area.nearest_of(&item.copper, TOUCHING_NM);
            near.map(|_| at)
        };
        match (&self.body, &other.body) {
            (Body::Pour(a), Body::Pour(b)) => a
                .area
                .nearest_area(&b.area, TOUCHING_NM, &|_| true)
                .map(|n| n.middle()),
            (Body::Pour(pour), Body::Pad(_, pad)) => on_pour(pour, other, pad.at),
            (Body::Pour(pour), Body::Via(via)) => on_pour(pour, other, via.at),
            (Body::Pad(_, pad), Body::Pour(pour)) => on_pour(pour, self, pad.at),
            (Body::Via(via), Body::Pour(pour)) => on_pour(pour, self, via.at),
            _ => nearest(&self.copper, &other.copper)
                .filter(|n| n.gap <= TOUCHING_NM)
                .map(|n| n.middle()),
        }
    }

    /// Whether a point lies in its copper
    fn holds(&self, at: Pt) -> bool {
        if !self.bbox.contains(at) {
            return false;
        }
        let point = Copper {
            points: vec![at],
            radius: 0,
            closed: false,
        };
        match self.body {
            Body::Pour(pour) => pour.area.holds(at),
            _ => nearest(&[point], &self.copper).is_some_and(|n| n.gap <= 0.0),
        }
    }

    /// Where on its centreline a track touches it, when it does
    fn meets(&self, track: &Copper) -> Option<Pt> {
        let near = match self.body {
            Body::Pour(pour) => pour.area.nearest(track, TOUCHING_NM),
            _ => nearest(std::slice::from_ref(track), &self.copper),
        };
        near.filter(|n| n.gap <= TOUCHING_NM).map(|n| n.from)
    }
}

/// A track with the distance along it of each corner of its centreline
struct Line<'l> {
    track: &'l Track,
    copper: Copper,
    along: Vec<f64>,
    bbox: Rect,
}

impl<'l> Line<'l> {
    fn of(track: &'l Track) -> Option<Line<'l>> {
        let copper = Copper::track(track);
        let bbox = copper.bbox()?;
        let mut along = vec![0.0];
        let mut so_far = 0.0;
        for pair in copper.points.windows(2) {
            so_far += super::distance(pair[0], pair[1]);
            along.push(so_far);
        }
        Some(Line {
            track,
            copper,
            along,
            bbox,
        })
    }

    fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.0)
    }

    /// The point so far along the centreline, nm
    fn at(&self, along: f64) -> Pt {
        let points = &self.copper.points;
        let last = points.len() - 1;
        let i = self.along.partition_point(|s| *s < along).clamp(1, last);
        let (a, b) = (points[i - 1], points[i]);
        let piece = self.along[i] - self.along[i - 1];
        let share = if piece > 0.0 {
            ((along - self.along[i - 1]) / piece).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let between = |a: i64, b: i64| a + ((b - a) as f64 * share).round() as i64;
        Pt::new(between(a.x, b.x), between(a.y, b.y))
    }

    /// How far along the centreline the place nearest to `p` is, nm
    fn along(&self, p: Pt) -> f64 {
        let pieces = self.copper.points.windows(2).zip(&self.along);
        let nearest = pieces.map(|(ends, start)| {
            let (a, b) = (ends[0], ends[1]);
            let (dx, dy) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
            let length = dx.hypot(dy);
            let along = if length > 0.0 {
                (((p.x - a.x) as f64 * dx + (p.y - a.y) as f64 * dy) / length).clamp(0.0, length)
            } else {
                0.0
            };
            (super::distance(self.at(start + along), p), start + along)
        });
        nearest
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(0.0, |(_, along)| along)
    }

    /// Where it enters and leaves a node's copper, or where its edge only touches it, nm along it
    fn contacts(&self, place: &Place) -> Vec<f64> {
        let steps = (self.length() / STEP_NM).ceil().clamp(1.0, STEPS_MAX) as u32;
        let samples: Vec<(f64, bool)> = (0..=steps)
            .map(|i| {
                let along = self.length() * f64::from(i) / f64::from(steps);
                (along, place.holds(self.at(along)))
            })
            .collect();
        let held = |i: usize| samples.get(i).is_some_and(|s| s.1);
        let mut out: Vec<f64> = samples
            .iter()
            .enumerate()
            .filter(|(i, s)| s.1 && (*i == 0 || !held(i - 1) || !held(i + 1)))
            .map(|(_, s)| s.0)
            .collect();
        if out.is_empty() {
            out.extend(place.meets(&self.copper).map(|at| self.along(at)));
        }
        out
    }

    /// Where the two tracks meet, nm along each: at the ends that lie in the other one, else where they cross
    fn meets(&self, other: &Line) -> Vec<(f64, f64)> {
        let end_in = |of: &Line, onto: &Line, end: f64| {
            let p = of.at(end);
            let along = onto.along(p);
            let reach = onto.copper.radius as f64 + TOUCHING_NM;
            (super::distance(onto.at(along), p) <= reach).then_some(along)
        };
        let mut out = Vec::new();
        for end in [0.0, self.length()] {
            out.extend(end_in(self, other, end).map(|along| (end, along)));
        }
        for end in [0.0, other.length()] {
            out.extend(end_in(other, self, end).map(|along| (along, end)));
        }
        if out.is_empty() {
            let near = self.copper.nearest(&other.copper);
            let near = near.filter(|n| n.gap <= TOUCHING_NM);
            out.extend(near.map(|n| (self.along(n.from), other.along(n.to))));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::pt_mm;

    fn track(ends: [(f64, f64); 2]) -> Track {
        Track {
            layer: "F.Cu".into(),
            start: pt_mm(ends[0].0, ends[0].1),
            mid: None,
            end: pt_mm(ends[1].0, ends[1].1),
            width: 200_000,
            net_name: None,
        }
    }

    #[test]
    fn places_along_a_track() {
        let level = track([(0.0, 0.0), (10.0, 0.0)]);
        let line = Line::of(&level).unwrap();
        assert_eq!(line.at(4e6), pt_mm(4.0, 0.0));
        assert_eq!(line.at(99e6), pt_mm(10.0, 0.0));
        assert!((line.along(pt_mm(3.0, 5.0)) - 3e6).abs() < 1.0);
        // A branch off the middle, a crossing, and one that stays away
        let branch = track([(5.0, 0.0), (5.0, 4.0)]);
        assert_eq!(line.meets(&Line::of(&branch).unwrap()), [(5e6, 0.0)]);
        let across = track([(2.0, -1.0), (2.0, 1.0)]);
        let met = line.meets(&Line::of(&across).unwrap());
        assert!(met.len() == 1 && (met[0].0 - 2e6).abs() < 1.0, "{met:?}");
        let away = track([(0.0, 1.0), (10.0, 1.0)]);
        assert!(line.meets(&Line::of(&away).unwrap()).is_empty());
    }

    #[test]
    fn where_a_track_enters_and_leaves() {
        let level = track([(0.0, 0.0), (10.0, 0.0)]);
        let via = Via {
            at: pt_mm(4.0, 0.0),
            size: 1_000_000,
            drill: 400_000,
            layers: vec!["F.Cu".into(), "B.Cu".into()],
            kind: "through".into(),
            net_name: None,
        };
        let place = Place::of(Body::Via(&via)).unwrap();
        let met = Line::of(&level).unwrap().contacts(&place);
        assert_eq!(met.len(), 2, "{met:?}");
        assert!((met[0] - 3.5e6).abs() < 2e5 && (met[1] - 4.5e6).abs() < 2e5);
    }
}
