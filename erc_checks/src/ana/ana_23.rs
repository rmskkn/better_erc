//! `ANA-23` Sense path through copper or a high-TCR part, or not from Kelvin points

use super::ana_23_taps::{SensedEnd, SensedShunt, current_pins, sensed_shunts};
use crate::lay::lay_16_copper::{BoardCopper, NetCopper, Node};
use crate::losses::{about, assumed};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::outline::pad_copper;
use erc_analysis::value::format_si;
use erc_model::layout::{Layout, Pad, PadId};
use erc_model::{Provenance, Pt, Subject, Unit, pt_mm};
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};
use std::f64::consts::TAU;

pub struct Ana23;

static META: CheckMeta = CheckMeta {
    id: "ANA-23",
    category: "ANA",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PassiveRoles,
        Need::Layout,
    ],
    overlaps: &["ANA-4"],
    params: &[
        Param {
            name: "share",
            default: 2.0,
            unit: "%",
            doc: "how much of the shunt's value the copper between the shunt and its sense line may add",
            choices: &[],
        },
        Param {
            name: "inner_edge_max",
            default: 10e-3,
            unit: "Ω",
            doc: "below this value the sense lines leave from the inner edges of the shunt's pads",
            choices: &[],
        },
        Param {
            name: "copper",
            default: 35.0,
            unit: "µm",
            doc: "the thickness of the copper on layers whose thickness the board file does not state",
            choices: &[],
        },
    ],
};

/// The resistivity of annealed copper at 20 °C, Ω·m
const RESISTIVITY: f64 = 1.72e-8;

/// From this share of the way from the middle of a pad to its outer edge on, a line leaves at the outer edge
const OUTER_SHARE: f64 = 0.7;

const NM_PER_M: f64 = 1e9;
const NM_PER_UM: f64 = 1_000.0;

/// What is wrong at one end of a shunt
enum Fault {
    /// The sense line starts at copper the current flows through
    Shared {
        /// From the pad to where the line starts, nm
        away: f64,
        /// The copper between, Ω
        ohms: f64,
        at: Pt,
    },
    /// The sense line leaves the pad on the side away from the other pad
    Outer { at: Pt },
}

/// The distance between two points, nm
fn distance(a: Pt, b: Pt) -> f64 {
    ((a.x - b.x) as f64).hypot((a.y - b.y) as f64)
}

/// The corners of a pad's copper
fn corners(pad: &Pad) -> Vec<Pt> {
    pad_copper(pad)
        .into_iter()
        .flatten()
        .map(|[x, y]| pt_mm(x, y))
        .collect()
}

/// The way from every node of a net to the shunt's pad with the least resistance
struct Ways {
    /// By node: the next node towards the pad, and the link to it
    next: Vec<Option<(usize, usize)>>,
    pad: usize,
}

impl Ways {
    fn to(copper: &NetCopper, pad: usize) -> Ways {
        let at = copper.by_node();
        let mut next = vec![None; copper.nodes.len()];
        let mut best = vec![u64::MAX; copper.nodes.len()];
        let mut open = BinaryHeap::from([(Reverse(0_u64), pad)]);
        best[pad] = 0;
        while let Some((Reverse(cost), node)) = open.pop() {
            if cost > best[node] {
                continue;
            }
            for i in &at[node] {
                let link = &copper.links[*i];
                // Thousandths of a square of copper; a step onto other copper costs little, so that the shortest
                // chain wins
                let squares = link
                    .run
                    .map_or(0.0, |r| r.length / r.track.width.max(1) as f64);
                let there = cost + 1 + (squares * 1e3).round() as u64;
                let far = link.far(node);
                if there < best[far] {
                    best[far] = there;
                    next[far] = Some((node, *i));
                    open.push((Reverse(there), far));
                }
            }
        }
        Ways { next, pad }
    }

    fn reaches(&self, node: usize) -> bool {
        node == self.pad || self.next[node].is_some()
    }

    /// The nodes from `node` to the pad, both included
    fn back(&self, node: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(Some(node), |n| self.next[*n].map(|(next, _)| next))
    }
}

