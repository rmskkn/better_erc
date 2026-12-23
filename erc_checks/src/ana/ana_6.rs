//! `ANA-6` Op-amp input outside its common-mode range

use super::ana_amp_levels::{
    DcLevel, ROUNDING, datasheet, dc_level, figure_max, is_used, rail_end, rail_range, supplies,
    with_rails,
};
use super::{connected, units};
use crate::meta::*;
use crate::text::{and_list, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, PinId, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Ana6;

static META: CheckMeta = CheckMeta {
    id: "ANA-6",
    category: "ANA",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "clamp_margin",
            default: 0.5,
            unit: "V",
            doc: "how far beyond the supply an input may be before its clamp diodes conduct: with no resistor in front of it, such an input is ANA-8's",
            choices: &[],
        },
        Param {
            name: "clamp_resistor",
            default: 1.0,
            unit: "ohm",
            doc: "the resistance below which nothing limits the current into those diodes",
            choices: &[],
        },
    ],
};

/// How an input leaves the common-mode range
pub(super) struct Outside {
    level: DcLevel,
    /// The end of the range
    limit: f64,
    /// The supply the limit refers to, at `supply_volts`
    supply: NetId,
    supply_volts: f64,
    /// Beyond the positive end, not the negative one
    above: bool,
    /// How far the range ends inside that supply; negative where it goes beyond it
    room: f64,
    doc: String,
}

impl Outside {
    fn excess(&self) -> f64 {
        (self.level.volts - self.limit).abs()
    }
}

impl Check for Ana6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The inputs of the op-amps with a common-mode range in the part data, against the level that rails and resistors
    /// set there. An input that the feedback holds follows the other one, and an unused channel has no signal.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut found: BTreeMap<(PartId, NetId), (Outside, Vec<PinId>)> = BTreeMap::new();
        for unit in units(cx, PartClass::Opamp) {
            if !is_used(cx, &unit) {
                continue;
            }
            for pin in [unit.inp, unit.inn].into_iter().flatten() {
                let (Some(net), Some(outside)) =
                    (connected(cx, Some(pin)), outside(cx, unit.part, pin))
                else {
                    continue;
                };
                if !is_clamped_hard(cx, &outside) {
                    found
                        .entry((unit.part, net))
                        .or_insert_with(|| (outside, Vec::new()))
                        .1
                        .push(pin);
                }
            }
        }
        found
            .into_iter()
            .map(|((part, _), (outside, pins))| finding(cx, part, &outside, &pins))
            .collect()
    }
}

/// How the level at an op-amp's input leaves the common-mode range, at the supply voltage where it is worst
pub(super) fn outside(cx: &Ctx, part: PartId, pin: PinId) -> Option<Outside> {
    let entry = cx.part_data().get(part)?;
    let net = connected(cx, Some(pin))?;
    let (positive, negative) = supplies(cx, part)?;
    let ends = [
        ("in_headroom", positive, true),
        ("in_footroom", negative, false),
    ];
    ends.into_iter()
        .filter_map(|(key, supply, above)| {
            let (room, doc) = figure_max(entry, key)?;
            let (low, high) = rail_range(cx, supply)?;
            Some([low, high].map(|supply_volts| {
                let volts = |n: NetId| rail_end(cx, n, above, (supply, supply_volts));
                let level = dc_level(cx, net, pin, &volts)?;
                let limit = if above {
                    supply_volts - room
                } else {
                    supply_volts + room
                };
                let beyond = if above {
                    level.volts - limit
                } else {
                    limit - level.volts
                };
                (beyond > ROUNDING).then(|| Outside {
                    level,
                    limit,
                    supply,
                    supply_volts,
                    above,
                    room,
                    doc: doc.to_owned(),
                })
            }))
        })
        .flatten()
        .flatten()
        .max_by(|a, b| a.excess().total_cmp(&b.excess()))
}

/// Whether the input is so far beyond the supply, with nothing to limit the current, that `ANA-8` reports it
fn is_clamped_hard(cx: &Ctx, outside: &Outside) -> bool {
    let beyond = if outside.above {
        outside.level.volts - outside.supply_volts
    } else {
        outside.supply_volts - outside.level.volts
    };
    outside.level.ohms < cx.param(&META, "clamp_resistor")
        && beyond > cx.param(&META, "clamp_margin")
}

fn finding(cx: &Ctx, part: PartId, outside: &Outside, pins: &[PinId]) -> Finding {
    let b = cx.board();
    let volts = |v: f64| format_si(v, Unit::Volt);
    let who = &b.part(part).designator;
    let from: Vec<&str> = outside
        .level
        .rails
        .iter()
        .map(|net| b.net(*net).name.as_str())
        .collect();
    let (side, end, figure) = if outside.above {
        ("above", "highest", "in_headroom")
    } else {
        ("below", "lowest", "in_footroom")
    };
    let mut rails: BTreeSet<NetId> = outside.level.rails.clone();
    rails.insert(outside.supply);
    let f = cx
        .finding(&META)
        .part(part)
        .pins(pins.iter().copied())
        .message(format!(
            "{} {} at {} from {}, {side} {}, the {end} level {who}'s inputs work at with {} at {}",
            pin_list(cx, pins),
            if pins.len() == 1 { "is" } else { "are" },
            volts(outside.level.volts),
            and_list(&from),
            volts(outside.limit),
            b.net(outside.supply).name,
            volts(outside.supply_volts),
        ));
    with_rails(cx, f, &rails)
        .fact(
            format!("{who} common-mode range"),
            format!(
                "ends {} {} the {} supply",
                volts(outside.room.abs()),
                if outside.room < 0.0 { "beyond" } else { "inside" },
                if outside.above { "positive" } else { "negative" },
            ),
            datasheet(&outside.doc),
        )
        .input("level", outside.level.volts)
        .input("supply", outside.supply_volts)
        .input(figure, outside.room)
        .fix("an op-amp with rail-to-rail inputs, a divider that brings the signal into the range, or another supply for the op-amp")
        .build()
}

inventory::submit!(Registered(&Ana6));

#[cfg(test)]
mod tests {
    #[test]
    fn inputs_outside_the_common_mode_range() {
        // On +3V3: U1 (up to 1.3 V) on +3V3, U2 (up to 2.3 V) at 2.5 V from half of a line of 0 to 5 V, and U7 (down
        // to -0.1 V) on a line of -1 to 1 V behind 10 kΩ. Right: the other channel of U1 at 1.06 V, U3 with
        // rail-to-rail inputs on +3V3, U4 on +5V, U5 unused. U6 straight on +12V is ANA-8's
        let found = crate::testing::fingerprints(&super::Ana6, "ana-6_common_mode_range");
        assert_eq!(
            found,
            [
                "ANA-6:part U1|pin U1.3",
                "ANA-6:part U2|pin U2.3",
                "ANA-6:part U7|pin U7.3"
            ],
            "{found:?}"
        );
    }
}
