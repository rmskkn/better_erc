//! `LAY-11` Small parts (0402 and under) packed too closely for hand assembly where hand assembly is planned

use super::copper::{Copper, Groups, bbox, measured_copper, nearest};
use super::lay_8;
use super::{NM_PER_MM, on_layer};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use draw_check::Rect;
use erc_analysis::package::{CaseSize, Package};
use erc_model::layout::{Footprint, Layout, Side};
use erc_model::{PartId, Provenance, Subject};
use std::cmp::Reverse;
use std::collections::BTreeMap;

pub struct Lay11;

static META: CheckMeta = CheckMeta {
    id: "LAY-11",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Layout,
        Need::Project("LAY-8.assembly"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "gap",
            default: 0.4,
            unit: "mm",
            doc: "copper to copper between the pads of two small parts, below which an iron or tweezers do not fit \
                  between them",
            choices: &[],
        },
        Param {
            name: "cluster",
            default: 4.0,
            unit: "",
            doc: "small parts packed that closely from which they are reported; the end parts of a pair stay \
                  reachable from outside",
            choices: &[],
        },
    ],
};

/// The rounding of two rotated pad positions, nm: a 0.4 mm gap must not read as 0.399999 mm
const GAP_ROUNDING_NM: f64 = 1_000.0;

/// How many clusters the message names, the largest first
const CLUSTERS_SHOWN: usize = 3;

/// A small part on the board
struct Small {
    part: PartId,
    side: Side,
    copper: Vec<Copper>,
    bbox: Rect,
}

/// Whether a footprint is a chip part of 0402 or under, by its name
fn is_small(f: &Footprint) -> bool {
    Package::from_footprint(&f.lib_id)
        .and_then(|p| CaseSize::parse(p.size?))
        .is_some_and(|size| size <= CaseSize::IMPERIAL_0402)
}

/// The fitted small parts, by their left edge
fn small_parts(cx: &Ctx, layout: &Layout) -> Vec<Small> {
    let mut out: Vec<Small> = lay_8::placed(cx, layout)
        .into_iter()
        .filter(|(_, f)| is_small(f))
        .filter_map(|(part, f)| {
            let copper: Vec<Copper> = f
                .pads
                .iter()
                .map(|id| layout.pad(*id))
                .filter(|p| on_layer(p, f.side, "Cu"))
                .filter_map(measured_copper)
                .flatten()
                .collect();
            Some(Small {
                part,
                side: f.side,
                bbox: bbox(&copper)?,
                copper,
            })
        })
        .collect();
    out.sort_by_key(|s| (s.bbox.min.x, s.part));
    out
}

/// The parts that stand closer than `gap` nm to one another, in clusters of at least `least`, the largest first, and
/// the smallest gap in them
fn clusters(small: &[Small], gap: f64, least: usize) -> (Vec<Vec<PartId>>, f64) {
    let mut groups = Groups::new(small.len());
    let mut close: Vec<(usize, f64)> = Vec::new();
    for (i, a) in small.iter().enumerate() {
        for (j, b) in small.iter().enumerate().skip(i + 1) {
            if (b.bbox.min.x - a.bbox.max.x) as f64 >= gap {
                break;
            }
            if a.side != b.side || a.bbox.separation(b.bbox) as f64 >= gap {
                continue;
            }
            if let Some(near) = nearest(&a.copper, &b.copper)
                && near.gap < gap - GAP_ROUNDING_NM
            {
                groups.join(i, j);
                close.push((i, near.gap));
            }
        }
    }
    let mut members: BTreeMap<usize, Vec<PartId>> = BTreeMap::new();
    for (i, s) in small.iter().enumerate() {
        members.entry(groups.of(i)).or_default().push(s.part);
    }
    members.retain(|_, parts| parts.len() >= least);
    let smallest = close
        .into_iter()
        .filter(|(i, _)| members.contains_key(&groups.of(*i)))
        .map(|(_, gap)| gap)
        .fold(f64::INFINITY, f64::min);
    let mut out: Vec<Vec<PartId>> = members.into_values().collect();
    out.sort_by_key(|parts| (Reverse(parts.len()), parts.iter().min().copied()));
    (out, smallest)
}

