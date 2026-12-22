//! `DRV-13` Low-side switch under a load whose signals are ground-referenced elsewhere

use super::designators;
use crate::meta::*;
use crate::required::joined;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_model::class::{BjtPolarity, Channel, PartClass};
use erc_model::{NetId, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Drv13;

static META: CheckMeta = CheckMeta {
    id: "DRV-13",
    category: "DRV",
    severity: Severity::Warning,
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

/// The return of a load, switched to a ground
struct Switched {
    ground: NetId,
    switches: BTreeSet<PartId>,
}

impl Check for Drv13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each net a low-side transistor switches to a ground and that is the ground of a load: the load's signals
    /// that reach an IC on the ground itself
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        switched_grounds(cx)
            .iter()
            .filter_map(|(net, switched)| judge(cx, *net, switched))
            .collect()
    }
}

fn judge(cx: &Ctx, net: NetId, switched: &Switched) -> Option<Finding> {
    let b = cx.board();
    let mut loads = BTreeSet::new();
    let mut signals: Vec<PinId> = Vec::new();
    let mut peers = BTreeSet::new();
    for load in loads_on(cx, net) {
        for pin in &b.part(load).pins {
            let found = peers_of(cx, *pin, net, switched.ground);
            if !found.is_empty() {
                loads.insert(load);
                signals.push(*pin);
                peers.extend(found);
            }
        }
    }
    if loads.is_empty() {
        return None;
    }
    let ground = &b.net(switched.ground).name;
    Some(
        cx.finding(&META)
            .net(net)
            .parts(loads.iter().copied())
            .related_parts(switched.switches.iter().copied())
            .related_parts(peers.iter().copied())
            .related_pins(signals.iter().copied())
            .related_nets([switched.ground])
            .message(format!(
                "{} switches {}, the ground of {}, but its signals {} go to {} on {ground}: with the switch off that ground floats up and current flows through the signals",
                designators(cx, switched.switches.iter().copied()),
                b.net(net).name,
                designators(cx, loads.iter().copied()),
                pin_list(cx, &signals),
                designators(cx, peers.iter().copied()),
            ))
            .fix("switch the supply on the high side, with the signals isolated or low while it is off")
            .build(),
    )
}

/// The nets a low-side transistor switches to a ground, by net
fn switched_grounds(cx: &Ctx) -> BTreeMap<NetId, Switched> {
    let power = cx.power();
    let mut out: BTreeMap<NetId, Switched> = BTreeMap::new();
    for edge in &cx.conduction().edges {
        let Element::Transistor {
            control: Some(control),
        } = edge.element
        else {
            continue;
        };
        let high_side_type = matches!(
            cx.classes().get(edge.part),
            PartClass::Mosfet {
                channel: Some(Channel::P)
            } | PartClass::Bjt {
                polarity: Some(BjtPolarity::Pnp)
            }
        );
        if high_side_type
            || !power.is_ground(edge.b)
            || same_ground(cx, edge.a, edge.b)
            || is_half_bridge(cx, edge.a)
            || !is_controlled(cx, edge.part, control)
        {
            continue;
        }
        out.entry(edge.a)
            .or_insert_with(|| Switched {
                ground: edge.b,
                switches: BTreeSet::new(),
            })
            .switches
            .insert(edge.part);
    }
    out
}

/// Whether two nets are one ground at DC
fn same_ground(cx: &Ctx, x: NetId, y: NetId) -> bool {
    x == y
        || cx
            .power()
            .ground_group(x)
            .is_some_and(|g| g.grounds.contains(&y))
}

/// Whether a transistor or a converter also pulls the net up: a floating driver's return, not a switched load's
fn is_half_bridge(cx: &Ctx, net: NetId) -> bool {
    cx.power().switching_nodes.contains(&net)
        || cx.conduction().edges_at(net).any(|e| {
            matches!(e.element, Element::Transistor { .. }) && cx.power().is_rail(e.far(net))
        })
}

/// Whether something can turn the transistor off. One whose gate only passives hold is always on, as a protection
/// against reversed supplies is.
fn is_controlled(cx: &Ctx, transistor: PartId, control: NetId) -> bool {
    let b = cx.board();
    joined(cx, [control], true)
        .into_iter()
        .filter(|n| !cx.power().is_power_net(*n))
        .flat_map(|n| net_pins(b, n))
        .map(|p| b.pin(p).part)
        .any(|part| {
            let class = cx.classes().get(part);
            part != transistor
                && cx.fitted(part)
                && (class.is_ic()
                    || class.is_transistor()
                    || class.is_connector()
                    || class.is_switch())
        })
}

fn is_ground_pin(cx: &Ctx, pin: PinId) -> bool {
    cx.pins().what(pin) == Some(PinUse::Ground)
}

/// The fitted parts with their ground on `net` and on no other net: one with a second ground is made to have its
/// sides apart
fn loads_on(cx: &Ctx, net: NetId) -> BTreeSet<PartId> {
    let b = cx.board();
    net_pins(b, net)
        .filter(|p| is_ground_pin(cx, *p))
        .map(|p| b.pin(p).part)
        .filter(|part| {
            cx.fitted(*part)
                && !cx.classes().get(*part).is_transistor()
                && b.part(*part)
                    .pins
                    .iter()
                    .all(|p| !is_ground_pin(cx, *p) || b.pin(*p).net.is_none_or(|n| n == net))
        })
        .collect()
}

/// The ICs with their ground on `ground`, and none on `switched`, that a load's signal pin reaches directly or
/// through resistors
fn peers_of(cx: &Ctx, pin: PinId, switched: NetId, ground: NetId) -> BTreeSet<PartId> {
    let b = cx.board();
    let power = cx.power();
    let no_signal = matches!(
        cx.pins().what(pin),
        Some(
            PinUse::Supply
                | PinUse::PowerOutput
                | PinUse::Ground
                | PinUse::ExposedPad
                | PinUse::NoConnect
        )
    );
    let net = b.pin(pin).net.filter(|n| !power.is_power_net(*n));
    let (false, Some(net)) = (no_signal, net) else {
        return BTreeSet::new();
    };
    joined(cx, [net], true)
        .into_iter()
        .filter(|n| !power.is_power_net(*n))
        .flat_map(|n| net_pins(b, n))
        .map(|p| b.pin(p).part)
        .filter(|part| {
            let grounds: BTreeSet<NetId> = b
                .part(*part)
                .pins
                .iter()
                .filter(|p| is_ground_pin(cx, **p))
                .filter_map(|p| b.pin(*p).net)
                .collect();
            cx.fitted(*part)
                && cx.classes().get(*part).is_ic()
                && !grounds.contains(&switched)
                && grounds.iter().any(|g| same_ground(cx, *g, ground))
        })
        .collect()
}

inventory::submit!(Registered(&Drv13));

#[cfg(test)]
mod tests {
    #[test]
    fn switched_grounds_with_signals() {
        // U2 behind an N-channel MOSFET with a signal straight to U1, U3 behind an NPN with one through a resistor.
        // Right: the plain load J1, U4 whose supply is switched, U5 whose signals stay behind the switch, U7 on a
        // MOSFET that is always on
        let found = crate::testing::fingerprints(&super::Drv13, "drv-13_switched_ground");
        assert_eq!(
            found,
            [
                "DRV-13:net /RETURN_A|part U2",
                "DRV-13:net /RETURN_B|part U3"
            ],
            "{found:?}"
        );
    }
}
