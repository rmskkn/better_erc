//! `LAY-10` Large pads (exposed pads, screw pads, big THT) with a full paste aperture

use super::{NM_PER_MM, SIDES, on_layer};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::package::{inside, peg_name};
use erc_model::layout::{Footprint, Layout, Pad, PadId, Side};
use erc_model::paste::{PasteDefaults, paste_margin};
use erc_model::{PartClass, PartId, Provenance, Subject};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_4;

pub struct Lay10;

static META: CheckMeta = CheckMeta {
    id: "LAY-10",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Layout],
    overlaps: &[],
    params: &[
        Param {
            name: "area",
            default: 4.0,
            unit: "mm²",
            doc: "pad area from which a pad counts as large",
            choices: &[],
        },
        Param {
            name: "coverage",
            default: 0.8,
            unit: "",
            doc: "share of the pad one paste opening may cover",
            choices: &[],
        },
    ],
};

fn mm(nm: i64) -> f64 {
    nm as f64 / NM_PER_MM
}

/// The area of a pad shape `w` by `h` mm; the corners of a rounded or chamfered rectangle are not taken off
fn area(shape: &str, w: f64, h: f64) -> f64 {
    let (w, h) = (w.max(0.0), h.max(0.0));
    let round = w.min(h).powi(2);
    match shape {
        "circle" | "oval" => w * h - round + round * FRAC_PI_4,
        _ => w * h,
    }
}

/// The share of a pad's copper its one paste opening covers on a side: the pad's own opening, else the only
/// paste-only pad inside it. `None` without paste, with several openings (a window pane), or where a custom shape
/// leaves the area unknown.
fn single_opening(layout: &Layout, f: &Footprint, pad: &Pad, side: Side) -> Option<f64> {
    let copper = area(&pad.shape, mm(pad.size.x), mm(pad.size.y));
    if on_layer(pad, side, "Paste") {
        let board = PasteDefaults::of_setup(&layout.setup);
        let [x, y] = paste_margin(pad, &f.settings, board);
        let (w, h) = (mm(pad.size.x) + 2.0 * x, mm(pad.size.y) + 2.0 * y);
        return Some(area(&pad.shape, w, h) / copper);
    }
    let openings: Vec<&Pad> = f
        .pads
        .iter()
        .map(|id| layout.pad(*id))
        .filter(|p| {
            on_layer(p, side, "Paste")
                && !SIDES.iter().any(|s| on_layer(p, *s, "Cu"))
                && inside(pad, p.at)
        })
        .collect();
    match openings.as_slice() {
        [one] if one.shape != "custom" && pad.shape != "custom" => {
            Some(area(&one.shape, mm(one.size.x), mm(one.size.y)) / copper)
        }
        _ => None,
    }
}

/// Whether the footprint has two pads of one size: the solder pulls both ends of a chip part or diode alike, and
/// full openings are the norm
fn two_equal_terminals(layout: &Layout, f: &Footprint) -> bool {
    let copper: Vec<&Pad> = f
        .pads
        .iter()
        .map(|id| layout.pad(*id))
        .filter(|p| SIDES.iter().any(|s| on_layer(p, *s, "Cu")))
        .collect();
    matches!(copper.as_slice(), [a, b] if a.number != b.number && a.size == b.size)
}

/// Whether another pad of the footprint has the same size and a different number: the long contacts of an SMD connector
/// or button, which leads press into the solder
fn has_twin(layout: &Layout, f: &Footprint, pad: &Pad) -> bool {
    !pad.number.is_empty()
        && f.pads.iter().map(|id| layout.pad(*id)).any(|p| {
            !p.number.is_empty()
                && p.number != pad.number
                && p.shape == pad.shape
                && p.size == pad.size
        })
}

/// The footprints of one library name with the same large pads
#[derive(Default)]
struct Group {
    parts: Vec<PartId>,
    /// The first large pad of each footprint that belongs to no schematic part (a screw pad on the board only)
    loose: Vec<PadId>,
}