impl Check for Lay11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// On a board the project marks as hand assembled (`assembly` of `LAY-8`): the clusters of at least `cluster`
    /// fitted chip parts of 0402 and under on one side, each with its pads closer than `gap` to those of the next.
    /// One finding for the board, as one placement habit makes them all.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        if cx.choice(&lay_8::META, "assembly") != "hand" {
            return Vec::new();
        }
        let u = cx.units();
        let gap = cx.param(&META, "gap") * NM_PER_MM;
        let least = cx.param(&META, "cluster").max(2.0) as usize;
        let (found, smallest) = clusters(&small_parts(cx, layout), gap, least);
        if found.is_empty() {
            return Vec::new();
        }
        let count: usize = found.iter().map(Vec::len).sum();
        let shown = &found[..found.len().min(CLUSTERS_SHOWN)];
        let said: Vec<String> = shown
            .iter()
            .map(|parts| designators(cx, parts.iter().copied()))
            .collect();
        let more = match found.len() - shown.len() {
            0 => String::new(),
            1 => "; and one more cluster".to_owned(),
            n => format!("; and {n} more clusters"),
        };
        vec![
            cx.finding(&META)
                .subject(Subject::Board(cx.board_id))
                .related_parts(shown.iter().flatten().copied())
                .message(format!(
                    "{count} parts of 0402 and under stand less than {} from the next one, too close to solder by \
                     hand: {}{more}",
                    u.len(gap.round() as i64),
                    said.join("; ")
                ))
                .fact(
                    "smallest gap",
                    u.len(smallest.max(0.0).round() as i64),
                    Provenance::Board {
                        file: layout.file.clone(),
                    },
                )
                .fact(
                    "gap",
                    u.len(gap.round() as i64),
                    cx.param_source(&META, "gap"),
                )
                .fact(
                    "assembly",
                    "hand",
                    cx.param_source(&lay_8::META, "assembly"),
                )
                .fix(
                    "spread the parts where there is room, or use 0603 parts; on a board a machine places, set \
                     assembly = \"machine\"",
                )
                .build(),
        ]
    }
}

inventory::submit!(Registered(&Lay11));

#[cfg(test)]
mod tests {
    use crate::RunOptions;
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};

    // R1 to R4: 0402 parts in a row, 0.3 mm between their pads. Right: R5 to R8 (the same with 0.6 mm), C1 and C2
    // (two parts, 0.3 mm), R9 to R12 (0603 parts, 0.3 mm), R13 (0.3 mm from R4's row, on the other side).
    const SCHEMATIC: &str = "lay-11_tight_small_parts";

    #[test]
    fn a_tight_row() {
        let opts = with_project(SCHEMATIC);
        let found = fingerprints(&super::Lay11, SCHEMATIC);
        assert_eq!(
            found,
            ["LAY-11:board lay-11_tight_small_parts"],
            "{found:?}"
        );
        let report = report_with(&super::Lay11, SCHEMATIC, &opts);
        let message = &report.findings[0].message;
        assert!(message.starts_with("4 parts of 0402"), "{message}");
        assert!(message.ends_with("R1, R2, R3 and R4"), "{message}");
    }

    #[test]
    fn quiet_with_a_smaller_gap_or_a_machine() {
        for (key, value) in [("LAY-11.gap", "0.25"), ("LAY-8.assembly", "machine")] {
            let mut opts = with_project(SCHEMATIC);
            opts.config.set_text(key, value).unwrap();
            let found = fingerprints_with(&super::Lay11, SCHEMATIC, &opts);
            assert!(found.is_empty(), "{key} = {value}: {found:?}");
        }
    }

    #[test]
    fn not_run_without_the_assembly_setting() {
        let report = report_with(&super::Lay11, SCHEMATIC, &RunOptions::default());
        assert!(report.findings.is_empty());
        assert!(report.not_run().any(|n| n.check == "LAY-11"));
    }
}
