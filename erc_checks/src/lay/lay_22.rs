//! `LAY-22` Copper or parts too close to the board edge or a V-score line

use super::copper::{Copper, bbox, measured_copper, nearest};
use super::lay_6_marks::polyline;
use super::{NM_PER_MM, distance};
use crate::meta::*;
use crate::text::first_of;
use crate::{Ctx, Finding};
use erc_model::layout::{Footprint, Geom, Layout, Shape};
use erc_model::{PartClass, PartId, Provenance, Subject};
use std::collections::BTreeMap;

pub struct Lay22;

static META: CheckMeta = CheckMeta {
    id: "LAY-22",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Layout],
    overlaps: &[],
    params: &[
        Param {
            name: "copper",
            default: 0.5,
            unit: "mm",
            doc: "least distance from tracks, vias and pads to the board edge or a V-score line",
            choices: &[],
        },
        Param {
            name: "parts",
            default: 3.0,
            unit: "mm",
            doc: "least distance from the pads of a part to a V-score line, where the board bends when it is broken \
                  out",
            choices: &[],
        },
        Param {
            name: "edge",
            default: 0.0,
            unit: "",
            doc: "how the board outline is cut: routed, or scored, which makes every edge a V-score line",
            choices: &["routed", "scored"],
        },
    ],
};

/// A shortfall the message would not show, nm: a distance written as the limit is not below it
const ROUNDING_NM: f64 = 1_000.0;

/// How far a text `V-CUT` may stand from an end of the line it names, nm
const LABEL_REACH_NM: f64 = 10e6;

/// The most nets or parts a message names, the nearest first
const NAMED_MAX: usize = 6;

/// Whether a text or layer name says V-score: `V-CUT`, `V_score`, `VCUT line`
fn says_score(text: &str) -> bool {
    let letters: String = text
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase();
    ["vcut", "vscore", "vgroove"]
        .iter()
        .any(|w| letters.starts_with(w))
}

/// The line a shape is drawn along
fn line(shape: &Shape) -> Copper {
    Copper {
        points: polyline(&shape.geom),
        radius: 0,
        closed: false,
    }
}

/// Whether a drawn line is a V-score line: on a layer the board names so, or with a text that says so on its layer
/// near one of its ends
fn is_score(layout: &Layout, shape: &Shape) -> bool {
    let Geom::Line(a, b) = shape.geom else {
        return false;
    };
    let named = layout
        .layers
        .iter()
        .any(|l| l.name == shape.layer && l.user_name.as_deref().is_some_and(says_score));
    let labelled = || {
        layout.texts.iter().any(|t| {
            !t.hidden
                && t.layer == shape.layer
                && says_score(&t.text)
                && distance(t.at, a).min(distance(t.at, b)) <= LABEL_REACH_NM
        })
    };
    shape.layer != "Edge.Cuts" && !shape.layer.ends_with(".Cu") && (named || labelled())
}

/// Where the board is cut
struct Cuts {
    /// The outline and the V-score lines
    all: Vec<Copper>,
    scores: Vec<Copper>,
}

impl Cuts {
    fn of(cx: &Ctx, layout: &Layout) -> Cuts {
        let mut scores: Vec<Copper> = layout
            .graphics
            .iter()
            .filter(|s| is_score(layout, s))
            .map(line)
            .collect();
        let mut all: Vec<Copper> = layout.outline().map(line).collect();
        if cx.choice(&META, "edge") == "scored" {
            scores.extend(all.iter().cloned());
        }
        all.extend(scores.iter().cloned());
        Cuts { all, scores }
    }
}

/// The cuts a footprint does not bring itself: its pads stand at its own cutout as its maker drew them
fn from_others(cuts: &[Copper], f: &Footprint) -> Vec<Copper> {
    let own: Vec<Copper> = f
        .graphics
        .iter()
        .filter(|s| s.layer == "Edge.Cuts")
        .map(line)
        .collect();
    cuts.iter().filter(|c| !own.contains(c)).cloned().collect()
}

/// The distance from copper to the nearest of the cuts, nm, when it is less than `limit`
fn short_of(copper: &[Copper], cuts: &[Copper], limit: f64) -> Option<f64> {
    let around = bbox(copper)?.grown(limit.ceil() as i64);
    cuts.iter()
        .filter(|c| c.bbox().is_some_and(|b| b.touches(around)))
        .filter_map(|c| nearest(copper, std::slice::from_ref(c)))
        .map(|n| n.gap.max(0.0))
        .min_by(f64::total_cmp)
        .filter(|gap| *gap < limit - ROUNDING_NM)
}

