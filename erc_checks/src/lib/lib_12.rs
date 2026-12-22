//! `LIB-12` Footprint without a courtyard

use super::lib_28::has_body;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::layout::{Footprint, Geom, Pt, mm_to_nm};
use erc_model::{PartId, Provenance, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lib12;

const GAP_MAX: Param = Param {
    name: "gap_max",
    default: 0.02,
    unit: "mm",
    doc: "the largest gap between two ends of a courtyard outline that still counts as joined",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "LIB-12",
    category: "LIB",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Layout],
    overlaps: &["LAY-3"],
    params: &[GAP_MAX],
};

const COURTYARD_LAYERS: [&str; 2] = ["F.CrtYd", "B.CrtYd"];

/// What is wrong with a footprint's courtyard
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Verdict {
    /// Nothing on either courtyard layer
    Missing,
    /// This layer's outline has a loose end
    Open(&'static str),
}

/// Whether `a` and `b` are at most `gap_max` nanometres apart
fn near(a: Pt, b: Pt, gap_max: i64) -> bool {
    ((a.x - b.x) as f64).hypot((a.y - b.y) as f64) <= gap_max as f64
}

/// Whether every end of the lines, arcs and curves meets an end of another one; rectangles, circles and polygons
/// are closed by themselves
fn closed(shapes: &[&Geom], gap_max: i64) -> bool {
    let ends: Vec<(Pt, Pt)> = shapes
        .iter()
        .filter_map(|g| match g {
            Geom::Line(a, b) => Some((*a, *b)),
            Geom::Arc { start, end, .. } => Some((*start, *end)),
            Geom::Bezier([a, _, _, b]) => Some((*a, *b)),
            Geom::Rect(..) | Geom::Circle { .. } | Geom::Poly(_) => None,
        })
        .filter(|(a, b)| !near(*a, *b, gap_max))
        .collect();
    let meets = |own: usize, p: Pt| {
        ends.iter()
            .enumerate()
            .any(|(k, (a, b))| k != own && (near(p, *a, gap_max) || near(p, *b, gap_max)))
    };
    ends.iter()
        .enumerate()
        .all(|(i, (a, b))| meets(i, *a) && meets(i, *b))
}

/// What is wrong with the courtyard of `f`, `None` when it has one and it is closed
fn judge(f: &Footprint, gap_max: i64) -> Option<Verdict> {
    let mut drawn = false;
    for layer in COURTYARD_LAYERS {
        let shapes: Vec<&Geom> = f
            .graphics
            .iter()
            .filter(|s| s.layer == layer)
            .map(|s| &s.geom)
            .collect();
        if shapes.is_empty() {
            continue;
        }
        drawn = true;
        if !closed(&shapes, gap_max) {
            return Some(Verdict::Open(layer));
        }
    }
    (!drawn).then_some(Verdict::Missing)
}

impl Check for Lib12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each library footprint placed for a part with nothing on the courtyard layers, or an outline with a loose
    /// end: one finding per footprint name over all its parts. Left alone: a footprint that says it needs none
    /// (`allow_missing_courtyard`), one without pads (a logo) and one nothing is mounted on ([`has_body`]).
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref() else {
            return Vec::new();
        };
        let gap_max = mm_to_nm(cx.param(&META, GAP_MAX.name));
        let components: BTreeSet<PartId> = cx.components().collect();
        let mut groups: BTreeMap<(&str, Verdict), Vec<PartId>> = BTreeMap::new();
        for f in &layout.footprints {
            let Some(p) = f.part.filter(|p| components.contains(p)) else {
                continue;
            };
            if f.attrs.allow_missing_courtyard || f.pads.is_empty() || !has_body(cx, layout, p, f) {
                continue;
            }
            if let Some(verdict) = judge(f, gap_max) {
                groups
                    .entry((f.lib_id.as_str(), verdict))
                    .or_default()
                    .push(p);
            }
        }
        groups
            .into_iter()
            .map(|((lib_id, verdict), mut parts)| {
                parts.sort_by(|x, y| natural_cmp(&b.part(*x).designator, &b.part(*y).designator));
                parts.dedup();
                let refs: Vec<&str> = parts
                    .iter()
                    .map(|p| b.part(*p).designator.as_str())
                    .collect();
                let refs = refs.join(", ");
                let (state, message, fix) = match verdict {
                    Verdict::Missing => (
                        "missing",
                        format!(
                            "{lib_id} ({refs}): no courtyard, so DRC never reports a part placed over it"
                        ),
                        "draw a closed courtyard around body and pads in the library (0.25 mm margin by default) \
                         and update the board from the library",
                    ),
                    Verdict::Open(layer) => (
                        "open",
                        format!(
                            "{lib_id} ({refs}): the courtyard on {layer} is not closed, so DRC cannot use it"
                        ),
                        "join the ends of the courtyard outline in the library and update the board from the \
                         library",
                    ),
                };
                cx.finding(&META)
                    .parts(parts)
                    .message(message)
                    .fact(
                        "courtyard",
                        state,
                        Provenance::Board {
                            file: layout.file.clone(),
                        },
                    )
                    .input("footprint", lib_id)
                    .input("courtyard", state)
                    .fix(fix)
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Lib12));

#[cfg(test)]
mod tests {
    use super::closed;
    use erc_model::layout::{Geom, pt_mm};

    // J1: nothing on the courtyard layers. J2: a rectangle (right). J3: three sides of a rectangle. J4: no
    // courtyard, and the footprint allows it. J5: four lines, two ends 0.01 mm apart (right). J6: two lines and two
    // arcs on the back (right). E1: a copper spark gap left out of the BOM (right). NT1: a net tie (right).
    #[test]
    fn courtyards() {
        assert_eq!(
            crate::testing::fingerprints(&super::Lib12, "lib-12_missing_courtyard"),
            ["LIB-12:part J1", "LIB-12:part J3"]
        );
    }

    #[test]
    fn outlines() {
        let line = |a: (f64, f64), b: (f64, f64)| Geom::Line(pt_mm(a.0, a.1), pt_mm(b.0, b.1));
        let (a, b, c) = (
            line((0.0, 0.0), (1.0, 0.0)),
            line((1.0, 0.0), (1.0, 1.0)),
            line((1.0, 1.01), (0.0, 0.0)),
        );
        assert!(closed(&[&a, &b, &c], 20_000));
        assert!(!closed(&[&a, &b, &c], 5_000), "a gap of 0.01 mm");
        assert!(!closed(&[&a, &b], 20_000));
        let circle = Geom::Circle {
            center: pt_mm(0.0, 0.0),
            radius: 1_000_000,
        };
        assert!(closed(&[&circle], 20_000));
    }
}
