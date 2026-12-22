//! `WIRE-15` Four-way wire junction, or a label placed over several wires

use crate::meta::*;
use crate::{Ctx, Finding, Location};
use erc_analysis::scene::{Item, ItemKind, Scene};
use erc_model::geometry::SheetGeometry;
use erc_model::{LabelKind, Pt, Subject};
use std::collections::BTreeSet;

pub struct Wire15;

static META: CheckMeta = CheckMeta {
    id: "WIRE-15",
    category: "WIRE",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[],
};

/// Lines leaving a point that make it a four-way junction
const FOUR_WAY: usize = 4;

/// Lines leaving a point that make it a branch: a straight run or a bend has two
const BRANCH: usize = 3;

/// Which wires count at a point: every wire through it (a junction or a label joins them), or only those ending there
#[derive(Clone, Copy, PartialEq, Eq)]
enum Joined {
    Through,
    Ends,
}

/// The directions in which lines leave `p`: wires, and the drawn pins that end there
fn directions(g: &SheetGeometry, p: Pt, joined: Joined) -> BTreeSet<(i64, i64)> {
    let mut out = BTreeSet::new();
    for w in g.wires.iter().filter(|w| !w.segment().is_empty()) {
        let ends = w.a == p || w.b == p;
        if !ends && (joined == Joined::Ends || !w.segment().contains(p)) {
            continue;
        }
        out.extend(
            [w.a, w.b]
                .into_iter()
                .filter(|e| *e != p)
                .map(|e| ((e.x - p.x).signum(), (e.y - p.y).signum())),
        );
    }
    let pins = g.symbols.iter().flat_map(|s| &s.pins);
    out.extend(
        pins.filter(|pin| pin.at == p && !pin.hidden && pin.length > 0)
            .map(|pin| pin.outward.opposite().step()),
    );
    out
}

/// The first wire at a point, as the scene's item
fn wire_at<'s>(scene: &'s Scene, p: Pt) -> Option<&'s Item> {
    let items = scene.items.iter().filter(|i| i.kind == ItemKind::Wire);
    let mut at = scene
        .geometry
        .wires
        .iter()
        .zip(items)
        .filter(|(w, _)| w.segment().contains(p));
    at.next().map(|(_, item)| item)
}

fn location(scene: &Scene, item: &Item, p: Pt) -> Location {
    Location {
        file: scene.geometry.file.clone(),
        what: item.name.clone(),
        line: item.line,
        at: Some((p.x as f64 / 1e6, p.y as f64 / 1e6)),
        related: None,
    }
}

impl Check for Wire15 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet file, each point where four lines (wires, and pins drawn into the point) join, and each label
    /// anchored where lines cross or branch without a junction: KiCad 9 and later joins all of them through the
    /// label, KiCad 8 only one, and the drawing says neither. A label on a branch with its junction names one net.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let g = scene.geometry;
            let sheet = scene.sheet.map_or(Subject::Board(cx.board_id), |s| {
                Subject::Sheet(cx.board_id, s)
            });
            let junctions: BTreeSet<Pt> = g.junctions.iter().copied().collect();
            let ends = g.wires.iter().flat_map(|w| [w.a, w.b]);
            let points: BTreeSet<Pt> = ends.chain(junctions.iter().copied()).collect();
            let mut four_way = BTreeSet::new();
            for p in points {
                let joined = if junctions.contains(&p) {
                    Joined::Through
                } else {
                    Joined::Ends
                };
                if directions(g, p, joined).len() < FOUR_WAY {
                    continue;
                }
                let Some(item) = wire_at(scene, p) else {
                    continue;
                };
                four_way.insert(p);
                out.push(
                    cx.finding(&META)
                        .subject(sheet)
                        .scene_item(sheet, item)
                        .key(format!("{} {}", p.x, p.y))
                        .location(location(scene, item, p))
                        .message(format!(
                            "{} joins from four sides at {}: on a print that loses the dot this reads as two wires \
                             crossing",
                            item.name,
                            cx.units().xy(p.x, p.y)
                        ))
                        .fix("move one of the wires a grid step along, so the join becomes two T-junctions")
                        .build(),
                );
            }
            let items = scene.items.iter().filter(|i| i.kind == ItemKind::Label);
            for (l, item) in g.labels.iter().zip(items) {
                if l.kind == LabelKind::Directive
                    || junctions.contains(&l.at)
                    || four_way.contains(&l.at)
                    || directions(g, l.at, Joined::Through).len() < BRANCH
                {
                    continue;
                }
                out.push(
                    cx.finding(&META)
                        .subject(sheet)
                        .scene_item(sheet, item)
                        .location(location(scene, item, l.at))
                        .message(format!(
                            "{} at {} sits where several wires meet with no junction: whether it joins them, or names \
                             only one, is not visible",
                            item.name,
                            cx.units().xy(l.at.x, l.at.y)
                        ))
                        .fix("move the label onto one wire, and add a junction where the wires are meant to join")
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Wire15));

#[cfg(test)]
mod tests {
    #[test]
    fn ambiguous_joins() {
        // CROSS is a dot with four wires, PINNED one with three wires and a pin, OVER a label on a crossing. The
        // T-junctions of TEE, one of them with its label on the dot, the crossing without a label and the label on a
        // bend stay quiet
        assert_eq!(
            crate::testing::fingerprints(&super::Wire15, "wire-15_ambiguous_joins"),
            [
                "WIRE-15:item label OVER|sheet /",
                "WIRE-15:item wire of CROSS|sheet /",
                "WIRE-15:item wire of PINNED|sheet /",
            ]
        );
    }
}
