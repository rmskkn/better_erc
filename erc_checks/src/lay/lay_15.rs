//! `LAY-15` Mounting holes without a decision, or without clearance for the screw head and washer

use super::copper::{Pour, pads, poured, pours, tracks, vias};
use super::{NM_PER_MM, SIDES, prefix, side_name};
use crate::meta::*;
use crate::text::first_of;
use crate::{Ctx, Finding};
use erc_model::layout::{Footprint, FootprintId, Layout, Pad, PadId, Side, Via};
use erc_model::{NetId, NetKind, PartClass, PartId, PinId, Provenance, Subject};
use std::collections::BTreeSet;

pub struct Lay15;

static META: CheckMeta = CheckMeta {
    id: "LAY-15",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails, Need::Layout],
    overlaps: &[],
    params: &[Param {
        name: "fastener",
        default: 0.0,
        unit: "",
        doc: "what presses on the board around a hole: the screw's washer (ISO 7089), or its bare pan head (DIN 7985)",
        choices: &["washer", "head"],
    }],
};

/// A metric screw, mm
struct Screw {
    thread: f64,
    /// Inner diameter of its washer (ISO 7089), which is also the smallest hole it goes through with play
    hole: f64,
    /// Outer diameter of its washer (ISO 7089)
    washer: f64,
    /// Diameter of its pan head (DIN 7985)
    head: f64,
}

const fn screw(thread: f64, hole: f64, washer: f64, head: f64) -> Screw {
    Screw {
        thread,
        hole,
        washer,
        head,
    }
}

/// The screws that hold boards, by size
static SCREWS: [Screw; 8] = [
    screw(1.6, 1.7, 4.0, 3.2),
    screw(2.0, 2.2, 5.0, 4.0),
    screw(2.5, 2.7, 6.0, 5.0),
    screw(3.0, 3.2, 7.0, 6.0),
    screw(4.0, 4.3, 9.0, 8.0),
    screw(5.0, 5.3, 10.0, 10.0),
    screw(6.0, 6.4, 12.0, 12.0),
    screw(8.0, 8.4, 16.0, 16.0),
];

/// How much wider than a screw's `hole` a hole may be and still be meant for it
const HOLE_PLAY: f64 = 1.3;

/// The rounding of a drill given in mm
const DRILL_ROUNDING: f64 = 0.05;

/// How many items under a screw a message names before it counts the rest
const NAMED_MAX: usize = 6;

/// The narrow width of a pad's hole, nm
fn drill(pad: &Pad) -> Option<i64> {
    pad.drill.map(|d| d.x.min(d.y))
}

/// The screw a footprint is for: the size in its name (`MountingHole_3.2mm_M3`), else by its hole
fn screw_of(name: &str, hole: &Pad) -> Option<&'static Screw> {
    let named = name
        .split(['_', '-', ' ', ':'])
        .filter_map(|word| word.strip_prefix('M')?.parse::<f64>().ok())
        .find_map(|size| SCREWS.iter().find(|s| s.thread == size));
    named.or_else(|| {
        let hole = drill(hole)? as f64 / NM_PER_MM + DRILL_ROUNDING;
        SCREWS
            .iter()
            .rev()
            .find(|s| s.hole <= hole)
            .filter(|s| hole <= s.hole * HOLE_PLAY)
    })
}

/// A mounting hole on the board
struct Hole<'l> {
    id: FootprintId,
    footprint: &'l Footprint,
    /// The pad with the widest hole
    pad: PadId,
    /// The net of its pads, by the board
    net: Option<&'l str>,
}

fn holes<'l>(cx: &Ctx, layout: &'l Layout) -> Vec<Hole<'l>> {
    let b = cx.board();
    let mut out = Vec::new();
    for (i, f) in layout.footprints.iter().enumerate() {
        let mounts = match f.part {
            Some(p) => b.is_component(p) && cx.classes().get(p) == PartClass::MountingHole,
            None => f.lib_id.to_lowercase().contains("mountinghole"),
        };
        let widest = f
            .pads
            .iter()
            .filter(|id| layout.pad(**id).drill.is_some())
            .max_by_key(|id| drill(layout.pad(**id)));
        let Some(pad) = widest.copied().filter(|_| mounts) else {
            continue;
        };
        // KiCad gives a pad on no net a name of its own, `unconnected-(H1-Pad1)`
        let net = f
            .pads
            .iter()
            .filter_map(|id| layout.pad(*id).net_name.as_deref())
            .find(|n| {
                b.net_by_name(n)
                    .map_or(!n.starts_with("unconnected-"), |id| {
                        b.net(id).kind != NetKind::Unconnected
                    })
            });
        out.push(Hole {
            id: FootprintId::from_index(i),
            footprint: f,
            pad,
            net,
        });
    }
    out
}