/// What the copper of a board does to a measurement
struct Board<'c, 'l> {
    layout: &'l Layout,
    copper: &'c BoardCopper<'l>,
    /// The thickness of layers that state none, nm
    thickness: f64,
    /// Ω
    inner_edge_max: f64,
    share: f64,
}

impl Board<'_, '_> {
    /// The resistance of a square of a layer's copper, Ω
    fn square(&self, layer: &str) -> f64 {
        let stated = self.copper.thickness(layer);
        RESISTIVITY * NM_PER_M / stated.map_or(self.thickness, |t| t as f64)
    }

    /// The fault with the largest effect at one end of a shunt. `None` too where the net is not routed or a zone of it
    /// was never filled.
    fn fault(&self, cx: &Ctx, shunt: &SensedShunt, end: &SensedEnd, other: &Pad) -> Option<Fault> {
        let copper = self.copper.net(end.net).filter(|c| c.filled)?;
        let [pad] = copper.of_pin(cx, end.pin)[..] else {
            return None;
        };
        let Node::Pad(id) = copper.nodes[pad] else {
            return None;
        };
        let ways = Ways::to(&copper, pad);
        // The copper on the ways from the shunt to everything that takes or gives current
        let mut carrying = BTreeSet::new();
        let current = current_pins(cx, end.net);
        for pin in current
            .into_iter()
            .filter(|p| *p != end.pin && !end.taps.contains(p))
        {
            for node in copper.of_pin(cx, pin) {
                if ways.reaches(node) {
                    carrying.extend(ways.back(node));
                }
            }
        }
        carrying.remove(&pad);
        if carrying.is_empty() {
            return None;
        }
        let mut worst: Option<Fault> = None;
        for tap in &end.taps {
            for node in copper.of_pin(cx, *tap) {
                if !ways.reaches(node) {
                    continue;
                }
                let found = self
                    .shared(&copper, &ways, &carrying, node, self.layout.pad(id))
                    .filter(|f| matches!(f, Fault::Shared { ohms, .. } if *ohms > self.share * shunt.ohms))
                    .or_else(|| {
                        let low = shunt.ohms < self.inner_edge_max;
                        low.then(|| outer(&copper, &ways, &carrying, node, self.layout.pad(id), other))
                            .flatten()
                    });
                if worse(found.as_ref(), worst.as_ref()) {
                    worst = found;
                }
            }
        }
        worst
    }

    /// The copper that carries the current between the shunt's pad and the place where the line to `tap` starts
    fn shared(
        &self,
        copper: &NetCopper,
        ways: &Ways,
        carrying: &BTreeSet<usize>,
        tap: usize,
        pad: &Pad,
    ) -> Option<Fault> {
        let mut at = match copper.nodes[tap] {
            Node::Pad(id) => self.layout.pad(id).at,
            _ => return None,
        };
        let mut start = None;
        let mut ohms = 0.0;
        let mut node = tap;
        while let Some((next, link)) = ways.next[node] {
            let link = &copper.links[link];
            if carrying.contains(&node) {
                start = start.or(Some(at));
                if let Some(run) = link.run {
                    let squares = run.length / run.track.width.max(1) as f64;
                    ohms += self.square(&run.track.layer) * squares;
                }
                if copper.nodes[node] == Node::Pour {
                    let (reach, across) = if next == ways.pad {
                        (pad_radius(pad), pad_gap(pad, at))
                    } else {
                        let near = link
                            .run
                            .map_or(pad.size.x.min(pad.size.y), |r| r.track.width);
                        (near as f64 / 2.0, distance(at, link.place(node)))
                    };
                    ohms += self.spread(reach, across);
                }
            }
            at = link.place(next);
            node = next;
        }
        let at = start?;
        Some(Fault::Shared {
            away: pad_gap(pad, at),
            ohms,
            at,
        })
    }

    /// The least that a wide pour has between a contact of `radius` and a place `across` from its edge, Ω: the current
    /// spreads out evenly to all sides
    fn spread(&self, radius: f64, across: f64) -> f64 {
        self.square("F.Cu") / TAU * (1.0 + across / radius.max(1.0)).ln()
    }
}

