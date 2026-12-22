//! `LAY-8` No fiducials (three global, local ones at fine-pitch parts) on a machine-assembled board

use super::{NM_PER_MM, SIDES, distance, on_layer, side_name};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_model::layout::{Footprint, Layout, Pad, Pt, Side};
use erc_model::{PartClass, PartId, Provenance, Subject};

pub struct Lay8;

pub(super) static META: CheckMeta = CheckMeta {
    id: "LAY-8",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Mid,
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
            name: "assembly",
            default: 0.0,
            unit: "",
            doc: "how the board is assembled: hand, or machine (pick and place), which needs fiducials",
            choices: &["hand", "machine"],
        },
        Param {
            name: "global",
            default: 3.0,
            unit: "",
            doc: "global fiducials wanted on each side with SMD parts; 0 where the panel rails carry them",
            choices: &[],
        },
        Param {
            name: "fine_pitch",
            default: 0.5,
            unit: "mm",
            doc: "pad pitch at and below which a part needs a local fiducial",
            choices: &[],
        },
        Param {
            name: "fine_pitch_pads",
            default: 8.0,
            unit: "",
            doc: "SMD pads from which a part counts as a fine-pitch part (a 01005 resistor is none)",
            choices: &[],
        },
        Param {
            name: "local_reach",
            default: 10.0,
            unit: "mm",
            doc: "how far a fiducial may be from the nearest pad of a fine-pitch part to serve it",
            choices: &[],
        },
    ],
};

/// The rounding of two rotated pad positions, nm: a 0.5 mm pitch must not read as 0.500001 mm
const PITCH_ROUNDING_NM: f64 = 1_000.0;

/// A fiducial mark on one side of the board
struct Fiducial {
    at: Pt,
    side: Side,
    local: bool,
}

fn pads<'l>(layout: &'l Layout, f: &'l Footprint) -> impl Iterator<Item = &'l Pad> {
    f.pads.iter().map(move |id| layout.pad(*id))
}

fn is_fiducial(cx: &Ctx, layout: &Layout, f: &Footprint) -> bool {
    f.part
        .is_some_and(|p| cx.classes().get(p) == PartClass::Fiducial)
        || f.lib_id.to_lowercase().contains("fiducial")
        || pads(layout, f).any(|p| {
            p.property
                .as_deref()
                .is_some_and(|v| v.starts_with("pad_prop_fiducial"))
        })
}

/// The fiducials by the part's class, the footprint's name or KiCad's fabrication property, once per side their
/// copper is on
fn fiducials(cx: &Ctx, layout: &Layout) -> Vec<Fiducial> {
    let mut out = Vec::new();
    for f in layout
        .footprints
        .iter()
        .filter(|f| is_fiducial(cx, layout, f))
    {
        let local = pads(layout, f).any(|p| p.property.as_deref() == Some("pad_prop_fiducial_loc"))
            || f.lib_id.to_lowercase().contains("local");
        for side in SIDES {
            if pads(layout, f).any(|p| on_layer(p, side, "Cu")) {
                out.push(Fiducial {
                    at: f.at,
                    side,
                    local,
                });
            }
        }
    }
    out
}

/// The parts a machine places: fitted, with SMD pads, in the position files, and more than a copper feature
pub(super) fn placed<'l>(cx: &Ctx, layout: &'l Layout) -> Vec<(PartId, &'l Footprint)> {
    let b = cx.board();
    layout
        .footprints
        .iter()
        .filter_map(|f| Some((f.part?, f)))
        .filter(|(p, f)| {
            b.is_component(*p)
                && cx.fitted(*p)
                && !f.attrs.exclude_from_pos_files
                && !is_fiducial(cx, layout, f)
                && !matches!(
                    cx.classes().get(*p),
                    PartClass::TestPoint
                        | PartClass::NetTie
                        | PartClass::Jumper
                        | PartClass::MountingHole
                )
                && pads(layout, f).any(|p| p.kind == "smd" && on_layer(p, f.side, "Cu"))
        })
        .collect()
}