/// Whether the hole is plated, on no net, and no no-connect flag in the schematic says that this is meant
fn undecided(cx: &Ctx, layout: &Layout, hole: &Hole) -> bool {
    let b = cx.board();
    let flagged = hole
        .footprint
        .part
        .is_some_and(|p| b.part(p).pins.iter().any(|q| b.pin(*q).no_connect));
    layout.pad(hole.pad).kind == "thru_hole" && hole.net.is_none() && !flagged
}

/// What lies under a screw, for the message and as related subjects
#[derive(Default)]
struct Under {
    said: BTreeSet<String>,
    parts: BTreeSet<PartId>,
    pins: BTreeSet<PinId>,
    nets: BTreeSet<NetId>,
}

/// How far from the centre of a hole the copper of an unfilled zone would start, nm: past the footprint's own pads and
/// the clearance
fn pulled_back(layout: &Layout, f: &Footprint, zone_clearance: Option<i64>) -> f64 {
    let radius = |p: &Pad| p.size.x.min(p.size.y) as f64 / 2.0;
    f.pads
        .iter()
        .map(|id| layout.pad(*id))
        .filter(|p| p.at == f.at)
        .map(|p| {
            let clearance = p.details.clearance.or(f.settings.clearance);
            radius(p) + clearance.max(zone_clearance).unwrap_or(0) as f64
        })
        .fold(0.0, f64::max)
}

/// The copper of other nets on the outer layers within `radius` nm of the hole's centre. Ground copper under the
/// screw of a hole on no net is left out: the pour around a hole is mostly meant, and the screw only grounds itself.
fn under(cx: &Ctx, layout: &Layout, pours: &[Pour], hole: &Hole, radius: f64) -> Under {
    let b = cx.board();
    let mut out = Under::default();
    let at = [layout.pad(hole.pad).at];
    let foreign = |net: Option<&str>| {
        let ground = net
            .and_then(|n| b.net_by_name(n))
            .is_some_and(|n| cx.power().is_ground(n));
        if hole.net.is_some() {
            net != hole.net
        } else {
            !ground
        }
    };
    for side in SIDES {
        let layer = format!("{}.Cu", prefix(side));
        let mut say = |what: &str, net: Option<&str>| {
            let of = net.map_or_else(String::new, |n| format!(" of {n}"));
            out.said
                .insert(format!("{what}{of} on the {}", side_name(side)));
            out.nets.extend(net.and_then(|n| b.net_by_name(n)));
        };
        for t in tracks(layout, &layer, &at, radius) {
            let net = t.net_name.as_deref();
            if foreign(net) {
                say("a track", net);
            }
        }
        // A via on both outer layers counts once
        let named = |v: &&Via| {
            v.layers.contains(&layer)
                && (side == Side::Front || !v.layers.iter().any(|l| l == "F.Cu"))
        };
        for v in vias(layout, &at, radius).filter(named) {
            let net = v.net_name.as_deref();
            if foreign(net) {
                say("a via", net);
            }
        }
        for pour in poured(layout, pours, &layer, &at, radius) {
            let net = pour.zone.net_name.as_deref();
            // The fill has kept its distance itself
            let clear =
                !pour.filled && pulled_back(layout, hole.footprint, pour.zone.clearance) >= radius;
            if foreign(net) && net.is_some() && !clear {
                say("the zone", net);
            }
        }
        for p in pads(layout, hole.id, &layer, &at, radius) {
            let net = p.net_name.as_deref();
            if !foreign(net) {
                continue;
            }
            let owner = layout.footprint(p.footprint);
            let name = format!("pad {} of {}", p.number, owner.reference);
            out.said.insert(match net {
                Some(n) => format!("{name} ({n}) on the {}", side_name(side)),
                None => format!("{name} on the {}", side_name(side)),
            });
            out.nets.extend(net.and_then(|n| b.net_by_name(n)));
            out.parts.extend(owner.part);
            out.pins.extend(
                owner
                    .part
                    .into_iter()
                    .flat_map(|part| b.pins_by_number(part, &p.number)),
            );
        }
    }
    out
}

