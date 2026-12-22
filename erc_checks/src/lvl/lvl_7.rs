//! `LVL-7` Several power rails on a part and no banks defined

use crate::meta::*;
use crate::rail::ground_named;
use crate::{Ctx, Finding};
use erc_analysis::feed::power_in_on;
use erc_analysis::pins::PinUse;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Lvl7;

static META: CheckMeta = CheckMeta {
    id: "LVL-7",
    category: "LVL",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[],
};

/// A pin name in capitals, letters and digits only: `VCC(A)` is `VCCA`
fn plain(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Whether a pin with this use reads or drives a signal of a bank. The controls of a translator (direction, output
/// enable) are left out: they say nothing about the banks of its lines.
fn is_line(what: Option<PinUse>) -> bool {
    !matches!(
        what,
        Some(
            PinUse::Supply
                | PinUse::Ground
                | PinUse::PowerOutput
                | PinUse::InternalSupply
                | PinUse::Reference
                | PinUse::Channel
                | PinUse::SwitchNode
                | PinUse::Bootstrap
                | PinUse::ExposedPad
                | PinUse::NoConnect
                | PinUse::Direction
                | PinUse::OutputEnable { .. }
                | PinUse::Enable { .. }
        )
    )
}

/// Whether every line of a part has a supply it follows: the part data or the part's only supply states it, or the
/// part has a `VCCA` and a `VCCB` and names its lines by their side (`A1`, `B1Y`, `1A2`). A part without such lines
/// has none to judge.
fn banks_known(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let pins = &b.part(part).pins;
    let supply = |side: &str| {
        pins.iter()
            .any(|p| cx.pins().what(*p) == Some(PinUse::Supply) && plain(&b.pin(*p).name) == side)
    };
    let sides = supply("VCCA") && supply("VCCB") && !cx.classes().get(part).is_programmable();
    let known = |pin: PinId| {
        let name = plain(&b.pin(pin).name);
        let side = name.trim_start_matches(|c: char| c.is_ascii_digit());
        cx.pins().get(pin).is_some_and(|p| p.supply.is_some())
            || sides && side.starts_with(['A', 'B'])
    };
    pins.iter()
        .filter(|p| is_line(cx.pins().what(**p)))
        .all(|p| known(*p))
}

impl Check for Lvl7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A fitted part (not a regulator or load switch, whose rails are input and output) with power-input pins on
    /// two or more rails, unless its banks are known ([`banks_known`]): the level checks cannot tell which supply
    /// its signal pins follow.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            let class = cx.classes().get(part);
            if class.is_regulator() || class == PartClass::LoadSwitch || class.is_connector() {
                continue;
            }
            let rails: BTreeSet<NetId> = b
                .part(part)
                .pins
                .iter()
                .filter(|p| !ground_named(cx, **p))
                .filter_map(|p| {
                    let net = b.pin(*p).net?;
                    (power.is_rail(net) && power_in_on(cx.view(), net).contains(p)).then_some(net)
                })
                .collect();
            if rails.len() < 2 || banks_known(cx, part) {
                continue;
            }
            let names: Vec<&str> = rails.iter().map(|n| b.net(*n).name.as_str()).collect();
            out.push(
                cx.finding(&META)
                    .part(part)
                    .nets(rails.iter().copied())
                    .message(format!(
                        "{} is supplied from {} rails ({}) and nothing says which supply its signal pins follow",
                        b.part(part).designator,
                        rails.len(),
                        names.join(", ")
                    ))
                    .fix("add bank data to the library part (a pin property, a unit per bank, or a pin file via IMP-10)")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Lvl7));

#[cfg(test)]
mod tests {
    #[test]
    fn parts_on_several_rails() {
        // U2 is a translator with VCCA, VCCB, A1 and B1: its pin names define its banks
        let found = crate::testing::fingerprints(&super::Lvl7, "lvl-7_several_rails");
        assert_eq!(found, ["LVL-7:net +3V3|net +3V3_A|part U1"], "{found:?}");
    }
}
