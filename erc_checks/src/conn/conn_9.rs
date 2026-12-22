//! `CONN-9` Bipolar protector on a unipolar signal

use super::protect::{
    Clamp, Way, clamps, goes_below, held_at_ground, joined, named, net_names, stays_off, way,
};
use crate::meta::*;
use crate::rate::rate_11_supply::part_number;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, PinId, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Conn9;

static META: CheckMeta = CheckMeta {
    id: "CONN-9",
    category: "CONN",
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
    params: &[
        Param {
            name: "series_max",
            default: 100.0,
            unit: "ohm",
            doc: "the series resistance between the protector and the IC from which the pin's own clamp diode copes",
            choices: &[],
        },
        Param {
            name: "below_ground_max",
            default: 0.3,
            unit: "V",
            doc: "how far below ground an IC pin is taken to stand",
            choices: &[],
        },
    ],
};

/// Whether a pin says that its net stays at or above ground, and suffers below it: a supply pin of an IC on a rail, a
/// signal pin of an MCU, SoC, FPGA, logic IC or memory on another net
fn suffers(cx: &Ctx, net: NetId, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let class = cx.classes().get(part);
    if !cx.fitted(part) || !class.is_ic() {
        return false;
    }
    let what = cx.pins().what(pin);
    if cx.power().is_rail(net) {
        return what == Some(PinUse::Supply);
    }
    (class.is_programmable() || matches!(class, PartClass::Logic { .. } | PartClass::Memory { .. }))
        && !matches!(what, Some(PinUse::Supply | PinUse::Ground))
}

/// The IC pins behind a protector whose line nothing holds at ground; empty when its line may go below ground
fn unheld(cx: &Ctx, clamp: &Clamp) -> Vec<PinId> {
    let line = joined(cx, clamp.line, cx.param(&META, "series_max"));
    let own = BTreeSet::from([clamp.part]);
    let negative = |net: &NetId| cx.power_tree().volts(*net).is_some_and(|v| v < 0.0);
    if line.keys().any(negative)
        || goes_below(cx, &line).is_some()
        || line.keys().any(|n| held_at_ground(cx, *n, &own))
    {
        return Vec::new();
    }
    line.keys()
        .flat_map(|n| net_pins(cx.board(), *n).map(move |p| (*n, p)))
        .filter(|(net, pin)| suffers(cx, *net, *pin))
        .map(|(_, pin)| pin)
        .collect()
}

/// The protectors of one part number in front of the same ICs
#[derive(Default)]
struct Group {
    clamps: BTreeSet<Clamp>,
    pins: BTreeSet<PinId>,
}

fn finding(cx: &Ctx, group: &Group) -> Finding {
    let b = cx.board();
    let parts: BTreeSet<PartId> = group.clamps.iter().map(|c| c.part).collect();
    let nets: BTreeSet<NetId> = group.clamps.iter().map(|c| c.line).collect();
    let pins: Vec<PinId> = group.pins.iter().copied().collect();
    let below = cx.param(&META, "below_ground_max");
    let floor = parts.first().and_then(|p| stays_off(cx, *p));
    let up_to = match &floor {
        Some(floor) => format!(
            "down to {} below ground",
            format_si(floor.volts, Unit::Volt)
        ),
        None => "down to its breakdown voltage below ground".to_owned(),
    };
    let verb = if parts.len() == 1 { "stays" } else { "stay" };
    let mut f = cx
        .finding(&META)
        .parts(parts.iter().copied())
        .parts(pins.iter().map(|p| b.pin(*p).part))
        .related_nets(nets.iter().copied())
        .related_pins(pins.iter().copied())
        .message(format!(
            "{} on {} {verb} off {up_to}, while {} stand about {}: a negative pulse goes into the IC",
            named(cx, &parts),
            net_names(cx, &nets),
            pin_list(cx, &pins),
            format_si(-below, Unit::Volt),
        ))
        .fact(
            "lowest voltage an IC pin stands",
            format_si(-below, Unit::Volt),
            cx.param_source(&META, "below_ground_max"),
        );
    if let Some(floor) = &floor {
        f = f.fact("standoff voltage", floor.shown(), floor.source.clone());
    }
    for part in &parts {
        if let Some(way) = way(cx, *part) {
            f = f.fact(
                format!("direction of {}", b.part(*part).designator),
                "both ways",
                way.source,
            );
        }
    }
    f.fix("the unidirectional type of the same protector, cathode to the line: it conducts from a diode drop below ground")
        .build()
}

impl Check for Conn9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The bidirectional TVS diodes from a line to ground with a pin right behind them that shows that the line never
    /// goes below ground, and no diode that holds the line there: one finding per part number and group of ICs
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut groups: BTreeMap<(BTreeSet<PartId>, &str), Group> = BTreeMap::new();
        for clamp in clamps(cx) {
            if way(cx, clamp.part).is_none_or(|w| w.value != Way::BothWays) {
                continue;
            }
            let pins = unheld(cx, &clamp);
            if pins.is_empty() {
                continue;
            }
            let ics = pins.iter().map(|p| b.pin(*p).part).collect();
            let group = groups
                .entry((ics, part_number(cx, clamp.part)))
                .or_default();
            group.clamps.insert(clamp);
            group.pins.extend(pins);
        }
        groups.values().map(|g| finding(cx, g)).collect()
    }
}

inventory::submit!(Registered(&Conn9));

#[cfg(test)]
mod tests {
    #[test]
    fn two_way_on_logic() {
        // D1 and D2 in front of an MCU, D3 on the supply of a regulator. Quiet: D4 (one way), D5 (1 kΩ behind it), D6
        // (D7 beside it holds the line), D8 (CAN)
        let found = crate::testing::fingerprints(&super::Conn9, "conn-9_two_way_on_logic");
        assert_eq!(
            found,
            ["CONN-9:part D1|part D2|part U1", "CONN-9:part D3|part U2"],
            "{found:?}"
        );
    }
}
