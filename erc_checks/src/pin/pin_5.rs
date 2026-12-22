//! `PIN-5` No overvoltage protection on a power input

use super::power_input::{InputKind, PowerInput, loads, power_inputs};
use super::{designators, pin_list};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::{net_parts, part_nets};
use erc_model::class::DiodeKind;
use erc_model::{NetId, PartClass, PartId};
use std::collections::BTreeSet;

pub struct Pin5;

static META: CheckMeta = CheckMeta {
    id: "PIN-5",
    category: "PIN",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Pin5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each power input but a battery, with every net its supply gets to before a converter: no TVS, zener or other
    /// part that may clamp from any of them to a ground, and no load switch or eFuse, is a finding
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        power_inputs(cx)
            .iter()
            .filter(|i| i.kind != InputKind::Battery)
            .filter(|i| !i.reached.keys().any(|n| limited(cx, *n)))
            .map(|i| unclamped(cx, i))
            .collect()
    }
}

/// Whether a part on `net` may hold its voltage down or switch it off
fn limited(cx: &Ctx, net: NetId) -> bool {
    net_parts(cx.board(), &[net])
        .into_iter()
        .filter(|p| cx.fitted(*p))
        .any(|p| cx.classes().get(p) == PartClass::LoadSwitch || may_clamp(cx, p))
}

/// Whether a part with a pin on a ground is a clamp: a TVS or zener, a diode of no stated kind, or a two-terminal
/// part of no known class (a varistor, a spark gap)
fn may_clamp(cx: &Ctx, part: PartId) -> bool {
    let nets = part_nets(cx.board(), part);
    let clamp = match cx.classes().get(part) {
        PartClass::Diode { kind } => {
            matches!(kind, None | Some(DiodeKind::Zener | DiodeKind::Tvs { .. }))
        }
        PartClass::Unknown => nets.len() == 2,
        _ => false,
    };
    clamp && nets.into_iter().any(|n| cx.power().is_ground(n))
}

fn unclamped(cx: &Ctx, input: &PowerInput) -> Finding {
    let b = cx.board();
    let port = &input.port;
    let parts: BTreeSet<PartId> = input
        .reached
        .keys()
        .flat_map(|n| loads(cx, *n))
        .map(|p| b.pin(p).part)
        .collect();
    cx.finding(&META)
        .pins(port.pins.iter().copied())
        .net(port.net)
        .related_parts(parts.iter().copied())
        .message(format!(
            "power comes in on {} ({}) and reaches {} with no TVS, clamp or overvoltage switch on the way",
            pin_list(cx, &port.pins),
            b.net(port.net).name,
            designators(cx, parts),
        ))
        .fix("a TVS from the input to ground at the connector, its standoff voltage above the highest input (PIN-8) and its clamping voltage below what the parts behind it stand (PIN-9)")
        .build()
}

inventory::submit!(Registered(&Pin5));

#[cfg(test)]
mod tests {
    #[test]
    fn unclamped_inputs() {
        // J1 a header straight to a regulator, J2 a USB port, J3 a barrel jack with only a Schottky to ground.
        // Right: J4 (a TVS), J5 (a TVS behind the fuse), J6 (an eFuse), BT1, J7 (an output)
        let found = crate::testing::fingerprints(&super::Pin5, "pin-5_unclamped_inputs");
        assert_eq!(
            found,
            [
                "PIN-5:net +12V_A|pin J1.1",
                "PIN-5:net +12V_C|pin J3.1",
                "PIN-5:net +5V_USB|pin J2.A9",
            ],
            "{found:?}"
        );
    }
}