/// The copper of each soldered pad of a footprint; a castellated pad belongs on the edge
fn soldered<'l>(layout: &'l Layout, f: &'l Footprint) -> impl Iterator<Item = Vec<Copper>> {
    f.pads
        .iter()
        .map(|id| layout.pad(*id))
        .filter(|p| {
            p.kind != "np_thru_hole"
                && p.property.as_deref() != Some("pad_prop_castellated")
                && p.layers.iter().any(|l| l.ends_with(".Cu"))
        })
        .filter_map(measured_copper)
}

/// The fitted parts whose place is free, with their footprints: connectors belong at an edge, a mounting hole where
/// the screw is, and what is kept out of the BOM is drawn copper
fn placed<'l>(cx: &Ctx, layout: &'l Layout) -> Vec<(PartId, &'l Footprint)> {
    let b = cx.board();
    layout
        .footprints
        .iter()
        .filter(|f| !f.attrs.board_only && !f.attrs.exclude_from_bom)
        .filter_map(|f| Some((f.part?, f)))
        .filter(|(p, _)| {
            let class = cx.classes().get(*p);
            b.is_component(*p)
                && cx.fitted(*p)
                && !class.is_connector()
                && !class.is_mechanical()
                && class != PartClass::TestPoint
        })
        .collect()
}

/// The nearest of what a name stands for
fn note<K: Ord>(found: &mut BTreeMap<K, f64>, key: K, gap: f64) {
    let least = found.entry(key).or_insert(gap);
    *least = least.min(gap);
}

/// The keys, the nearest first
fn by_distance<K: Ord + Copy>(found: &BTreeMap<K, f64>) -> Vec<(K, f64)> {
    let mut sorted: Vec<(K, f64)> = found.iter().map(|(k, gap)| (*k, *gap)).collect();
    sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
    sorted
}

/// `D4 (0.3 mm)`
fn named(cx: &Ctx, name: &str, gap: f64) -> String {
    format!("{name} ({})", cx.units().len(tidy(gap)))
}

/// A distance rounded to a hundredth of a millimetre
fn tidy(gap: f64) -> i64 {
    const HUNDREDTH_NM: f64 = 10_000.0;
    ((gap / HUNDREDTH_NM).round() * HUNDREDTH_NM) as i64
}

/// Copper below the limit, one finding for the board: the cause is one design rule. A pad over the edge is made to
/// be there (an edge contact) and is left out.
fn copper(cx: &Ctx, layout: &Layout, cuts: &Cuts) -> Option<Finding> {
    let b = cx.board();
    let limit = cx.param(&META, "copper") * NM_PER_MM;
    let mut nets: BTreeMap<&str, f64> = BTreeMap::new();
    let mut parts: BTreeMap<PartId, f64> = BTreeMap::new();
    let tracks = layout
        .tracks
        .iter()
        .map(|t| (t.net_name.as_deref(), Copper::track(t)));
    let vias = layout
        .vias
        .iter()
        .map(|v| (v.net_name.as_deref(), Copper::via(v)));
    for (net, piece) in tracks.chain(vias) {
        if let Some(gap) = short_of(std::slice::from_ref(&piece), &cuts.all, limit) {
            note(&mut nets, net.unwrap_or("no net"), gap);
        }
    }
    for (part, f) in placed(cx, layout) {
        let around = from_others(&cuts.all, f);
        for pieces in soldered(layout, f) {
            if let Some(gap) = short_of(&pieces, &around, limit).filter(|gap| *gap > 0.0) {
                note(&mut parts, part, gap);
            }
        }
    }
    let nets = by_distance(&nets);
    let parts = by_distance(&parts);
    if nets.is_empty() && parts.is_empty() {
        return None;
    }
    let net_names: Vec<String> = nets.iter().map(|(n, gap)| named(cx, n, *gap)).collect();
    let part_names: Vec<String> = parts
        .iter()
        .map(|(p, gap)| named(cx, &b.part(*p).designator, *gap))
        .collect();
    let mut said = Vec::new();
    if !net_names.is_empty() {
        said.push(format!(
            "tracks or vias of {}",
            first_of(&net_names, NAMED_MAX)
        ));
    }
    if !part_names.is_empty() {
        said.push(format!("pads of {}", first_of(&part_names, NAMED_MAX)));
    }
    let said = said.join("; ");
    let limit = cx.units().len(limit.round() as i64);
    Some(
        cx.finding(&META)
            .subject(Subject::Board(cx.board_id))
            .related_nets(nets.iter().filter_map(|(n, _)| b.net_by_name(n)))
            .related_parts(parts.iter().map(|(p, _)| *p))
            .key("copper")
            .message(format!(
                "copper closer than {limit} to where the board is cut: {said}"
            ))
            .fact(
                "copper",
                &said,
                Provenance::Board {
                    file: layout.file.clone(),
                },
            )
            .fact("limit", &limit, cx.param_source(&META, "copper"))
            .input("copper", format!("{}; {}", net_names.join(", "), part_names.join(", ")))
            .input("limit", &limit)
            .fix(
                "move the copper back, and set the board edge clearance in the design rules so that zones keep it \
                 too",
            )
            .build(),
    )
}