/// The smallest distance between two differently numbered pads, nm, and whether the footprint is a BGA by name;
/// `None` for a part with fewer than `count` SMD pads
fn pitch(layout: &Layout, f: &Footprint, count: usize) -> Option<(f64, bool)> {
    let pins: Vec<&Pad> = pads(layout, f)
        .filter(|p| p.kind == "smd" && !p.number.is_empty() && on_layer(p, f.side, "Cu"))
        .collect();
    if pins.len() < count {
        return None;
    }
    let smallest = pins
        .iter()
        .enumerate()
        .flat_map(|(i, a)| pins[i + 1..].iter().map(move |b| (*a, *b)))
        .filter(|(a, b)| a.number != b.number)
        .map(|(a, b)| distance(a.at, b.at))
        .min_by(f64::total_cmp)?;
    Some((smallest, f.lib_id.to_uppercase().contains("BGA")))
}

/// The finding for sides with SMD parts and fewer than the wanted global fiducials
fn too_few(cx: &Ctx, placed: &[(PartId, &Footprint)], marks: &[Fiducial]) -> Option<Finding> {
    let want = cx.param(&META, "global").max(0.0) as usize;
    let short: Vec<String> = SIDES
        .into_iter()
        .filter(|side| placed.iter().any(|(_, f)| f.side == *side))
        .filter_map(|side| {
            let have = marks.iter().filter(|m| m.side == side && !m.local).count();
            (have < want).then(|| format!("{have} on the {}", side_name(side)))
        })
        .collect();
    if short.is_empty() {
        return None;
    }
    Some(
        cx.finding(&META)
            .subject(Subject::Board(cx.board_id))
            .message(format!(
                "too few global fiducials for machine assembly: {}; {want} wanted on each side with SMD parts",
                and_list(&short)
            ))
            .fact("assembly", "machine", cx.param_source(&META, "assembly"))
            .fix(
                "three global fiducials per side in an asymmetric pattern, 1 mm copper with a mask opening \
                 around them; with fiducials on the panel rails agreed with the assembler, set global = 0",
            )
            .build(),
    )
}

impl Check for Lay8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// On a board the project marks as machine assembled: a side with SMD parts and fewer than `global` global
    /// fiducials, and, one level lower, each fine-pitch part (connectors left out) with no fiducial on its side
    /// within `local_reach` of its pads
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref() else {
            return Vec::new();
        };
        if cx.choice(&META, "assembly") != "machine" {
            return Vec::new();
        }
        let u = cx.units();
        let marks = fiducials(cx, layout);
        let placed = placed(cx, layout);
        let mut out: Vec<Finding> = too_few(cx, &placed, &marks).into_iter().collect();
        let fine = cx.param(&META, "fine_pitch") * NM_PER_MM + PITCH_ROUNDING_NM;
        let count = cx.param(&META, "fine_pitch_pads").max(2.0) as usize;
        let reach = cx.param(&META, "local_reach") * NM_PER_MM;
        for (part, f) in placed {
            if cx.classes().get(part).is_connector() {
                continue;
            }
            let Some((pitch, bga)) = pitch(layout, f, count) else {
                continue;
            };
            let served = marks.iter().any(|m| {
                m.side == f.side && pads(layout, f).any(|p| distance(p.at, m.at) <= reach)
            });
            if served || (pitch > fine && !bga) {
                continue;
            }
            let pitch = u.len(pitch.round() as i64);
            out.push(
                cx.finding(&META)
                    .part(part)
                    .severity(Severity::Suggestion)
                    .message(format!(
                        "{} has a pad pitch of {pitch} and no fiducial within {} on its side",
                        b.part(part).designator,
                        u.len(reach.round() as i64)
                    ))
                    .fact(
                        "pitch",
                        pitch,
                        Provenance::Board {
                            file: layout.file.clone(),
                        },
                    )
                    .fix("two local fiducials at opposite corners of the part")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Lay8));

#[cfg(test)]
mod tests {
    use crate::RunOptions;
    use crate::testing::{fingerprints, report_with};

    // Top: two global fiducials, three wanted. Bottom: R1 and three global fiducials (right). U1: 0.4 mm pitch, no
    // fiducial near. U2: the same with a local fiducial beside it (right). U3: 1.27 mm pitch (right).
    const SCHEMATIC: &str = "lay-8_fiducials";

    #[test]
    fn missing_fiducials() {
        let found = fingerprints(&super::Lay8, SCHEMATIC);
        assert_eq!(
            found,
            ["LAY-8:board lay-8_fiducials", "LAY-8:part U1"],
            "{found:?}"
        );
    }

    #[test]
    fn not_run_without_the_assembly_setting() {
        let report = report_with(&super::Lay8, SCHEMATIC, &RunOptions::default());
        assert!(report.findings.is_empty());
        assert!(report.not_run().any(|n| n.check == "LAY-8"));
    }
}
