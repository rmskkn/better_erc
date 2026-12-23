//! `ANA-14` Current sense amplifier common-mode rating below the bus it sits on

use super::analog_path::{joined, sense_amps, series_ohms};
use super::connected;
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::part_data::Level;
use erc_model::{Fact, NetId, PartId, PinId, Provenance, Unit};
use std::collections::BTreeMap;

pub struct Ana14;

static META: CheckMeta = CheckMeta {
    id: "ANA-14",
    category: "ANA",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_series",
        default: 1e3,
        unit: "ohm",
        doc: "the most resistance between the bus and a sense input: the shunt and a filter resistor",
        choices: &[],
    }],
};

/// The bus a sense input is on, above a limit of the input
struct Over {
    bus: NetId,
    volts: f64,
    source: Provenance,
    limit: f64,
    /// The absolute maximum, not the end of the common-mode range
    absolute: bool,
    doc: String,
}

impl Check for Ana14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The sense inputs of current-sense amplifiers with a voltage limit in the part data, against the highest voltage
    /// of the rail they reach through the shunt and filter resistors
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut found: BTreeMap<(PartId, NetId), (Over, Vec<PinId>)> = BTreeMap::new();
        for amp in sense_amps(cx) {
            for pin in [amp.pos, amp.neg] {
                if let Some(over) = over(cx, pin) {
                    found
                        .entry((amp.part, over.bus))
                        .or_insert_with(|| (over, Vec::new()))
                        .1
                        .push(pin);
                }
            }
        }
        found
            .into_iter()
            .map(|((part, _), (over, pins))| finding(cx, part, &over, &pins))
            .collect()
    }
}

/// The bus above the limit of a sense input. An input that also reaches a ground measures on the low side, or behind a
/// divider, and sees no more than a part of the bus.
fn over(cx: &Ctx, pin: PinId) -> Option<Over> {
    let net = connected(cx, Some(pin))?;
    let model = cx.pins().get(pin)?;
    let tree = cx.power_tree();
    let near = joined(cx, net, cx.param(&META, "max_series"), false, &series_ohms);
    if near.keys().any(|n| cx.power().is_ground(*n)) {
        return None;
    }
    let (bus, stated) = near
        .keys()
        .filter_map(|n| Some((*n, tree.voltage(*n)?)))
        .max_by(|a, b| a.1.value.0.max.total_cmp(&b.1.value.0.max))?;
    let volts = stated.value.0.max;
    let supply = model
        .supply
        .as_ref()
        .and_then(|net| tree.volts_max(net.value));
    let passed = |limit: Option<&Fact<Level>>, absolute: bool| {
        let limit = limit?;
        let highest = limit.value.volts(supply)?;
        (volts > highest).then(|| Over {
            bus,
            volts,
            source: stated.source.clone(),
            limit: highest,
            absolute,
            doc: limit.note.clone().unwrap_or_default(),
        })
    };
    passed(model.abs_max.as_ref(), true).or_else(|| passed(model.operating_max.as_ref(), false))
}

fn finding(cx: &Ctx, part: PartId, over: &Over, pins: &[PinId]) -> Finding {
    let b = cx.board();
    let who = &b.part(part).designator;
    let bus = &b.net(over.bus).name;
    let volts = format_si(over.volts, Unit::Volt);
    let limit = format_si(over.limit, Unit::Volt);
    let (article, what, harm) = if over.absolute {
        ("an", "absolute maximum", "the inputs are damaged")
    } else {
        ("a", "common-mode maximum", "the reading is wrong")
    };
    cx.finding(&META)
        .part(part)
        .net(over.bus)
        .related_pins(pins.iter().copied())
        .message(format!(
            "{who} senses the current of {bus}, up to {volts}, with {article} {what} of {limit} at {}: {harm}",
            pin_list(cx, pins)
        ))
        .fact(format!("{bus} highest voltage"), &volts, over.source.clone())
        .fact(
            format!("{who} {what}"),
            &limit,
            Provenance::Datasheet {
                doc: over.doc.clone(),
            },
        )
        .input("bus", over.volts)
        .input("limit", over.limit)
        .fix("a sense amplifier of a higher voltage class, or a shunt on the low side")
        .build()
}

inventory::submit!(Registered(&Ana14));

#[cfg(test)]
mod tests {
    #[test]
    fn amplifiers_below_their_bus() {
        // U1 (26 V) on +48V; U2 (26 V) on +48V behind filter resistors; U3 (80 V, 90 V absolute) on VMOTOR, up to 85 V.
        // Right: U4 (80 V) on +48V, U5 (26 V) on +12V, U6 (26 V) at a shunt to ground below a load on +48V
        let found = crate::testing::fingerprints(&super::Ana14, "ana-14_common_mode");
        assert_eq!(
            found,
            [
                "ANA-14:net +48V|part U1",
                "ANA-14:net +48V|part U2",
                "ANA-14:net /VMOTOR|part U3"
            ],
            "{found:?}"
        );
    }
}