/// Whether a fault says more about the measurement than another
fn worse(new: Option<&Fault>, old: Option<&Fault>) -> bool {
    let rank = |fault: Option<&Fault>| match fault {
        None => -2.0,
        Some(Fault::Outer { .. }) => -1.0,
        Some(Fault::Shared { ohms, .. }) => *ohms,
    };
    rank(new) > rank(old)
}

/// Half the smaller side of a pad, nm
fn pad_radius(pad: &Pad) -> f64 {
    pad.size.x.min(pad.size.y) as f64 / 2.0
}

/// How far a point is from a pad's copper, nm
fn pad_gap(pad: &Pad, at: Pt) -> f64 {
    let corners = corners(pad);
    let next = corners.iter().cycle().skip(1);
    let inside = corners
        .iter()
        .zip(next.clone())
        .filter(|(a, b)| {
            (a.y > at.y) != (b.y > at.y) && {
                let along = (at.y - a.y) as f64 / (b.y - a.y) as f64;
                (at.x as f64) < a.x as f64 + along * (b.x - a.x) as f64
            }
        })
        .count()
        % 2
        == 1;
    if inside {
        return 0.0;
    }
    corners
        .iter()
        .zip(next)
        .map(|(a, b)| draw_check::Segment::new(*a, *b).distance_to(at))
        .fold(f64::INFINITY, f64::min)
}

/// A line of its own from the shunt's pad that leaves on the side away from the `other` pad
fn outer(
    copper: &NetCopper,
    ways: &Ways,
    carrying: &BTreeSet<usize>,
    tap: usize,
    pad: &Pad,
    other: &Pad,
) -> Option<Fault> {
    if ways.back(tap).any(|n| carrying.contains(&n)) {
        return None;
    }
    // The last piece of track on the way to the pad starts where the line leaves it
    let last = ways
        .back(tap)
        .filter_map(|n| {
            let (next, link) = ways.next[n]?;
            let link = &copper.links[link];
            link.run.map(|_| link.place(next))
        })
        .last()?;
    let towards = |p: Pt| {
        let (dx, dy) = (
            (other.at.x - pad.at.x) as f64,
            (other.at.y - pad.at.y) as f64,
        );
        ((p.x - pad.at.x) as f64 * dx + (p.y - pad.at.y) as f64 * dy) / dx.hypot(dy).max(1.0)
    };
    let edge = corners(pad).into_iter().map(towards).fold(0.0, f64::min);
    (edge < 0.0 && towards(last) < OUTER_SHARE * edge).then_some(Fault::Outer { at: last })
}

/// The pad of a shunt's pin; `None` when it has none or several
fn pad_of<'l>(cx: &Ctx, layout: &'l Layout, end: &SensedEnd) -> Option<&'l Pad> {
    let pin = cx.board().pin(end.pin);
    let mut pads = layout.pads.iter().enumerate().filter(|(_, p)| {
        p.number == pin.number && layout.footprint(p.footprint).part == Some(pin.part)
    });
    match (pads.next(), pads.next()) {
        (Some((i, _)), None) => Some(layout.pad(PadId::from_index(i))),
        _ => None,
    }
}