impl Check for Lay10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each library footprint with a copper pad of at least `area` whose one paste opening covers more than
    /// `coverage` of it, over all its placements. Two-terminal parts with equal pads and connectors' mounting and
    /// shield tabs (`MP`, `MP1`, `SH1`) are left out, and so are the equal contacts of a connector or a switch.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref() else {
            return Vec::new();
        };
        let (large, most) = (cx.param(&META, "area"), cx.param(&META, "coverage"));
        let mut groups: BTreeMap<(String, BTreeSet<String>), Group> = BTreeMap::new();
        for f in &layout.footprints {
            if f.part.is_some_and(|p| !cx.fitted(p)) || two_equal_terminals(layout, f) {
                continue;
            }
            let class = f.part.map(|p| cx.classes().get(p));
            let connector = class.is_some_and(PartClass::is_connector);
            let contacts = connector || matches!(class, Some(PartClass::Switch { .. }));
            let mut found = BTreeSet::new();
            let mut first = None;
            for id in &f.pads {
                let pad = layout.pad(*id);
                let size = area(&pad.shape, mm(pad.size.x), mm(pad.size.y));
                if size < large || (contacts && (peg_name(&pad.number) || has_twin(layout, f, pad)))
                {
                    continue;
                }
                let share = SIDES
                    .into_iter()
                    .filter(|side| on_layer(pad, *side, "Cu"))
                    .filter_map(|side| single_opening(layout, f, pad, side))
                    .fold(0.0, f64::max);
                if share <= most {
                    continue;
                }
                let name = if pad.number.is_empty() {
                    "an unnumbered pad".to_owned()
                } else {
                    format!("pad {}", pad.number)
                };
                found.insert(format!("{:.0} % of {name} ({size:.1} mm²)", share * 100.0));
                first.get_or_insert(*id);
            }
            let Some(first) = first else {
                continue;
            };
            let group = groups.entry((f.lib_id.clone(), found)).or_default();
            match f.part {
                Some(p) => group.parts.push(p),
                None => group.loose.push(first),
            }
        }
        groups
            .into_iter()
            .map(|((lib_id, found), g)| {
                let found: Vec<String> = found.into_iter().collect();
                let covered = and_list(&found);
                let placed = if g.parts.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", designators(cx, g.parts.iter().copied()))
                };
                let mut finding = cx.finding(&META).parts(g.parts);
                if !g.loose.is_empty() {
                    // Board-only footprints often share a designator: the library name tells their findings apart
                    finding = finding.key(format!("{lib_id} {covered}"));
                }
                for pad in g.loose {
                    finding = finding.subject(Subject::Pad(cx.board_id, pad));
                }
                finding
                    .message(format!(
                        "{lib_id}{placed}: one paste opening covers {covered}"
                    ))
                    .fact(
                        "paste",
                        covered,
                        Provenance::Board {
                            file: layout.file.clone(),
                        },
                    )
                    .fact(
                        "coverage",
                        format!("at most {:.0} %", most * 100.0),
                        cx.param_source(&META, "coverage"),
                    )
                    .fix(
                        "split the opening into window panes over 50 to 70 % of the pad, or as the part's \
                         datasheet says",
                    )
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Lay10));

#[cfg(test)]
mod tests {
    use super::area;

    // U1, U5: QFN with full paste on the exposed pad. U2: four panes (right). U3: the pad's paste ratio takes it to
    // half (right). U4: one paste-only opening over most of the pad. H1: a screw pad with full paste; H9: another,
    // on the board only. D1: a diode with two equal large pads (right). J1: a connector's mounting tabs `MP`
    // (right); J2: numbered tabs `MP1`, `MP2` and `SH1` (right). J3, SW1: long equal contacts (right); J4: one large
    // contact plate on its own.
    #[test]
    fn full_paste_openings() {
        let found = crate::testing::fingerprints(&super::Lay10, "lay-10_large_pad_paste");
        assert_eq!(
            found,
            [
                "LAY-10:pad H9.1",
                "LAY-10:part H1",
                "LAY-10:part J4",
                "LAY-10:part U1|part U5",
                "LAY-10:part U4"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn areas() {
        assert!((area("rect", 2.0, 3.0) - 6.0).abs() < 1e-9);
        assert!((area("circle", 2.0, 2.0) - std::f64::consts::PI).abs() < 1e-9);
        assert!((area("oval", 2.0, 3.0) - (2.0 + std::f64::consts::PI)).abs() < 1e-9);
        assert!(area("rect", -1.0, 3.0).abs() < 1e-9);
    }
}
