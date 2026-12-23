//! `RF-9` Radio with nothing on its RF port

use super::rf_ports::{Build, PARTS_MAX, Radio, SERIES_MAX, Walk, is_antenna, is_wired, radios};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_model::part_data::ModuleAntenna;
use erc_model::{NetId, PartId, PinId};
use std::collections::BTreeSet;

pub struct Rf9;

static META: CheckMeta = CheckMeta {
    id: "RF-9",
    category: "RF",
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
    params: &[
        SERIES_MAX,
        PARTS_MAX,
        Param {
            name: "load_min",
            default: 40.0,
            unit: "ohm",
            doc: "the smallest resistor to ground that counts as an RF load",
            choices: &[],
        },
        Param {
            name: "load_max",
            default: 100.0,
            unit: "ohm",
            doc: "the largest resistor to ground that counts as an RF load",
            choices: &[],
        },
    ],
};

impl Check for Rf9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The radios none of whose RF pins reaches another part than a passive one, or a load, one finding each. Open
    /// RF pins count on a chip and on a module whose data says that it needs an antenna; on any other module they may
    /// be right.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        radios(cx)
            .iter()
            .filter(|r| !r.is_complete())
            .filter_map(|r| judge(cx, r))
            .collect()
    }
}

fn judge(cx: &Ctx, radio: &Radio) -> Option<Finding> {
    let b = cx.board();
    let nets: Vec<(PinId, NetId)> = radio
        .ports
        .iter()
        .filter_map(|p| Some((*p, b.pin(*p).net?)))
        .collect();
    if nets.iter().any(|(_, n)| cx.power().is_ground(*n)) {
        return None;
    }
    let wired: Vec<(PinId, NetId)> = nets.into_iter().filter(|(_, n)| is_wired(cx, *n)).collect();
    if wired.is_empty() {
        return open(cx, radio);
    }
    let series_max = cx.param(&META, "series_max");
    let parts_max = cx.param(&META, "parts_max");
    let mut reached: BTreeSet<NetId> = BTreeSet::new();
    for (_, net) in &wired {
        let walk = Walk::from(cx, *net, series_max, parts_max);
        let too_long = walk.nets().any(|(_, path)| path.len() as f64 >= parts_max);
        if too_long || !walk.ends(cx, radio.part, series_max).is_empty() {
            return None;
        }
        reached.extend(walk.nets().map(|(n, _)| n));
    }
    if reached.iter().any(|n| has_load(cx, *n)) {
        return None;
    }
    let ports: Vec<PinId> = wired.iter().map(|(p, _)| *p).collect();
    let on_nets: BTreeSet<PartId> = reached
        .iter()
        .flat_map(|n| net_pins(b, *n))
        .map(|p| b.pin(p).part)
        .filter(|p| *p != radio.part)
        .collect();
    // Of what is not fitted, only what could have ended or continued the path
    let empty: Vec<PartId> = on_nets
        .iter()
        .copied()
        .filter(|p| !cx.fitted(*p) && !is_shunt(cx, *p))
        .collect();
    let passives: Vec<PartId> = on_nets.into_iter().filter(|p| cx.fitted(*p)).collect();
    let names = pin_list(cx, &ports);
    let (on_way, unfitted) = (
        designators(cx, passives.iter().copied()),
        designators(cx, empty.iter().copied()),
    );
    let path = match (passives.is_empty(), empty.is_empty()) {
        (true, true) => format!("{names} leads nowhere"),
        (false, true) => format!("{names} reaches only {on_way}"),
        (true, false) => format!("{names} ends at {unfitted}, not fitted"),
        (false, false) => format!("{names} reaches only {on_way}, with {unfitted} not fitted"),
    };
    Some(
        cx.finding(&META)
            .pins(ports)
            .related_parts(passives)
            .related_parts(empty)
            .message(format!(
                "{path}: no antenna, connector or load{}",
                harm(radio)
            ))
            .fact("RF port", names, radio.source())
            .fix("the antenna as a part in the schematic, also one drawn in copper only, or a connector or a 50 Ω load")
            .build(),
    )
}

/// The finding on a radio whose RF pins are all unconnected
fn open(cx: &Ctx, radio: &Radio) -> Option<Finding> {
    let b = cx.board();
    let needs_antenna = radio.build == Build::Chip || radio.antenna() == Some(ModuleAntenna::Pin);
    // A no-connect flag on an MCU's RF pin says that its radio is not used
    let unused = cx.classes().get(radio.part).is_programmable()
        && radio.ports.iter().all(|p| b.pin(*p).no_connect);
    if !needs_antenna || unused {
        return None;
    }
    let names = pin_list(cx, &radio.ports);
    Some(
        cx.finding(&META)
            .pins(radio.ports.iter().copied())
            .message(format!(
                "{names} is not connected: no antenna, connector or load{}",
                harm(radio)
            ))
            .fact("RF port", names, radio.source())
            .fix("an antenna, a connector or a 50 Ω load; a no-connect flag on an MCU whose radio is never turned on")
            .build(),
    )
}

fn harm(radio: &Radio) -> &'static str {
    if radio.receive_only {
        ", so the receiver gets no signal"
    } else {
        ", and transmitting into an open can damage the power amplifier"
    }
}

/// Whether a resistor from `net` to ground terminates it
fn has_load(cx: &Ctx, net: NetId) -> bool {
    let range = cx.param(&META, "load_min")..=cx.param(&META, "load_max");
    cx.conduction().edges_at(net).any(|e| {
        cx.power().is_ground(e.far(net))
            && matches!(e.element, Element::Resistor(Some(ohms)) if range.contains(&ohms))
    })
}

/// A part to ground beside the path; an antenna or connector with a ground pin is none
fn is_shunt(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let grounded = b
        .part(part)
        .pins
        .iter()
        .filter_map(|p| b.pin(*p).net)
        .any(|n| cx.power().is_ground(n));
    grounded && !cx.classes().get(part).is_connector() && !is_antenna(cx, part)
}

inventory::submit!(Registered(&Rf9));

#[cfg(test)]
mod tests {
    #[test]
    fn radios_without_an_antenna() {
        // U1 open, U2 into a matching network that stops, U3 with its connector not fitted, U6 a module that needs an
        // antenna. Right or not judged: U4 (antenna), U5 (50 Ω load), U7 (antenna on the module), U8 (an MCU whose RF
        // pin is marked unused), U9 (a module without data), U10 (RF1 is a port pin). U11 reaches only a diode for
        // antenna lines.
        let found = crate::testing::fingerprints(&super::Rf9, "rf-9_open_ports");
        assert_eq!(
            found,
            [
                "RF-9:pin U1.4",
                "RF-9:pin U11.4",
                "RF-9:pin U2.4",
                "RF-9:pin U3.4",
                "RF-9:pin U6.3"
            ],
            "{found:?}"
        );
    }
}
