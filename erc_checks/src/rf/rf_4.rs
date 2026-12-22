//! `RF-4` Suggest an inline RF test connector

use super::rf_ports::{
    EndKind, FrontEnd, PARTS_MAX, SERIES_MAX, Walk, feeds, front_ends, radios, signal_nets,
};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Rf4;

static META: CheckMeta = CheckMeta {
    id: "RF-4",
    category: "RF",
    severity: Severity::Suggestion,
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
    params: &[SERIES_MAX, PARTS_MAX],
};

impl Check for Rf4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The antennas fed by a radio that transmits, directly or through RF switches and amplifiers, with no connector
    /// or test point on the way. The footprint of a connector that is not fitted counts as one.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let transmitters: BTreeSet<PinId> = radios(cx)
            .iter()
            .filter(|r| !r.receive_only && !r.is_complete())
            .flat_map(|r| r.ports.iter().copied())
            .collect();
        let front_ends = front_ends(cx);
        feeds(cx)
            .into_iter()
            .filter(|(_, kind)| *kind == EndKind::Antenna)
            .filter_map(|(antenna, _)| judge(cx, antenna, &transmitters, &front_ends))
            .collect()
    }
}

fn judge(
    cx: &Ctx,
    antenna: PartId,
    transmitters: &BTreeSet<PinId>,
    front_ends: &[FrontEnd],
) -> Option<Finding> {
    let b = cx.board();
    let series_max = cx.param(&META, "series_max");
    let parts_max = cx.param(&META, "parts_max");
    let mut waiting: Vec<NetId> = signal_nets(cx, antenna).into_iter().collect();
    let mut seen: BTreeSet<NetId> = BTreeSet::new();
    let mut from: BTreeSet<PinId> = BTreeSet::new();
    while let Some(start) = waiting.pop() {
        if seen.contains(&start) {
            continue;
        }
        for (net, _) in Walk::from(cx, start, series_max, parts_max).nets() {
            if !seen.insert(net) {
                continue;
            }
            if has_access(cx, net) {
                return None;
            }
            for pin in net_pins(b, net) {
                if transmitters.contains(&pin) {
                    from.insert(pin);
                }
                let passed = front_ends.iter().filter(|f| f.ports.contains(&pin));
                let beyond = passed.flat_map(|f| &f.ports).filter_map(|p| b.pin(*p).net);
                waiting.extend(beyond.filter(|n| !cx.power().is_power_net(*n)));
            }
        }
    }
    if from.is_empty() {
        return None;
    }
    let from: Vec<PinId> = from.into_iter().collect();
    let names = pin_list(cx, &from);
    Some(
        cx.finding(&META)
            .part(antenna)
            .related_pins(from)
            .message(format!(
                "the RF path from {names} to {} has no test connector: output power, frequency error and sensitivity cannot be measured over a cable",
                designators(cx, [antenna])
            ))
            .fact(
                "RF source",
                names,
                Provenance::Derived {
                    rule: "RF pin of a radio by the part data or the pin's name".into(),
                },
            )
            .fix("a coaxial switch connector in series between the radio's matching network and the antenna's, or the footprint of a coaxial connector on the path")
            .build(),
    )
}

/// Whether a cable or a probe can take the signal at `net`: a connector or a test point, fitted or not, on the net or
/// behind a two-pin part that is not fitted
fn has_access(cx: &Ctx, net: NetId) -> bool {
    let b = cx.board();
    let on_net = |net: NetId| {
        net_pins(b, net).any(|p| {
            let class = cx.classes().get(b.pin(p).part);
            class.is_connector() || class == PartClass::TestPoint
        })
    };
    let mut empty = net_pins(b, net)
        .map(|p| b.pin(p).part)
        .filter(|part| !cx.fitted(*part) && b.part(*part).pins.len() == 2);
    on_net(net)
        || empty.any(|part| {
            let mut ends = b.part(part).pins.iter().filter_map(|p| b.pin(*p).net);
            ends.any(|far| far != net && !cx.power().is_power_net(far) && on_net(far))
        })
}

inventory::submit!(Registered(&Rf4));

#[cfg(test)]
mod tests {
    #[test]
    fn antennas_without_test_access() {
        // AE1 behind a matching network, AE2 behind an RF switch. Right: AE3 (an empty coaxial footprint behind an
        // empty resistor), AE4 (a test point), AE5 (the switch's other port goes to a connector), AE6 (a receiver)
        let found = crate::testing::fingerprints(&super::Rf4, "rf-4_test_access");
        assert_eq!(found, ["RF-4:part AE1", "RF-4:part AE2"], "{found:?}");
    }
}
