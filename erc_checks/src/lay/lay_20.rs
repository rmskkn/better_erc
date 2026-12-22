//! `LAY-20` Pin-1 orientation differs between connectors of one type on the board

use super::{NM_PER_MM, on_layer};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_model::PartId;
use erc_model::layout::{Footprint, Layout, Pt, Side};
use std::collections::BTreeMap;

pub struct Lay20;

static META: CheckMeta = CheckMeta {
    id: "LAY-20",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Layout],
    overlaps: &[],
    params: &[Param {
        name: "row",
        default: 3.0,
        unit: "mm",
        doc: "how far connectors may be out of line and still stand in one row",
        choices: &[],
    }],
};

/// A connector along its row
struct Placed {
    part: PartId,
    /// Pin 1 is at the left end of a horizontal connector, at the top end of a vertical one
    low: bool,
    /// The connector's centre across the row, nm
    across: i64,
}

/// How a connector lies on the board: whether its pins run horizontally, and its place in a row; `None` without a
/// numbered pin 1, or where the pins do not run along one axis (a square or slanted connector)
fn lie(layout: &Layout, f: &Footprint, part: PartId) -> Option<(bool, Placed)> {
    if f.rotation % 90.0 != 0.0 {
        return None;
    }
    let pins: Vec<(u32, Pt)> = f
        .pads
        .iter()
        .map(|id| layout.pad(*id))
        .filter(|p| on_layer(p, f.side, "Cu"))
        .filter_map(|p| Some((p.number.parse().ok()?, p.at)))
        .collect();
    let one = pins.iter().find(|(n, _)| *n == 1)?.1;
    let (left, right) = (
        pins.iter().map(|(_, p)| p.x).min()?,
        pins.iter().map(|(_, p)| p.x).max()?,
    );
    let (top, bottom) = (
        pins.iter().map(|(_, p)| p.y).min()?,
        pins.iter().map(|(_, p)| p.y).max()?,
    );
    let horizontal = right - left > bottom - top;
    if right - left == bottom - top {
        return None;
    }
    // Twice the distance of pin 1 from the middle, along the pins
    let (from_middle, across) = if horizontal {
        (2 * one.x - left - right, top.midpoint(bottom))
    } else {
        (2 * one.y - top - bottom, left.midpoint(right))
    };
    (from_middle != 0).then_some((
        horizontal,
        Placed {
            part,
            low: from_middle < 0,
            across,
        },
    ))
}

/// The connectors in rows: sorted across, a new row where the next is more than `row` nm further
fn rows(mut placed: Vec<Placed>, row: f64) -> Vec<Vec<Placed>> {
    placed.sort_by_key(|p| p.across);
    let mut rows: Vec<Vec<Placed>> = Vec::new();
    for p in placed {
        match rows.last_mut() {
            Some(r)
                if r.last()
                    .is_some_and(|l| (p.across - l.across) as f64 <= row) =>
            {
                r.push(p);
            }
            _ => rows.push(vec![p]),
        }
    }
    rows
}

impl Check for Lay20 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Fitted connectors of one footprint on one board side whose pins run along the same line (a row at a board
    /// edge), some with pin 1 at one end and some at the other: a finding per row on the fewer ones, on all of
    /// them when it is a tie. Connectors on facing edges or at a right angle are not compared.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref() else {
            return Vec::new();
        };
        let mut groups: BTreeMap<(&str, Side, bool), Vec<Placed>> = BTreeMap::new();
        for f in &layout.footprints {
            let Some(part) = f.part.filter(|p| {
                b.is_component(*p) && cx.fitted(*p) && cx.classes().get(*p).is_connector()
            }) else {
                continue;
            };
            if let Some((horizontal, placed)) = lie(layout, f, part) {
                groups
                    .entry((f.lib_id.as_str(), f.side, horizontal))
                    .or_default()
                    .push(placed);
            }
        }
        let row = cx.param(&META, "row") * NM_PER_MM;
        let mut out = Vec::new();
        for ((lib_id, side, horizontal), placed) in groups {
            let (first, second) = if horizontal {
                ("left", "right")
            } else {
                ("top", "bottom")
            };
            let seen = match side {
                Side::Front => "",
                Side::Back => ", seen from the top",
            };
            for r in rows(placed, row) {
                let (low, high): (Vec<Placed>, Vec<Placed>) = r.into_iter().partition(|p| p.low);
                if low.is_empty() || high.is_empty() {
                    continue;
                }
                let parts = |v: &[Placed]| v.iter().map(|p| p.part).collect::<Vec<PartId>>();
                let (low, high) = (parts(&low), parts(&high));
                let message = format!(
                    "{lib_id} in one row: pin 1 is at the {first} end on {}, at the {second} end on {}{seen}",
                    designators(cx, low.iter().copied()),
                    designators(cx, high.iter().copied())
                );
                let finding = cx.finding(&META).message(message);
                let finding = match low.len().cmp(&high.len()) {
                    std::cmp::Ordering::Less => finding.parts(low).related_parts(high),
                    std::cmp::Ordering::Greater => finding.parts(high).related_parts(low),
                    std::cmp::Ordering::Equal => finding.parts(low).parts(high),
                };
                out.push(
                    finding
                        .fix(
                            "turn them the same way, or use a keyed connector where the routing needs \
                             the other orientation",
                        )
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Lay20));

#[cfg(test)]
mod tests {
    // J1..J4: one row, J4 the other way round. J5, J6: the facing edge, both the other way round (right). J7: at a
    // right angle (right). J8, J9: a row of two that differ.
    #[test]
    fn pin_1_ends() {
        let found = crate::testing::fingerprints(&super::Lay20, "lay-20_connector_orientation");
        assert_eq!(
            found,
            ["LAY-20:part J4", "LAY-20:part J8|part J9"],
            "{found:?}"
        );
    }
}
