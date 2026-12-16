//! `DRAW-35` Capacitor between a rail and ground drawn horizontal

use super::{at, body_of, one};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::NetId;
use erc_model::geometry::{DrawnPin, DrawnSymbol};

pub struct Draw35;

const MAX_PINS: Param = Param {
    name: "max_pins",
    default: 4.0,
    unit: "",
    doc: "pins of the largest capacitor that stands on the voltage axis",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-35",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry, Need::Rails, Need::PartClasses],
    overlaps: &[],
    params: &[MAX_PINS],
};

/// Whether the symbol is a capacitor
fn capacitor(cx: &Ctx, s: &DrawnSymbol) -> bool {
    let part = cx.board().part_by_designator(&s.reference);
    part.is_some_and(|p| cx.classes().get(p).is_capacitor())
}

/// The net of a drawn pin, by the part's designator and the pin's number
fn net_of(cx: &Ctx, s: &DrawnSymbol, p: &DrawnPin) -> Option<NetId> {
    let b = cx.board();
    let part = b.part_by_designator(&s.reference)?;
    let pins = b.part(part).pins.iter().map(|q| b.pin(*q));
    pins.filter(|q| q.number == p.number).find_map(|q| q.net)
}

impl Check for Draw35 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Capacitors with one pin on a rail and one on ground (decoupling, bulk) whose rail or ground pin points left or
    /// right. Other parts tied to power (a pull-up, a series ferrite, a clamp) may lie either way.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let power = cx.power();
        let max = cx.param(&META, MAX_PINS.name) as usize;
        let mut out = Vec::new();
        for scene in cx.scenes() {
            for (i, s) in scene.geometry.symbols.iter().enumerate() {
                let pins: Vec<&DrawnPin> = s.pins.iter().filter(|p| !p.hidden).collect();
                let small = (2..=max).contains(&pins.len());
                if s.power || !small || !capacitor(cx, s) {
                    continue;
                }
                let nets: Vec<Option<NetId>> = pins.iter().map(|p| net_of(cx, s, p)).collect();
                let rail = nets.iter().flatten().any(|n| power.is_rail(*n));
                let ground = nets.iter().flatten().any(|n| power.is_ground(*n));
                if !(rail && ground) {
                    continue;
                }
                let on_power =
                    |n: &Option<NetId>| n.is_some_and(|n| power.is_rail(n) || power.is_ground(n));
                let lying = pins
                    .iter()
                    .zip(&nets)
                    .find(|(p, n)| on_power(n) && p.outward.is_horizontal());
                let Some(((p, _), item)) = lying.zip(body_of(scene, i)) else {
                    continue;
                };
                out.push(
                    one(cx, &META, scene, item, s.at)
                        .message(format!(
                            "{} lies horizontal, pin {} to power",
                            at(cx, item, s.at),
                            p.number
                        ))
                        .fix("stand it on the voltage axis: rail end up, ground end down")
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw35));

#[cfg(test)]
mod tests {
    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw35, "draw-35_small_part_horizontal"),
            ["DRAW-35:item C1 body|sheet /"]
        );
    }
}
