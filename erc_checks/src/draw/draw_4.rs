//! `DRAW-4` Wire end or pin on the middle of another wire without a junction: drawn as a T, not connected

use super::wire_drawn::{drawn_wires, shared_run, sheet_pin_item};
use super::{one, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::{Item, Scene};
use erc_model::geometry::DrawnWire;
use erc_model::{EcadPinType, Pt};
use std::collections::{BTreeMap, BTreeSet};

pub struct Draw4;

static META: CheckMeta = CheckMeta {
    id: "DRAW-4",
    category: "DRAW",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &["WIRE-15"],
    params: &[],
};

/// A wire end, a pin or a sheet pin
struct End<'s> {
    item: &'s Item,
    /// The wire, for a wire end
    wire: Option<&'s DrawnWire>,
}

/// What ends at each point of the sheet. A wire of no length (`DRAW-6`) and an N.C. pin end nowhere
fn ends<'s>(scene: &'s Scene, wires: &[(&'s DrawnWire, &'s Item)]) -> BTreeMap<Pt, Vec<End<'s>>> {
    let mut at: BTreeMap<Pt, Vec<End>> = BTreeMap::new();
    for &(w, item) in wires.iter().filter(|(w, _)| !w.segment().is_empty()) {
        for p in [w.a, w.b] {
            at.entry(p).or_default().push(End {
                item,
                wire: Some(w),
            });
        }
    }
    let mut pin = |p: Pt, item: Option<&'s Item>| {
        if let Some(item) = item {
            at.entry(p).or_default().push(End { item, wire: None });
        }
    };
    for (r, p) in scene.pins() {
        if p.etype != EcadPinType::NoConnect {
            pin(p.at, scene.pin_item(r));
        }
    }
    for r in scene.ties.iter().flat_map(|t| &t.sheet_pins) {
        let p = &scene.geometry.sheets[r.sheet].pins[r.pin];
        pin(p.at, sheet_pin_item(scene, *r));
    }
    at
}

impl Check for Draw4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A junction or a label at the point joins what meets there. Two wires on one line overlap rather than form a T:
    /// `DRAW-6`
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let g = scene.geometry;
            let wires = drawn_wires(scene);
            let labels = g.labels.iter().map(|l| l.at);
            let joined: BTreeSet<Pt> = g.junctions.iter().copied().chain(labels).collect();
            for (p, ends) in ends(scene, &wires) {
                if joined.contains(&p) {
                    continue;
                }
                let mut through: Vec<&Item> = Vec::new();
                let mut tees: Vec<&End> = Vec::new();
                for &(w, item) in &wires {
                    let line = w.segment();
                    if p == w.a || p == w.b || !line.contains(p) {
                        continue;
                    }
                    let across = |e: &&End| {
                        e.wire
                            .is_none_or(|o| shared_run(line, o.segment()).is_none())
                    };
                    let before = tees.len();
                    tees.extend(ends.iter().filter(across));
                    if tees.len() > before {
                        through.push(item);
                    }
                }
                out.extend(finding(cx, scene, p, &tees, &through));
            }
        }
        out
    }
}

/// The finding on one point, when a T stands there: its first T in words, every item that meets there as a subject
fn finding(cx: &Ctx, scene: &Scene, p: Pt, tees: &[&End], through: &[&Item]) -> Option<Finding> {
    let (tee, wire) = (tees.first()?, through.first()?);
    let sheet = sheet_subject(cx, scene);
    let how = if tee.wire.is_some() { "ends" } else { "sits" };
    let mut f = one(cx, &META, scene, tee.item, p);
    for item in tees.iter().map(|t| t.item).chain(through.iter().copied()) {
        f = f.scene_item(sheet, item);
    }
    let f = f
        .message(format!(
            "{} {how} on the middle of {} at {} with no junction: drawn as a T, not connected there",
            tee.item.name,
            wire.name,
            cx.units().xy(p.x, p.y)
        ))
        .fix("add a junction where they should join, or move them apart where they should not");
    Some(f.build())
}

inventory::submit!(Registered(&Draw4));

#[cfg(test)]
mod tests {
    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw4, "draw-4_t_without_junction"),
            [
                "DRAW-4:item R7.2 pin|item wire of NETD|sheet /",
                "DRAW-4:item wire of NETA|item wire of R1.2|sheet /"
            ]
        );
    }
}
