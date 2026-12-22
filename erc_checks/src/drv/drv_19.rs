//! `DRV-19` No gate resistor between a gate driver and a MOSFET

use super::designators;
use super::drv_driver::{GateDriver, gate_drivers};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_model::{NetId, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Drv19;

static META: CheckMeta = CheckMeta {
    id: "DRV-19",
    category: "DRV",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Drv19 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each net with an output of a gate driver and the gate of a transistor on it. A part in series, a 0 Ω resistor
    /// too, puts the gate on another net.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        gate_drivers(cx)
            .iter()
            .flat_map(|driver| direct_gates(cx, driver))
            .collect()
    }
}

fn direct_gates(cx: &Ctx, driver: &GateDriver) -> Vec<Finding> {
    let b = cx.board();
    let mut outputs: BTreeMap<NetId, Vec<PinId>> = BTreeMap::new();
    for pin in &driver.outputs {
        if let Some(net) = b.pin(*pin).net {
            outputs.entry(net).or_default().push(*pin);
        }
    }
    outputs
        .iter()
        .filter_map(|(net, pins)| {
            let gates: BTreeSet<PartId> = net_pins(b, *net)
                .filter(|p| cx.pins().what(*p) == Some(PinUse::Gate))
                .map(|p| b.pin(p).part)
                .filter(|q| *q != driver.part && cx.classes().get(*q).is_transistor())
                .collect();
            // The other half of a split output comes in through its own resistor
            let split = cx.conduction().edges_at(*net).any(|e| {
                cx.classes().get(e.part).is_resistor() && outputs.contains_key(&e.far(*net))
            });
            if gates.is_empty() || split {
                return None;
            }
            let f = cx
                .finding(&META)
                .pins(pins.iter().copied())
                .parts(gates.iter().copied())
                .related_nets([*net])
                .message(format!(
                    "gate driver output {} is wired straight to the gate of {}: nothing damps the gate loop or sets the switching speed",
                    pin_list(cx, pins),
                    designators(cx, gates.iter().copied())
                ));
            Some(
                driver
                    .fact(cx, f)
                    .fix("a gate resistor of a few ohms close to each gate, or a 0 Ω footprint to tune it later")
                    .build(),
            )
        })
        .collect()
}

inventory::submit!(Registered(&Drv19));

#[cfg(test)]
mod tests {
    #[test]
    fn gates_without_a_resistor() {
        // Straight on the gate: Q1 of a driver in the part database, Q5 of one known by its description. Right: Q2
        // behind a resistor, Q3 behind 0 Ω, Q4 on a split output with a resistor in one half, Q6 on a logic buffer
        let found = crate::testing::fingerprints(&super::Drv19, "drv-19_gate_resistor");
        assert_eq!(
            found,
            ["DRV-19:part Q1|pin U1.5", "DRV-19:part Q5|pin U5.5"],
            "{found:?}"
        );
    }
}
