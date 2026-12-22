//! `DRAW-14` Connector with its own circuit drawn behind it, or its protection drawn far from it

use super::drawn_nets::drawn_pins;
use super::links::{Placed, groups, placed, symbol_item};
use super::{location, nm, sheet_subject};
use crate::conn::protect::clamps_on;
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::scene::Scene;
use erc_model::class::DiodeKind;
use erc_model::geometry::{Dir, DrawnSymbol, Rect};
use erc_model::{NetId, PartClass, PartId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Draw14;

const PROTECTION_MAX: Param = Param {
    name: "protection_max",
    default: 80.0,
    unit: "mm",
    doc: "farthest the nearest TVS diode of a connector's line may stand from the connector, gap between the symbols",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-14",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Geometry,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[PROTECTION_MAX],
};

/// The side a connector turns to the outside: away from its pins, when all that leave sideways leave on one side.
/// `None` for a connector with pins on both sides, or none on either
fn back(s: &DrawnSymbol) -> Option<Dir> {
    let mut sides = s
        .pins
        .iter()
        .filter(|p| !p.hidden && p.outward.is_horizontal())
        .map(|p| p.outward);
    let first = sides.next()?;
    sides.all(|d| d == first).then(|| first.opposite())
}

/// Whether `other` stands wholly on the side `back` of a connector, at its height
fn is_behind(connector: Rect, other: Rect, back: Dir) -> bool {
    let level = connector.min.y < other.max.y && other.min.y < connector.max.y;
    let past = if back == Dir::Right {
        other.min.x >= connector.max.x
    } else {
        other.max.x <= connector.min.x
    };
    level && past
}

/// The parts of the connector's own circuit (joined to it by wires, straight or over other parts) that stand behind it
fn behind(cx: &Ctx, scene: &Scene, group: &[&Placed], me: &Placed) -> Option<(Dir, Vec<PartId>)> {
    let g = scene.geometry;
    let connector = &g.symbols[me.symbol];
    let side = back(connector)?;
    let mine = connector.outline();
    let circuit = |p: &Placed| {
        !p.expected
            && !matches!(
                cx.classes().get(p.part),
                PartClass::Jumper
                    | PartClass::Mated
                    | PartClass::Fiducial
                    | PartClass::MountingHole
            )
    };
    let parts: BTreeSet<PartId> = group
        .iter()
        .filter(|p| p.part != me.part && circuit(p))
        .filter(|p| is_behind(mine, g.symbols[p.symbol].outline(), side))
        .map(|p| p.part)
        .collect();
    (!parts.is_empty()).then(|| (side, parts.into_iter().collect()))
}

/// A TVS diode far from the connector whose lines it protects
struct Far {
    gap: i64,
    nets: Vec<NetId>,
}

/// For each line of the connector, the nearest TVS diode on it on this sheet, when that one stands farther than `max`;
/// a diode with another connector of its line nearer to it is that connector's
fn far_protection(
    cx: &Ctx,
    scene: &Scene,
    parts: &[Placed],
    me: &Placed,
    max: i64,
) -> BTreeMap<PartId, Far> {
    let g = scene.geometry;
    let outline = |p: &Placed| g.symbols[p.symbol].outline();
    let mine = outline(me);
    let lines: BTreeSet<NetId> = drawn_pins(cx, &g.symbols[me.symbol], me.part)
        .into_iter()
        .map(|(_, net)| net)
        .filter(|n| !cx.power().is_ground(*n))
        .collect();
    let mut out: BTreeMap<PartId, Far> = BTreeMap::new();
    for net in lines {
        let clamps: BTreeSet<PartId> = clamps_on(cx, net)
            .into_iter()
            .map(|c| c.part)
            .filter(|p| {
                cx.classes().get(*p)
                    != PartClass::Diode {
                        kind: Some(DiodeKind::Zener),
                    }
            })
            .collect();
        let near = parts
            .iter()
            .filter(|p| clamps.contains(&p.part))
            .min_by_key(|p| mine.gap(outline(p)));
        let Some(clamp) = near else {
            continue;
        };
        let gap = mine.gap(outline(clamp));
        let of_another = parts
            .iter()
            .filter(|p| p.part != me.part && cx.classes().get(p.part).is_connector())
            .filter(|p| outline(p).gap(outline(clamp)) < gap)
            .any(|p| {
                drawn_pins(cx, &g.symbols[p.symbol], p.part)
                    .iter()
                    .any(|(_, n)| *n == net)
            });
        if gap > max && !of_another {
            let far = out.entry(clamp.part).or_insert(Far {
                gap,
                nets: Vec::new(),
            });
            far.nets.push(net);
        }
    }
    out
}

fn behind_finding(
    cx: &Ctx,
    scene: &Scene,
    me: &Placed,
    side: Dir,
    parts: Vec<PartId>,
) -> Option<Finding> {
    let sheet = sheet_subject(cx, scene);
    let item = symbol_item(scene, me.symbol)?;
    let stand = if parts.len() == 1 { "stands" } else { "stand" };
    Some(
        cx.finding(&META)
            .subject(sheet)
            .part(me.part)
            .scene_item(sheet, item)
            .location(location(scene, item, item.rect.center()))
            .message(format!(
                "{} {stand} behind {}, on its {}, and {} wired to it: the connector is in the middle of its circuit",
                designators(cx, parts.iter().copied()),
                cx.board().part(me.part).designator,
                side.name(),
                if parts.len() == 1 { "is" } else { "are" },
            ))
            .related_parts(parts)
            .fix("put the connector at the outer edge of its circuit, all its parts on the side of its pins")
            .build(),
    )
}

fn far_finding(cx: &Ctx, scene: &Scene, me: &Placed, clamp: PartId, far: Far, max: i64) -> Finding {
    let b = cx.board();
    let units = cx.units();
    let lines: Vec<&str> = far.nets.iter().map(|n| b.net(*n).name.as_str()).collect();
    cx.finding(&META)
        .subject(sheet_subject(cx, scene))
        .parts([me.part, clamp])
        .related_nets(far.nets.iter().copied())
        .message(format!(
            "{}, the nearest TVS on {} of {}, stands {} from the connector, more than {}",
            b.part(clamp).designator,
            and_list(&lines),
            b.part(me.part).designator,
            units.len(far.gap),
            units.num(max)
        ))
        .input("gap", units.len(far.gap))
        .fix("draw the protection beside the connector, before the parts it protects")
        .build()
}

impl Check for Draw14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet and connector: the parts wired to it that stand behind it, and the TVS diodes on its lines drawn
    /// farther than `protection_max` from it
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let max = nm(cx, &META, &PROTECTION_MAX);
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let parts = placed(cx, scene);
            for group in groups(&parts) {
                let group: Vec<&Placed> = group.iter().map(|i| &parts[*i]).collect();
                for me in &group {
                    if !cx.classes().get(me.part).is_connector() {
                        continue;
                    }
                    if let Some((side, parts)) = behind(cx, scene, &group, me) {
                        out.extend(behind_finding(cx, scene, me, side, parts));
                    }
                    for (clamp, far) in far_protection(cx, scene, &parts, me, max) {
                        out.push(far_finding(cx, scene, me, clamp, far, max));
                    }
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw14));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with};

    #[test]
    fn inside_the_circuit_and_far_protection() {
        assert_eq!(
            fingerprints(&super::Draw14, "draw-14_connector_inside"),
            [
                "DRAW-14:item J1 body|part J1|sheet /",
                "DRAW-14:part D1|part J4|sheet /"
            ]
        );
    }

    #[test]
    fn farther_limit_is_quiet() {
        let mut opts = crate::RunOptions::default();
        opts.config.set("DRAW-14.protection_max", 200.0).unwrap();
        assert_eq!(
            fingerprints_with(&super::Draw14, "draw-14_connector_inside", &opts),
            ["DRAW-14:item J1 body|part J1|sheet /"]
        );
    }
}
