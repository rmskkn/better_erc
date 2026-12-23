//! `PAS-38` Inductor DCR current sensing without temperature compensation

use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::PartClass;
use erc_analysis::conduction::Element;
use erc_analysis::graph::{net_parts, net_pins, part_nets};
use erc_analysis::pins::PinUse;
use erc_model::{NetId, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Pas38;

static META: CheckMeta = CheckMeta {
    id: "PAS-38",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Pas38 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each inductor with a resistor and a capacitor in series across it whose middle a current-sense pin reads,
    /// and no thermistor around the controller
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power()
            .switching_nodes
            .iter()
            .filter_map(|node| Sensing::at(cx, *node))
            .filter(|s| !compensated(cx, s))
            .map(|s| finding(cx, &s))
            .collect()
    }
}

/// A controller that senses the current across the winding of an inductor
struct Sensing {
    inductor: PartId,
    /// The resistor and the capacitor across the inductor
    network: [PartId; 2],
    /// The net between them, and the one behind a resistor from it to the pin
    taps: BTreeSet<NetId>,
    controller: PartId,
    pin: PinId,
}

impl Sensing {
    fn at(cx: &Ctx, node: NetId) -> Option<Sensing> {
        let at_node: Vec<_> = cx.conduction().edges_at(node).collect();
        at_node
            .iter()
            .filter(|e| {
                e.element == Element::Inductor && cx.classes().get(e.part) == PartClass::Inductor
            })
            .find_map(|winding| {
                let output = winding.far(node);
                at_node
                    .iter()
                    .filter(|e| matches!(e.element, Element::Resistor(_)))
                    .find_map(|resistor| {
                        let tap = resistor.far(node);
                        if tap == output || cx.power().is_power_net(tap) {
                            return None;
                        }
                        let capacitor = cx.conduction().edges_at(tap).find(|e| {
                            matches!(e.element, Element::Capacitor(_))
                                && ends_at(cx, e.far(tap), output)
                        })?;
                        let taps = behind_resistors(cx, tap, node);
                        let pin = taps.iter().find_map(|net| sense_pin(cx, *net))?;
                        Some(Sensing {
                            inductor: winding.part,
                            network: [resistor.part, capacitor.part],
                            taps,
                            controller: cx.board().pin(pin).part,
                            pin,
                        })
                    })
            })
    }
}

/// Whether a net is the output, or a signal net behind one resistor from it: the filter of the negative sense pin
fn ends_at(cx: &Ctx, net: NetId, output: NetId) -> bool {
    net == output
        || !cx.power().is_power_net(net)
            && cx
                .conduction()
                .edges_at(net)
                .any(|e| matches!(e.element, Element::Resistor(_)) && e.far(net) == output)
}

/// `tap` and the signal nets one resistor away from it, the switching node left out
fn behind_resistors(cx: &Ctx, tap: NetId, node: NetId) -> BTreeSet<NetId> {
    let mut nets: BTreeSet<NetId> = cx
        .conduction()
        .edges_at(tap)
        .filter(|e| matches!(e.element, Element::Resistor(_)))
        .map(|e| e.far(tap))
        .filter(|far| *far != node && !cx.power().is_power_net(*far))
        .collect();
    nets.insert(tap);
    nets
}

fn sense_pin(cx: &Ctx, net: NetId) -> Option<PinId> {
    net_pins(cx.board(), net).find(|pin| {
        let part = cx.board().pin(*pin).part;
        cx.fitted(part)
            && cx.classes().get(part).is_ic()
            && cx.pins().what(*pin) == Some(PinUse::Sense)
    })
}

/// Whether a thermistor is in the network or on any signal of the controller, or the controller has a pin for a
/// temperature that is connected
fn compensated(cx: &Ctx, s: &Sensing) -> bool {
    let b = cx.board();
    let mut nets: Vec<NetId> = part_nets(b, s.controller)
        .into_iter()
        .filter(|n| !cx.power().is_power_net(*n))
        .collect();
    nets.extend(&s.taps);
    let thermistor = net_parts(b, &nets)
        .into_iter()
        .any(|p| cx.fitted(p) && matches!(cx.classes().get(p), PartClass::Thermistor { .. }));
    let reads = cx
        .pins()
        .of_part(cx.view(), s.controller, |u| u == PinUse::Thermistor)
        .any(|pin| {
            b.pin(pin)
                .net
                .is_some_and(|net| net_pins(b, net).count() > 1)
        });
    thermistor || reads
}

fn finding(cx: &Ctx, s: &Sensing) -> Finding {
    let b = cx.board();
    let name = &b.part(s.inductor).designator;
    let who = &b.part(s.controller).designator;
    let pin = pin_list(cx, &[s.pin]);
    let network = designators(cx, s.network);
    cx.finding(&META)
        .parts([s.inductor, s.controller])
        .related_parts(s.network)
        .related_pins([s.pin])
        .message(format!(
            "{pin} reads the current of {name} across its winding, through {network}, and {who} has no thermistor to correct it: copper gains about 0.4 % of resistance per kelvin, and the current limit falls as much when {name} warms up",
        ))
        .fact(
            "current sensing",
            format!("{network} across {name}, into {pin}"),
            Provenance::Derived {
                rule: "a resistor and a capacitor in series across the inductor, and a sense pin between them"
                    .to_owned(),
            },
        )
        .fix("the thermistor network that the controller's datasheet gives for DCR sensing, or a sense resistor in series with the inductor")
        .build()
}

inventory::submit!(Registered(&Pas38));

#[cfg(test)]
mod tests {
    #[test]
    fn sensing_across_the_winding() {
        // U1 senses across the winding of L1, U5 across that of L5 with a resistor in the negative line too. Right: U2 (a thermistor in the network), U3 (a sense resistor), U4
        // (the network across L4 feeds a ripple into the feedback pin)
        let found = crate::testing::fingerprints(&super::Pas38, "pas-38_dcr_sensing");
        assert_eq!(
            found,
            ["PAS-38:part L1|part U1", "PAS-38:part L5|part U5"],
            "{found:?}"
        );
    }
}
