//! `ANA-18` No low-pass filter between a long cable and an ADC

use super::adc_levels::{may_be_analog, stated_analog};
use super::analog_path::{adc_inputs, joined, series_ohms};
use super::{connected, units};
use crate::conn::conn_12_rating::connector_fact;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Ana18;

static META: CheckMeta = CheckMeta {
    id: "ANA-18",
    category: "ANA",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::Project("connectors.cable_length"),
    ],
    overlaps: &[],
    params: &[Param {
        name: "cable_min",
        default: 1.0,
        unit: "m",
        doc: "the cable length from which it picks up noise worth a filter",
        choices: &[],
    }],
};

/// What a contact's signal reaches through series parts and op-amps
struct Reached {
    nets: BTreeSet<NetId>,
    /// The op-amps on the way: with one, the signal is analog for sure
    amps: BTreeSet<PartId>,
}

impl Check for Ana18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The connectors that the project gives a long cable: their contacts that reach an ADC input through series
    /// parts and op-amps, with no capacitor on any net of the way
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let least = cx.param(&META, "cable_min");
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            if !cx.classes().get(part).is_connector() {
                continue;
            }
            let name = &b.part(part).designator;
            let facts = cx.config().connectors.get(name);
            let long = facts
                .and_then(|f| f.cable_length)
                .filter(|metres| *metres >= least);
            let Some(metres) = long else { continue };
            let contacts: BTreeSet<NetId> = b
                .part(part)
                .pins
                .iter()
                .filter_map(|pin| connected(cx, Some(*pin)))
                .filter(|net| !cx.power().is_power_net(*net))
                .collect();
            let mut inputs: BTreeSet<PinId> = BTreeSet::new();
            let mut nets = BTreeSet::new();
            let mut amps = BTreeSet::new();
            for net in contacts {
                let reached = reached(cx, net);
                let read = unfiltered_inputs(cx, &reached);
                if !read.is_empty() {
                    inputs.extend(read);
                    nets.insert(net);
                    amps.extend(reached.amps);
                }
            }
            if inputs.is_empty() {
                continue;
            }
            let pins: Vec<PinId> = inputs.into_iter().collect();
            let through = if amps.is_empty() {
                String::new()
            } else {
                format!(" through {}", designators(cx, amps.iter().copied()))
            };
            out.push(
                cx.finding(&META)
                    .part(part)
                    .pins(pins.iter().copied())
                    .related_nets(nets)
                    .related_parts(amps.iter().copied())
                    .message(format!(
                        "the signal of {name} reaches {}{through} with no capacitor on the way: the noise that {metres} m of cable picks up above half the sample rate folds into the reading",
                        pin_list(cx, &pins)
                    ))
                    .fact(
                        format!("{name} cable length"),
                        format!("{metres} m"),
                        connector_fact(cx, part, "cable_length"),
                    )
                    .input("cable length", metres)
                    .fact(
                        "long cable",
                        format!("{least} m"),
                        cx.param_source(&META, "cable_min"),
                    )
                    .fix("an RC in front of the ADC with its corner below half the sample rate")
                    .candidate()
                    .build(),
            );
        }
        out
    }
}

fn reached(cx: &Ctx, contact: NetId) -> Reached {
    let amps = units(cx, PartClass::Opamp);
    let mut found = Reached {
        nets: BTreeSet::new(),
        amps: BTreeSet::new(),
    };
    let mut open = vec![contact];
    while let Some(net) = open.pop() {
        if found.nets.contains(&net) {
            continue;
        }
        let joined: BTreeSet<NetId> = joined(cx, net, f64::INFINITY, false, &series_ohms)
            .into_keys()
            .filter(|n| !cx.power().is_power_net(*n))
            .collect();
        for amp in &amps {
            let reads = [amp.inn, amp.inp]
                .into_iter()
                .filter_map(|pin| connected(cx, pin))
                .any(|n| joined.contains(&n));
            if let Some(output) = connected(cx, amp.out).filter(|_| reads) {
                found.amps.insert(amp.part);
                open.push(output);
            }
        }
        found.nets.extend(joined);
    }
    found
}

/// The ADC inputs on the nets, none when a capacitor on any of them may be the filter
fn unfiltered_inputs(cx: &Ctx, reached: &Reached) -> BTreeSet<PinId> {
    let filtered = reached.nets.iter().any(|net| {
        cx.conduction()
            .edges_at(*net)
            .any(|e| matches!(e.element, Element::Capacitor(_)))
    });
    if filtered {
        return BTreeSet::new();
    }
    let b = cx.board();
    reached
        .nets
        .iter()
        .flat_map(|net| adc_inputs(cx, *net))
        .map(|input| input.pin)
        .filter(|pin| b.pin(*pin).net.is_some_and(|n| reached.nets.contains(&n)))
        // An MCU pin that only could be an ADC input may read a digital signal
        .filter(|pin| {
            stated_analog(cx, *pin).is_some()
                || (!reached.amps.is_empty() && may_be_analog(cx, *pin))
        })
        .collect()
}

inventory::submit!(Registered(&Ana18));

#[cfg(test)]
mod tests {
    #[test]
    fn unfiltered_cables() {
        // J1 with 3 m of cable: AIN0 of U1 directly and AIN1 through a follower. Right or not judged: J2 (an RC on
        // each line), J3 (no cable stated), J4 (0.2 m)
        let found = crate::testing::fingerprints(&super::Ana18, "ana-18_cable_filters");
        assert_eq!(found, ["ANA-18:part J1|pin U1.1|pin U1.2"], "{found:?}");
    }
}