/// The finding on one hole, both faults together
fn judge(cx: &Ctx, layout: &Layout, pours: &[Pour], hole: &Hole) -> Option<Finding> {
    let f = hole.footprint;
    let u = cx.units();
    let pad = layout.pad(hole.pad);
    let fastener = cx.choice(&META, "fastener");
    let screw = screw_of(&f.lib_id, pad);
    let width = screw.map(|s| if fastener == "head" { s.head } else { s.washer });
    let found = width.map_or_else(Under::default, |w| {
        under(cx, layout, pours, hole, w / 2.0 * NM_PER_MM)
    });
    let undecided = undecided(cx, layout, hole);
    if !undecided && found.said.is_empty() {
        return None;
    }
    let mut said = Vec::new();
    let mut fixes = Vec::new();
    if undecided {
        said.push(format!(
            "{} is a plated hole on no net, so neither grounded nor isolated on purpose",
            f.reference
        ));
        fixes.push(
            "connect the hole to ground or the chassis net, or make it unplated, or put a no-connect flag on its pin",
        );
    }
    if let (Some(s), Some(w), false) = (screw, width, found.said.is_empty()) {
        let items: Vec<&String> = found.said.iter().collect();
        said.push(format!(
            "the {fastener} of an M{} screw in {} ({}) covers {}",
            s.thread,
            f.reference,
            u.len((w * NM_PER_MM).round() as i64),
            first_of(&items, NAMED_MAX)
        ));
        fixes.push(
            "keep other copper and parts out of the circle under the screw, with a rule area on both outer layers",
        );
    }
    let source = Provenance::Board {
        file: layout.file.clone(),
    };
    let subject = match f.part {
        Some(p) => Subject::Part(cx.board_id, p),
        None => Subject::Pad(cx.board_id, hole.pad),
    };
    let finding = cx
        .finding(&META)
        .subject(subject)
        .related_parts(found.parts)
        .related_pins(found.pins)
        .related_nets(found.nets)
        .message(said.join("; "))
        .fact("hole", u.len(drill(pad).unwrap_or_default()), source)
        .fact("fastener", fastener, cx.param_source(&META, "fastener"));
    Some(finding.fix(fixes.join("; ")).build())
}

impl Check for Lay15 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each mounting hole of the board file: plated and on no net without a no-connect flag, or with copper of
    /// another net on an outer layer under the washer (or head) of its screw
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let holes = holes(cx, layout);
        if holes.is_empty() {
            return Vec::new();
        }
        let pours = pours(layout);
        holes
            .iter()
            .filter_map(|h| judge(cx, layout, &pours, h))
            .collect()
    }
}

inventory::submit!(Registered(&Lay15));

#[cfg(test)]
mod tests {
    use super::{SCREWS, screw_of};
    use crate::testing::{fingerprints, fingerprints_with};
    use erc_model::layout::{FootprintId, Pad};
    use erc_model::pt_mm;

    const SCHEMATIC: &str = "lay-15_mounting_holes";

    // H1: plated, on no net. H2: a track of /SIG under the washer. H3: R1's pad 3.2 mm from its centre. H4: on GND
    // with a wide pad (right). H5: unplated, with a track 4 mm away and the ground pour around it (right). H6:
    // plated, on no net, with a no-connect flag (right). H7: the /VMAIN pour under the washer. H8: the same with a
    // rule area that keeps it out (right).
    #[test]
    fn holes_without_a_decision_or_room() {
        let found = fingerprints(&super::Lay15, SCHEMATIC);
        assert_eq!(
            found,
            [
                "LAY-15:part H1",
                "LAY-15:part H2",
                "LAY-15:part H3",
                "LAY-15:part H7"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_bare_head_needs_less_room() {
        let mut opts = crate::RunOptions::default();
        opts.config.set_text("LAY-15.fastener", "head").unwrap();
        let found = fingerprints_with(&super::Lay15, SCHEMATIC, &opts);
        assert_eq!(
            found,
            ["LAY-15:part H1", "LAY-15:part H2", "LAY-15:part H7"],
            "{found:?}"
        );
    }

    #[test]
    fn screws_by_name_and_hole() {
        let pad = |mm: f64| Pad {
            footprint: FootprintId(0),
            number: String::new(),
            kind: "np_thru_hole".into(),
            shape: "circle".into(),
            at: pt_mm(0.0, 0.0),
            rotation: 0.0,
            size: pt_mm(mm, mm),
            drill: Some(pt_mm(mm, mm)),
            layers: vec!["*.Cu".into()],
            net_name: None,
            net: None,
            property: None,
            pin_function: None,
            pin_type: None,
            solder_mask_margin: None,
            solder_paste_margin: None,
            solder_paste_ratio: None,
            zone_connect: None,
            primitives: Vec::new(),
            details: Default::default(),
        };
        let thread = |name: &str, mm: f64| screw_of(name, &pad(mm)).map(|s| s.thread);
        assert_eq!(
            thread("MountingHole:MountingHole_2.7mm_M2.5", 2.7),
            Some(2.5)
        );
        // A spacer's hole is wider than its thread
        assert_eq!(thread("Spacer:Spacer_SMT-M3_H2mm", 4.4), Some(3.0));
        assert_eq!(thread("Fixture:Hole", 3.2), Some(3.0));
        assert_eq!(thread("Fixture:Hole", 4.0), Some(3.0));
        assert_eq!(thread("Fixture:Hole", 1.0), None);
        assert_eq!(thread("Fixture:Hole", 15.0), None);
        assert!(SCREWS.iter().all(|s| s.hole < s.head && s.head <= s.washer));
    }
}