fn judge(cx: &Ctx, board: &Board, shunt: &SensedShunt) -> Option<Finding> {
    let b = cx.board();
    let u = cx.units();
    let len = |nm: f64| u.len((nm / 1e4).round() as i64 * 10_000);
    let name = &b.part(shunt.part).designator;
    let source = Provenance::Board {
        file: board.layout.file.clone(),
    };
    let mut said = Vec::new();
    let mut only_outer = true;
    let mut f = cx
        .finding(&META)
        .part(shunt.part)
        .related_parts(shunt.readers.iter().copied());
    let pads = [
        pad_of(cx, board.layout, &shunt.ends[0]),
        pad_of(cx, board.layout, &shunt.ends[1]),
    ];
    for (i, end) in shunt.ends.iter().enumerate() {
        let number = &b.pin(end.pin).number;
        let net = &b.net(end.net).name;
        if !end.in_path.is_empty() {
            only_outer = false;
            let between = designators(cx, end.in_path.iter().copied());
            said.push(format!(
                "{between} at pad {number} carries the current too, between the shunt and the input"
            ));
            f = f
                .related_parts(end.in_path.iter().copied())
                .input(format!("in the path at pad {number}"), between);
        }
        let Some(other) = pads[1 - i] else { continue };
        match board.fault(cx, shunt, end, other) {
            Some(Fault::Shared { away, ohms, at }) => {
                only_outer = false;
                let share = 100.0 * ohms / shunt.ohms;
                said.push(format!(
                    "the line from pad {number} starts {} away from it on {net}, where the current flows: at least {} of copper is measured too, {share:.0} % of the shunt",
                    len(away),
                    about(ohms, Unit::Ohm),
                ));
                f = f
                    .related_nets([end.net])
                    .covers([
                        Subject::Part(cx.board_id, shunt.part),
                        Subject::Net(cx.board_id, end.net),
                    ])
                    .fact(
                        format!("start of the line at pad {number}"),
                        u.xy(at.x, at.y),
                        source.clone(),
                    )
                    .input(format!("copper at pad {number}"), format!("{ohms:.2e}"));
            }
            Some(Fault::Outer { at }) => {
                said.push(format!(
                    "the line from pad {number} leaves at its outer edge, so the current through the pad is measured too"
                ));
                f = f.fact(
                    format!("start of the line at pad {number}"),
                    u.xy(at.x, at.y),
                    source.clone(),
                );
            }
            None => {}
        }
    }
    if said.is_empty() {
        return None;
    }
    if only_outer {
        f = f.severity(Severity::Suggestion);
    } else {
        f = f.fact(
            "share",
            format!("{} %", 100.0 * board.share),
            cx.param_source(&META, "share"),
        );
    }
    if board.copper.thickness("F.Cu").is_none() {
        f = f.fact(
            "copper thickness",
            format!("{} µm", board.thickness / NM_PER_UM),
            assumed(cx, &META, "copper"),
        );
    }
    let value = format_si(shunt.ohms, Unit::Ohm);
    let readers = designators(cx, shunt.readers.iter().copied());
    Some(
        f.message(format!(
            "{readers} does not measure right across the {value} shunt {name}: {}",
            said.join("; ")
        ))
        .input("value", shunt.ohms)
        .fix("sense lines of their own from the inner edges of the shunt's pads, or from the sense pads of a shunt with four terminals, with nothing in them that carries the current")
        .build(),
    )
}

impl Check for Ana23 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each shunt with two pads that an IC measures across: a ferrite, fuse, coil or small resistor before the input
    /// that carries the current too; a sense line that starts at copper between the shunt and what the current comes
    /// from or goes to, when that copper adds more than `share` to the shunt; and, below `inner_edge_max`, a line that
    /// leaves a pad on the side away from the other pad
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let shunts = sensed_shunts(cx);
        if shunts.is_empty() {
            return Vec::new();
        }
        let copper = BoardCopper::of(layout);
        let board = Board {
            layout,
            copper: &copper,
            thickness: (cx.param(&META, "copper") * NM_PER_UM).max(1.0),
            inner_edge_max: cx.param(&META, "inner_edge_max"),
            share: cx.param(&META, "share") / 100.0,
        };
        shunts.iter().filter_map(|s| judge(cx, &board, s)).collect()
    }
}

inventory::submit!(Registered(&Ana23));

#[cfg(test)]
mod tests {
    // R1 5 mΩ: the line to U1.IN+ starts at the wide track 4 mm from its pad. R2 5 mΩ: a line leaves pad 1 at its outer
    // edge. R3 5 mΩ: FB1 between pad 2 and U3.IN- feeds J3 too. Right: R4 5 mΩ with both lines from the inner edges, R5
    // 100 mΩ wired like R1
    #[test]
    fn copper_in_the_measurement() {
        let found = crate::testing::fingerprints(&super::Ana23, "ana-23_kelvin_lines");
        assert_eq!(
            found,
            ["ANA-23:part R1", "ANA-23:part R2", "ANA-23:part R3"],
            "{found:?}"
        );
    }
}
