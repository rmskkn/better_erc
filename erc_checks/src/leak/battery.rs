//! The rails a battery holds up in every power state: what the battery checks (`LEAK-5`, `LEAK-7`) start from

use crate::Ctx;
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS, SourceKind};
use erc_analysis::graph::part_nets;
use erc_analysis::power::RailKind;
use erc_model::class::RegulatorKind;
use erc_model::{NetId, PartClass, PartId};
use std::collections::BTreeMap;

/// Whether a battery's pin is its negative terminal
fn negative_pin(name: &str) -> bool {
    matches!(
        name.to_uppercase().as_str(),
        "-" | "B-" | "BAT-" | "BATT-" | "VBAT-" | "V-" | "N" | "NEG"
    )
}

/// Whether a rail's name says it sits behind a switch: `VBAT_SW`, `VBAT_SWITCHED`, `VBAT_OUT`
fn switched_name(name: &str) -> bool {
    name.rsplit('/')
        .next()
        .unwrap_or(name)
        .to_uppercase()
        .split(['_', '-', ' '])
        .any(|t| matches!(t, "SW" | "SWITCHED" | "OUT" | "LOAD"))
}

/// Whether a regulator (a battery charger left out) or a load switch puts its output on `net`
fn regulated(cx: &Ctx, net: NetId) -> bool {
    cx.feeds()
        .sources_on(net)
        .iter()
        .any(|s| match (s.kind, cx.classes().get(s.part)) {
            (
                SourceKind::Regulator,
                PartClass::Regulator {
                    kind: Some(RegulatorKind::Charger),
                },
            ) => false,
            (kind, _) => matches!(kind, SourceKind::Regulator | SourceKind::LoadSwitch),
        })
}

/// Whether a link always conducts: no switch, transistor or jumper, a resistor only up to [`MAX_FEED_OHMS`]
fn closed(link: &Link) -> bool {
    match link.kind {
        LinkKind::Ferrite
        | LinkKind::Inductor
        | LinkKind::Fuse
        | LinkKind::Diode
        | LinkKind::NetTie
        | LinkKind::Internal => true,
        LinkKind::Resistor => link.ohms.is_some_and(|r| r <= MAX_FEED_OHMS),
        LinkKind::Switch | LinkKind::Jumper | LinkKind::Transistor => false,
    }
}

/// Whether a link carries a battery's voltage on: [`closed`], with no end on a converter's switching node or a
/// regulator's output
fn conducts(cx: &Ctx, link: &Link) -> bool {
    closed(link)
        && [link.a, link.b]
            .iter()
            .all(|n| !cx.power().switching_nodes.contains(n) && !regulated(cx, *n))
}

/// Whether a rail that only its name calls a battery (`VBAT`, `+BATT`) is one the battery holds up: a connector or
/// a charger is on it; else nothing switches it and no regulator feeds it
fn held_up(cx: &Ctx, net: NetId) -> bool {
    let feeds = cx.feeds();
    if switched_name(&cx.board().net(net).name) || regulated(cx, net) || joins_regulated(cx, net) {
        return false;
    }
    let powered = feeds
        .sources_on(net)
        .iter()
        .any(|s| matches!(s.kind, SourceKind::Connector | SourceKind::Regulator));
    powered
        || !feeds.links_at(net).any(|l| {
            matches!(
                l.kind,
                LinkKind::Switch | LinkKind::Jumper | LinkKind::Transistor
            )
        })
}

/// Whether a part that conducts both ways joins `net` to a regulator's output: an MCU's `VBAT` pin tied to `+3V3`
/// through 0 Ω
fn joins_regulated(cx: &Ctx, net: NetId) -> bool {
    cx.feeds().links_at(net).any(|l| {
        let far = if l.a == net { l.b } else { l.a };
        l.kind != LinkKind::Diode
            && closed(l)
            && !cx.power().switching_nodes.contains(&far)
            && regulated(cx, far)
    })
}

/// The battery rails: the nets of the batteries' positive terminals, the rails named as a battery ([`held_up`]),
/// and the rails either reaches through parts that always conduct ([`conducts`]), each with the parts on the way
pub(crate) fn battery_rails(cx: &Ctx) -> BTreeMap<NetId, Vec<PartId>> {
    let b = cx.board();
    let power = cx.power();
    let feeds = cx.feeds();
    let terminal = |net: NetId| {
        feeds
            .sources_on(net)
            .iter()
            .any(|s| s.kind == SourceKind::Battery && !negative_pin(&b.pin(s.pin).name))
    };
    let mut starts: Vec<NetId> = feeds
        .sources
        .keys()
        .copied()
        .filter(|n| terminal(*n))
        .collect();
    starts.extend(
        power
            .rails
            .iter()
            .filter(|(n, r)| r.kind == RailKind::Battery && held_up(cx, **n))
            .map(|(n, _)| *n),
    );
    let mut rails = feeds.reach(starts, &|l: &Link| conducts(cx, l));
    rails.retain(|n, _| power.is_rail(*n) || terminal(*n));
    rails
}

/// The nets after each part of a series path from `start`, the path's end last
pub(crate) fn nets_along(cx: &Ctx, start: NetId, parts: &[PartId]) -> Vec<NetId> {
    let mut at = start;
    let mut out = Vec::with_capacity(parts.len());
    for part in parts {
        let next = part_nets(cx.board(), *part).into_iter().find(|n| *n != at);
        let Some(next) = next else { break };
        out.push(next);
        at = next;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switched_names() {
        for n in ["VBAT_SW", "/Power/VBAT_SWITCHED", "+BATT_OUT"] {
            assert!(switched_name(n), "{n}");
        }
        for n in ["VBAT", "+BATT", "/SW/VBAT", "VBAT_IN"] {
            assert!(!switched_name(n), "{n}");
        }
    }

    #[test]
    fn negative_terminals() {
        assert!(negative_pin("-"));
        assert!(!negative_pin("+"));
        assert!(!negative_pin("1"));
    }
}
