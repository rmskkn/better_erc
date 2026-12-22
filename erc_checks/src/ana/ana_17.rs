//! `ANA-17` Ratiometric sensor excited from a different source than the ADC's reference

use super::analog_path::{AdcInput, adc_inputs, joined, series_ohms};
use super::connected;
use super::supply_span::tolerant;
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::power_tree::VoltageBy;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Ana17;

static META: CheckMeta = CheckMeta {
    id: "ANA-17",
    category: "ANA",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PinFunctions,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_filter",
        default: 100.0,
        unit: "ohm",
        doc: "the most resistance of a filter between the sensor's supply and the reference pin",
        choices: &[],
    }],
};

/// A sensor whose output is a share of its supply
struct Sensor {
    part: PartId,
    kind: &'static str,
    tap: NetId,
    supply: NetId,
    resistors: BTreeSet<PartId>,
}

impl Check for Ana17 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The thermistor dividers and potentiometers between a rail and ground that an ADC input reads: the rail against
    /// the net of the ADC's reference pin, filters and load switches between them passed
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            let Some(sensor) = thermistor(cx, part).or_else(|| potentiometer(cx, part)) else {
                continue;
            };
            let supply = sources(cx, sensor.supply);
            let mut by_reference: BTreeMap<NetId, Vec<AdcInput>> = BTreeMap::new();
            for input in adc_inputs(cx, sensor.tap) {
                let reference = input.reference_net;
                if sources(cx, reference).is_disjoint(&supply) {
                    by_reference.entry(reference).or_default().push(input);
                }
            }
            out.extend(
                by_reference
                    .iter()
                    .map(|(reference, inputs)| finding(cx, &sensor, *reference, inputs)),
            );
        }
        out
    }
}

/// The nets that move with a rail: those behind filters, and the rail in front of a load switch
fn sources(cx: &Ctx, net: NetId) -> BTreeSet<NetId> {
    let max_filter = cx.param(&META, "max_filter");
    let mut found = BTreeSet::new();
    let mut todo = vec![net];
    while let Some(next) = todo.pop() {
        for near in joined(cx, next, max_filter, true, &series_ohms).into_keys() {
            if cx.power().is_ground(near) || !found.insert(near) {
                continue;
            }
            if let Some(VoltageBy::Passed(from)) = cx.power_tree().voltage(near).map(|f| f.value.1)
            {
                todo.push(from);
            }
        }
    }
    found
}

/// A two-pin thermistor with a resistor, one on a rail and the other on ground
fn thermistor(cx: &Ctx, part: PartId) -> Option<Sensor> {
    let b = cx.board();
    let power = cx.power();
    if !cx.classes().get(part).is_thermistor() {
        return None;
    }
    let [one, two] = b.part(part).pins.as_slice() else {
        return None;
    };
    let (one, two) = (connected(cx, Some(*one))?, connected(cx, Some(*two))?);
    let (tap, end) = match (power.is_power_net(one), power.is_power_net(two)) {
        (false, true) => (one, two),
        (true, false) => (two, one),
        _ => return None,
    };
    let mut resistors = BTreeSet::new();
    let mut rails = BTreeSet::new();
    let mut grounded = power.is_ground(end);
    if !grounded {
        rails.insert(end);
    }
    for edge in cx.conduction().edges_at(tap) {
        let far = edge.far(tap);
        let is_resistor = matches!(edge.element, Element::Resistor(_));
        if edge.part == part || !is_resistor || !power.is_power_net(far) {
            continue;
        }
        resistors.insert(edge.part);
        if power.is_ground(far) {
            grounded = true;
        } else {
            rails.insert(far);
        }
    }
    let supply = only(rails).filter(|_| grounded)?;
    Some(Sensor {
        part,
        kind: "thermistor",
        tap,
        supply,
        resistors,
    })
}

/// A potentiometer with one end on a rail, one on ground and the wiper on a signal
fn potentiometer(cx: &Ctx, part: PartId) -> Option<Sensor> {
    let b = cx.board();
    let power = cx.power();
    let p = b.part(part);
    let named = tolerant(b, part, &["potentiometer", "trimmer"])
        || p.lib_id.to_lowercase().contains("potentiometer");
    let [x, y, z] = p.pins.as_slice() else {
        return None;
    };
    if !named || cx.classes().get(part) != PartClass::Resistor {
        return None;
    }
    let (mut rails, mut taps, mut grounds) = (BTreeSet::new(), BTreeSet::new(), 0);
    for pin in [x, y, z] {
        let net = connected(cx, Some(*pin))?;
        if power.is_ground(net) {
            grounds += 1;
        } else if power.is_rail(net) {
            rails.insert(net);
        } else {
            taps.insert(net);
        }
    }
    if grounds != 1 {
        return None;
    }
    Some(Sensor {
        part,
        kind: "potentiometer",
        tap: only(taps)?,
        supply: only(rails)?,
        resistors: BTreeSet::new(),
    })
}

fn only(nets: BTreeSet<NetId>) -> Option<NetId> {
    let mut nets = nets.into_iter();
    match (nets.next(), nets.next()) {
        (Some(net), None) => Some(net),
        _ => None,
    }
}

fn finding(cx: &Ctx, sensor: &Sensor, reference: NetId, inputs: &[AdcInput]) -> Finding {
    let b = cx.board();
    let name = &b.part(sensor.part).designator;
    let supply = &b.net(sensor.supply).name;
    let reference_name = &b.net(reference).name;
    let pins: Vec<PinId> = inputs.iter().map(|i| i.pin).collect();
    let reference_pins: BTreeSet<PinId> = inputs.iter().map(|i| i.reference).collect();
    cx.finding(&META)
        .part(sensor.part)
        .pins(pins.iter().copied())
        .related_nets([sensor.supply, reference])
        .related_parts(sensor.resistors.iter().copied())
        .related_pins(reference_pins)
        .message(format!(
            "the {} {name} is fed from {supply}, and {} measures it against {reference_name}: a change between the two reads as a change of the sensor",
            sensor.kind,
            pin_list(cx, &pins)
        ))
        .fact(
            format!("{name} class"),
            sensor.kind,
            cx.classes().fact(sensor.part).source.clone(),
        )
        .fix(format!(
            "feed the sensor from {reference_name}, buffered if the reference cannot give the current, or measure {supply} too"
        ))
        .build()
}

inventory::submit!(Registered(&Ana17));

#[cfg(test)]
mod tests {
    #[test]
    fn sensors_and_references() {
        // The ADC of U1 measures against +2V5: TH1 and the potentiometer RV1 are fed from +3V3, TH3 is on the high
        // side of its divider. Right: TH2 is fed from +2V5, TH4 through a ferrite from it, and TH5 reaches no ADC
        let found = crate::testing::fingerprints(&super::Ana17, "ana-17_ratiometric_sensors");
        assert_eq!(
            found,
            [
                "ANA-17:part RV1|pin U1.12",
                "ANA-17:part TH1|pin U1.11",
                "ANA-17:part TH3|pin U1.14"
            ],
            "{found:?}"
        );
    }
}
