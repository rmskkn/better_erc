//! `CONN-3` Unipolar protector on a bipolar signal

use super::protect::{Below, Clamp, Way, clamps, goes_below, joined, named, net_names, way};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Conn3;

static META: CheckMeta = CheckMeta {
    id: "CONN-3",
    category: "CONN",
    severity: Severity::Error,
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
    params: &[Param {
        name: "series_max",
        default: 1000.0,
        unit: "ohm",
        doc: "the series resistance up to which a protector still loads the line: a filter or damping resistor, not a divider",
        choices: &[],
    }],
};

/// What makes a line bipolar: a transceiver, or a net whose range the project states
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Cause {
    Transceiver(PartId),
    Net(NetId),
}

fn finding(cx: &Ctx, below: &Below, found: &BTreeSet<Clamp>) -> Finding {
    let b = cx.board();
    let volts = |v: f64| format_si(v, Unit::Volt);
    let parts: BTreeSet<PartId> = found.iter().map(|c| c.part).collect();
    let nets: BTreeSet<NetId> = found.iter().map(|c| c.line).collect();
    let mut f = cx
        .finding(&META)
        .parts(parts.iter().copied())
        .related_nets(nets.iter().copied());
    let why = match below {
        Below::Bus(bus, pin) => {
            let part = b.pin(*pin).part;
            f = f.part(part).related_pins([*pin]);
            format!(
                "a line of the {} bus of {}, which goes below ground",
                bus.name(),
                designators(cx, [part])
            )
        }
        Below::Stated(net, range) => {
            f = f.related_nets([*net]).fact(
                format!("range of {}", b.net(*net).name),
                format!("{} to {}", volts(range.value.0), volts(range.value.1)),
                range.source.clone(),
            );
            format!(
                "a signal from {} to {}",
                volts(range.value.0),
                volts(range.value.1)
            )
        }
    };
    let side = if found.iter().all(|c| c.reversed) {
        "above"
    } else {
        "below"
    };
    let (verb, line) = if parts.len() == 1 {
        ("conducts", "on")
    } else {
        ("conduct", "each on")
    };
    for part in &parts {
        if let Some(way) = way(cx, *part) {
            f = f.fact(
                format!("direction of {}", b.part(*part).designator),
                "one way",
                way.source,
            );
        }
    }
    f.message(format!(
        "{} {verb} from a diode drop {side} ground, {line} {why}: the clamp cuts that half of the signal off on {}",
        named(cx, &parts),
        net_names(cx, &nets),
    ))
    .fix("a bidirectional protector with a standoff voltage above the range of the signal on both sides")
    .build()
}

impl Check for Conn3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The TVS and zener diodes from a line to ground that conduct one way, on a line that a CAN, RS-485 or RS-232
    /// transceiver drives or receives, or whose range in the project file has both signs: one finding per
    /// transceiver or net
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let series_max = cx.param(&META, "series_max");
        let mut by_cause: BTreeMap<Cause, (Below, BTreeSet<Clamp>)> = BTreeMap::new();
        for clamp in clamps(cx) {
            if way(cx, clamp.part).is_none_or(|w| w.value != Way::OneWay) {
                continue;
            }
            let Some(below) = goes_below(cx, &joined(cx, clamp.line, series_max)) else {
                continue;
            };
            let cause = match &below {
                Below::Bus(_, pin) => Cause::Transceiver(b.pin(*pin).part),
                Below::Stated(net, _) => Cause::Net(*net),
            };
            by_cause
                .entry(cause)
                .or_insert_with(|| (below, BTreeSet::new()))
                .1
                .insert(clamp);
        }
        by_cause
            .values()
            .map(|(below, found)| finding(cx, below, found))
            .collect()
    }
}

inventory::submit!(Registered(&Conn3));

#[cfg(test)]
mod tests {
    #[test]
    fn one_way_on_a_bus() {
        // D1 and D2 on CAN, D3 on an RS-485 line behind 10 Ω, D4 on a line the project file gives ±10 V. Quiet: D5
        // and D6 (bidirectional, on CAN), D7 (on a logic line). D9 to D12 are on RS-232 lines, two of them on pins
        // named TX1OUT and RX1IN.
        let found = crate::testing::fingerprints(&super::Conn3, "conn-3_one_way_on_bus");
        assert_eq!(
            found,
            [
                "CONN-3:part D10|part D11|part D12|part D9|part U5",
                "CONN-3:part D1|part D2|part U1",
                "CONN-3:part D3|part U2",
                "CONN-3:part D4",
            ],
            "{found:?}"
        );
    }
}