/// The parts beside a V-score line, one finding for all of them
fn parts(cx: &Ctx, layout: &Layout, cuts: &Cuts) -> Option<Finding> {
    let b = cx.board();
    let limit = cx.param(&META, "parts") * NM_PER_MM;
    let mut near: BTreeMap<PartId, f64> = BTreeMap::new();
    for (part, f) in placed(cx, layout) {
        let around = from_others(&cuts.scores, f);
        for pieces in soldered(layout, f) {
            if let Some(gap) = short_of(&pieces, &around, limit) {
                note(&mut near, part, gap);
            }
        }
    }
    let near = by_distance(&near);
    if near.is_empty() {
        return None;
    }
    let names: Vec<String> = near
        .iter()
        .map(|(p, gap)| named(cx, &b.part(*p).designator, *gap))
        .collect();
    let limit = cx.units().len(limit.round() as i64);
    let ceramics = near
        .iter()
        .any(|(p, _)| cx.classes().get(*p) == PartClass::Capacitor { polarized: false });
    let risk = if ceramics {
        "breaking the board out bends it there and can crack ceramic capacitors"
    } else {
        "breaking the board out bends it there"
    };
    Some(
        cx.finding(&META)
            .parts(near.iter().map(|(p, _)| *p))
            .message(format!(
                "closer than {limit} to a V-score line: {}; {risk}",
                first_of(&names, NAMED_MAX)
            ))
            .fact(
                "distance",
                names.join(", "),
                Provenance::Board {
                    file: layout.file.clone(),
                },
            )
            .fact("limit", &limit, cx.param_source(&META, "parts"))
            .input("distance", names.join(", "))
            .input("limit", &limit)
            .fix(
                "move the parts back, turn ceramic capacitors parallel to the line, or separate the boards with \
                 routed tabs there",
            )
            .build(),
    )
}

impl Check for Lay22 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Tracks, vias and the pads of parts closer than `copper` to the board outline or a V-score line, in one
    /// finding, and the parts closer than `parts` to a V-score line in another. A board file without an outline is a
    /// draft and is left alone.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        if layout.outline().next().is_none() {
            return Vec::new();
        }
        let cuts = Cuts::of(cx, layout);
        copper(cx, layout, &cuts)
            .into_iter()
            .chain(parts(cx, layout, &cuts))
            .collect()
    }
}

inventory::submit!(Registered(&Lay22));

#[cfg(test)]
mod tests {
    use super::says_score;
    use crate::testing::{fingerprints, fingerprints_with, with_project};

    const SCHEMATIC: &str = "lay-22_board_edge";

    // A 60 by 40 mm board with a V-score line labelled V-CUT across it. A track of /SIG and a via of /GND 0.3 mm
    // from the edge, R1 0.3 mm from it, C1 1 mm from the line. Right: a track of /SDA at 0.5 mm, J1 (a connector)
    // at the edge, C2 1 mm from the edge and far from the line, C3 beside a line without a label and with a slot of its
    // own footprint 0.4 mm from its pads.
    #[test]
    fn copper_and_parts() {
        let found = fingerprints(&super::Lay22, SCHEMATIC);
        assert_eq!(
            found,
            ["LAY-22:board lay-22_board_edge", "LAY-22:part C1"],
            "{found:?}"
        );
    }

    #[test]
    fn a_scored_outline() {
        let mut opts = with_project(SCHEMATIC);
        opts.config.set_text("LAY-22.edge", "scored").unwrap();
        let found = fingerprints_with(&super::Lay22, SCHEMATIC, &opts);
        assert_eq!(
            found,
            [
                "LAY-22:board lay-22_board_edge",
                "LAY-22:part C1|part C2|part R1"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn score_names() {
        for text in ["V-CUT", "v_score", "VCUT line"] {
            assert!(says_score(text), "{text}");
        }
        for text in ["CUT", "Cmts.User", "no V-cut here"] {
            assert!(!says_score(text), "{text}");
        }
    }
}
