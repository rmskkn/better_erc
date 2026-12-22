//! `DRAW-1` Ground symbol not pointing down (rotated or mirrored)

use super::{at, one};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::power::{NameRole, read_name};
use erc_analysis::scene::{Item, ItemKind, Scene};
use erc_model::geometry::{Dir, DrawnSymbol};
use std::cmp::Ordering;

pub struct Draw1;

static META: CheckMeta = CheckMeta {
    id: "DRAW-1",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[],
};

/// Which way a power or ground symbol points: from its pin to the middle of its graphics, as placed. `None` for a
/// symbol without graphics or with several pins, and for one whose graphics lie evenly around the pin.
fn facing(s: &DrawnSymbol) -> Option<Dir> {
    let [pin] = s.pins.as_slice() else {
        return None;
    };
    let middle = s.body?.center();
    let (dx, dy) = (middle.x - pin.at.x, middle.y - pin.at.y);
    match dx.abs().cmp(&dy.abs()) {
        Ordering::Greater if dx > 0 => Some(Dir::Right),
        Ordering::Greater => Some(Dir::Left),
        Ordering::Less if dy > 0 => Some(Dir::Down),
        Ordering::Less => Some(Dir::Up),
        Ordering::Equal => None,
    }
}

/// The power and ground symbols of a sheet whose direction shows, each with its item and that direction
pub(super) fn power_symbols<'s>(
    scene: &'s Scene,
) -> impl Iterator<Item = (&'s DrawnSymbol, &'s Item, Dir)> {
    let power = scene.items.iter().filter(|i| i.kind == ItemKind::Power);
    power.filter_map(move |item| {
        let s = &scene.geometry.symbols[item.owner?];
        Some((s, item, facing(s)?))
    })
}

impl Check for Draw1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Power symbols whose name reads as a ground (`GND`, `AGND`, `VSS`, `EARTH`) and that point up, left or right
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for scene in cx.scenes() {
            for (s, item, dir) in power_symbols(scene) {
                let ground = matches!(read_name(&s.value, false).role, NameRole::Ground(_));
                if !ground || dir == Dir::Down {
                    continue;
                }
                out.push(
                    one(cx, &META, scene, item, s.at)
                        .message(format!(
                            "{} points {}, a ground points down",
                            at(cx, item, s.at),
                            dir.name()
                        ))
                        .fix("place it below the pin or wire it grounds, pointing down")
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw1));

#[cfg(test)]
mod tests {
    /// GND as the library draws it, mirrored left to right, and turned and mirrored back to pointing down stay quiet
    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw1, "draw-1_ground_direction"),
            [
                "DRAW-1:item power AGND|sheet /",
                "DRAW-1:item power DGND|sheet /",
                "DRAW-1:item power PGND|sheet /"
            ]
        );
    }
}
