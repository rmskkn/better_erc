//! `BAT-7` Fuel gauge sense resistor not in the leg the gauge expects

use crate::ana::{connected, shunts};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS};
use erc_analysis::graph::net_parts;
use erc_analysis::pins::named_pins;
use erc_model::part_data::{FuelGauge, SenseLeg};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Bat7;

/// The most pins of a connector taken for the one of a battery: its two leads and two more lines
const MAX_BATTERY_PLUG_PINS: usize = 4;

static META: CheckMeta = CheckMeta {
    id: "BAT-7",
    category: "BAT",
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
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "max_shunt",
            default: 1.0,
            unit: "ohm",
            doc: "a resistor below this between the two sense inputs is the sense resistor",
            choices: &[],
        },
        Param {
            name: "max_filter",
            default: 1e3,
            unit: "ohm",
            doc: "the largest filter resistor between the sense resistor and a sense input",
            choices: &[],
        },
    ],
};

/// The sense resistors of a gauge, several in parallel, with the net at each end
struct Sense {
    parts: BTreeSet<PartId>,
    /// The end that the gauge's battery-side input is on
    battery_end: NetId,
    load_end: NetId,
}

impl Check for Bat7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Every gauge whose datasheet names the leg of its sense resistor: the resistor found in the other leg, else
    /// with the battery at the end of the wrong input. A resistor whose leg cannot be told is left alone.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for (part, entry) in &cx.part_data().entries {
            let Some(gauge) = &entry.data.fuel_gauge else {
                continue;
            };
            if !cx.fitted(*part) {
                continue;
            }
            let pin = |name: &String| {
                named_pins(cx.view(), *part, std::slice::from_ref(name))
                    .into_iter()
                    .next()
            };
            let (Some(battery), Some(load)) = (pin(&gauge.battery_pin), pin(&gauge.load_pin))
            else {
                continue;
            };
            let Some(sense) = sense(cx, battery, load) else {
                continue;
            };
            let Some(leg) = leg(cx, &sense) else {
                continue;
            };
            let wrong_leg = leg != gauge.leg;
            if wrong_leg || battery_at_load_end(cx, *part, &sense) {
                out.push(finding(
                    cx,
                    *part,
                    gauge,
                    [battery, load],
                    &sense,
                    wrong_leg,
                ));
            }
        }
        out
    }
}

/// The nets a sense input reads: its own, and those behind one filter resistor
fn inputs(cx: &Ctx, pin: PinId) -> BTreeSet<NetId> {
    let Some(net) = connected(cx, Some(pin)) else {
        return BTreeSet::new();
    };
    let mut out = BTreeSet::from([net]);
    if cx.power().is_power_net(net) {
        return out;
    }
    let filter = cx.param(&META, "max_shunt")..=cx.param(&META, "max_filter");
    let far = cx.conduction().edges_at(net).filter(|e| match e.element {
        Element::Short => true,
        Element::Resistor(ohms) => ohms.is_some_and(|r| r == 0.0 || filter.contains(&r)),
        _ => false,
    });
    out.extend(far.map(|e| e.far(net)));
    out
}

/// The sense resistors between the two inputs; `None` without one, or when they do not all lie the same way round
fn sense(cx: &Ctx, battery: PinId, load: PinId) -> Option<Sense> {
    let (battery, load) = (inputs(cx, battery), inputs(cx, load));
    let mut parts = BTreeSet::new();
    let mut ends = BTreeSet::new();
    for (part, x, y) in shunts(cx, cx.param(&META, "max_shunt")) {
        for (one, other) in [(x, y), (y, x)] {
            if battery.contains(&one) && load.contains(&other) {
                parts.insert(part);
                ends.insert((one, other));
            }
        }
    }
    let mut ends = ends.into_iter();
    let (Some((battery_end, load_end)), None) = (ends.next(), ends.next()) else {
        return None;
    };
    Some(Sense {
        parts,
        battery_end,
        load_end,
    })
}

/// The nets joined to one end of the sense resistors without them, a pack's FETs, fuse and connector filter included
fn joined(cx: &Ctx, sense: &Sense, end: NetId) -> BTreeSet<NetId> {
    let pass = |l: &Link| {
        !sense.parts.contains(&l.part)
            && match l.kind {
                LinkKind::Resistor => l.ohms.is_some_and(|r| r <= MAX_FEED_OHMS),
                LinkKind::Diode | LinkKind::Inductor => false,
                _ => true,
            }
    };
    cx.feeds().region([end], &pass).into_keys().collect()
}

