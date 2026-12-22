//! `DRAW-2` Positive supply symbol not pointing up (negative rails pointing down are right)

use super::draw_1::power_symbols;
use super::{at, one};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::power::{NameRole, read_name};
use erc_model::geometry::Dir;

pub struct Draw2;

static META: CheckMeta = CheckMeta {
    id: "DRAW-2",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[],
};

/// Whether a power symbol's name is a positive supply: a rail with neither a negative voltage nor a negative marker
/// (`VEE`, `NEG`). A `PWR_FLAG` marks a net and names no supply.
fn positive_supply(value: &str) -> bool {
    let name = read_name(value, false);
    value != "PWR_FLAG"
        && matches!(name.role, NameRole::Rail(_))
        && !name.negative
        && name.voltage.is_none_or(|v| v > 0.0)
}

impl Check for Draw2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Power symbols whose name reads as a positive rail and that point down, left or right
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for scene in cx.scenes() {
            for (s, item, dir) in power_symbols(scene) {
                if dir == Dir::Up || !positive_supply(&s.value) {
                    continue;
                }
                out.push(
                    one(cx, &META, scene, item, s.at)
                        .message(format!(
                            "{} points {}, a positive supply points up",
                            at(cx, item, s.at),
                            dir.name()
                        ))
                        .fix("place it above the pin or wire it feeds, pointing up")
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw2));

#[cfg(test)]
mod tests {
    use super::positive_supply;

    #[test]
    fn supplies_by_name() {
        for name in ["+3V3", "+5V_USB", "VCC", "VDDA", "VBUS"] {
            assert!(positive_supply(name), "{name}");
        }
        for name in [
            "-5V", "-12VA", "5V_NEG", "VEE", "GND", "VSS", "PWR_FLAG", "SDA",
        ] {
            assert!(!positive_supply(name), "{name}");
        }
    }

    /// `+3V3` pointing up, `-5V` pointing down and a `PWR_FLAG` pointing down stay quiet
    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw2, "draw-2_supply_direction"),
            [
                "DRAW-2:item power +12V|sheet /",
                "DRAW-2:item power +1V8|sheet /",
                "DRAW-2:item power +5V|sheet /"
            ]
        );
    }
}