/// The leg the resistor is in: the return with an end on a ground, the positive lead with an end that supplies a
/// part. `None` where neither shows.
fn leg(cx: &Ctx, sense: &Sense) -> Option<SenseLeg> {
    let ends = [sense.battery_end, sense.load_end];
    if ends.iter().any(|n| cx.power().is_ground(*n)) {
        return Some(SenseLeg::LowSide);
    }
    let loads = &cx.power_tree().loads;
    ends.iter()
        .flat_map(|end| joined(cx, sense, *end))
        .any(|net| loads.get(&net).is_some_and(|pins| !pins.is_empty()))
        .then_some(SenseLeg::HighSide)
}

/// Whether the battery is at the end of the load-side input: a battery part at that end alone, or without any a small
/// connector there alone
fn battery_at_load_end(cx: &Ctx, gauge: PartId, sense: &Sense) -> bool {
    let b = cx.board();
    let at = |end: NetId| -> BTreeSet<PartId> {
        let nets: Vec<NetId> = joined(cx, sense, end).into_iter().collect();
        let mut parts = net_parts(b, &nets);
        parts.retain(|p| *p != gauge && cx.fitted(*p));
        parts
    };
    let (battery_end, load_end) = (at(sense.battery_end), at(sense.load_end));
    let is_cell = |p: &PartId| cx.classes().get(*p) == PartClass::Battery;
    let is_plug = |p: &PartId| {
        cx.classes().get(*p).is_connector() && b.part(*p).pins.len() <= MAX_BATTERY_PLUG_PINS
    };
    let cells = [&battery_end, &load_end].map(|parts| parts.iter().any(is_cell));
    if cells != [false, false] {
        return cells == [false, true];
    }
    let any_plug = battery_end
        .iter()
        .any(|p| cx.classes().get(*p).is_connector());
    !any_plug && load_end.iter().any(is_plug)
}

fn describe(leg: SenseLeg) -> &'static str {
    match leg {
        SenseLeg::HighSide => "the positive lead of the battery",
        SenseLeg::LowSide => "the return of the battery",
    }
}

fn finding(
    cx: &Ctx,
    part: PartId,
    gauge: &FuelGauge,
    pins: [PinId; 2],
    sense: &Sense,
    wrong_leg: bool,
) -> Finding {
    let b = cx.board();
    let name = &b.part(part).designator;
    let who = designators(cx, sense.parts.iter().copied());
    let battery_end = &b.net(sense.battery_end).name;
    let load_end = &b.net(sense.load_end).name;
    let (battery_pin, load_pin) = (&gauge.battery_pin, &gauge.load_pin);
    let expected = describe(gauge.leg);
    let (message, fix) = if wrong_leg {
        let found = describe(match gauge.leg {
            SenseLeg::HighSide => SenseLeg::LowSide,
            SenseLeg::LowSide => SenseLeg::HighSide,
        });
        (
            format!(
                "the sense resistor {who} of {name} is in {found}, between {battery_end} and {load_end}, and the gauge measures in {expected}"
            ),
            format!(
                "move the resistor to {expected}, with {battery_pin} at the end of the battery and {load_pin} at the other"
            ),
        )
    } else {
        (
            format!(
                "{name} has its sense inputs swapped: the battery is at the {load_pin} end of {who}, on {load_end}, and {battery_pin} is on the side of {battery_end}"
            ),
            format!(
                "exchange the two lines: {battery_pin} to the end of {who} at the battery, {load_pin} to the other"
            ),
        )
    };
    cx.finding(&META)
        .part(part)
        .parts(sense.parts.iter().copied())
        .related_nets([sense.battery_end, sense.load_end])
        .related_pins(pins)
        .message(message)
        .fact(
            format!("{name} sense resistor"),
            format!("in {expected}, {battery_pin} at the battery"),
            Provenance::Datasheet {
                doc: gauge.doc.clone(),
            },
        )
        .fix(fix)
        .build()
}

inventory::submit!(Registered(&Bat7));

#[cfg(test)]
mod tests {
    #[test]
    fn sense_resistor_and_leg() {
        // U1 is a high-side gauge with R1 in the return, U2 a high-side gauge with its inputs swapped, U3 a low-side
        // gauge with R3 in the positive lead. Right: U4 (high side) and U5 (low side, behind filter resistors)
        let found = crate::testing::fingerprints(&super::Bat7, "bat-7_gauge_sense_leg");
        assert_eq!(
            found,
            [
                "BAT-7:part R1|part U1",
                "BAT-7:part R2|part U2",
                "BAT-7:part R3|part U3",
            ],
            "{found:?}"
        );
    }
}
