//! `RF-3` Suggest DC block caps between RF parts

use super::rf_dc::{DcPort, FEED_MAX, dc_ports, dc_reach, is_rail};
use super::rf_ports::{PARTS_MAX, SERIES_MAX, feeds, signal_nets, sources};
use crate::meta::*;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_model::part_data::RfDc;
use erc_model::{NetId, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Rf3;

static META: CheckMeta = CheckMeta {
    id: "RF-3",
    category: "RF",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[SERIES_MAX, PARTS_MAX, FEED_MAX],
};

impl Check for Rf3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The RF pins whose datasheet asks for a series capacitor and that conduct DC to another RF part, one finding
    /// for each line. A pin that a rail feeds is `RF-8`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let line = Lines::of(cx);
        let mut told: BTreeSet<PinId> = BTreeSet::new();
        let mut out = Vec::new();
        for port in &line.ports {
            if port.dc == RfDc::Blocked || told.contains(&port.pin) {
                continue;
            }
            if let Some((asking, finding)) = line.judge(cx, port) {
                told.extend(asking);
                out.push(finding);
            }
        }
        out
    }
}

/// The RF pins, antennas and coaxial connectors of the board by net
struct Lines<'c> {
    ports: Vec<DcPort<'c>>,
    /// RF pins without a statement about DC
    others: BTreeMap<NetId, Vec<PinId>>,
    feeds: BTreeMap<NetId, Vec<PartId>>,
}

impl<'c> Lines<'c> {
    fn of(cx: &'c Ctx) -> Lines<'c> {
        let ports = dc_ports(cx);
        let stated: BTreeSet<PinId> = ports.iter().map(|p| p.pin).collect();
        let others = sources(cx)
            .into_iter()
            .map(|(net, pins)| {
                let pins = pins.into_iter().map(|s| s.pin);
                (net, pins.filter(|p| !stated.contains(p)).collect())
            })
            .collect();
        let mut by_net: BTreeMap<NetId, Vec<PartId>> = BTreeMap::new();
        for (part, _) in feeds(cx) {
            for net in signal_nets(cx, part) {
                by_net.entry(net).or_default().push(part);
            }
        }
        Lines {
            ports,
            others,
            feeds: by_net,
        }
    }

    /// The finding on the line of `port`, with the pins on it that ask for a capacitor
    fn judge(&self, cx: &Ctx, port: &DcPort) -> Option<(Vec<PinId>, Finding)> {
        let b = cx.board();
        let parts_max = cx.param(&META, "parts_max");
        let fed = dc_reach(cx, port.net, cx.param(&META, "feed_max"), parts_max)
            .iter()
            .any(|r| is_rail(cx, r.net));
        if fed && port.takes_none() {
            return None;
        }
        let reached = dc_reach(cx, port.net, cx.param(&META, "series_max"), parts_max);
        let nets: BTreeSet<NetId> = reached.iter().map(|r| r.net).collect();
        let grounded = reached.iter().find(|r| cx.power().is_ground(r.net));
        let on_line: Vec<&DcPort> = self
            .ports
            .iter()
            .filter(|p| p.dc != RfDc::Blocked && nets.contains(&p.net))
            // On a fed line `RF-8` has those that take no DC
            .filter(|p| !fed || !p.takes_none())
            .collect();
        let zero_only = on_line.iter().all(|p| p.dc == RfDc::BlockOrZero);
        if zero_only && grounded.is_some() {
            return None;
        }
        let mut pins: Vec<PinId> = nets
            .iter()
            .filter_map(|n| self.others.get(n))
            .flatten()
            .copied()
            .collect();
        pins.retain(|p| b.pin(*p).part != port.part);
        // An antenna or a cable brings no DC to a line at 0 V
        let feeds: BTreeSet<PartId> = nets
            .iter()
            .filter(|_| !zero_only)
            .filter_map(|n| self.feeds.get(n))
            .flatten()
            .copied()
            .collect();
        let shunt = grounded
            .filter(|_| !fed)
            .and_then(|r| r.parts.last().copied());
        let asks_with_dc = on_line.iter().any(|p| p.part != port.part) && !zero_only;
        if pins.is_empty() && feeds.is_empty() && shunt.is_none() && !asks_with_dc {
            return None;
        }
        let asking: Vec<PinId> = on_line.iter().map(|p| p.pin).collect();
        let mut others: Vec<String> = Vec::new();
        if !pins.is_empty() {
            others.push(pin_list(cx, &pins));
        }
        if !feeds.is_empty() {
            others.push(designators(cx, feeds.iter().copied()));
        }
        if let Some(part) = shunt {
            others.push(format!("ground through {}", designators(cx, [part])));
        }
        let names = pin_list(cx, &asking);
        let message = if others.is_empty() {
            format!(
                "no series capacitor is between {names}, so the DC level of one reaches the other"
            )
        } else {
            format!(
                "{names} conducts DC to {}: the datasheet {}",
                and_list(&others),
                port.asks()
            )
        };
        let mut finding = cx
            .finding(&META)
            .pins(asking.iter().copied())
            .related_pins(pins)
            .related_parts(feeds)
            .related_parts(shunt)
            .message(message)
            .fix("a series C0G capacitor next to the pin, with the value of the datasheet's application circuit");
        for p in &on_line {
            finding = finding.fact(
                format!("DC at {}", b.pin_name(p.pin)),
                format!("{} ({})", p.asks(), p.doc),
                p.source.clone(),
            );
        }
        Some((asking, finding.build()))
    }
}

inventory::submit!(Registered(&Rf3));

#[cfg(test)]
mod tests {
    #[test]
    fn rf_parts_without_a_capacitor_between_them() {
        // U1 (a switch that must be blocked) straight to a radio's pin and with an antenna behind an inductor, U3
        // (amplifier) with its supplied output straight to an antenna, U5 (LNA) with a shunt inductor before its
        // capacitor, U7 (a switch that takes 0 V) straight to a radio. Right: U2 (capacitors at every port), U4
        // (a capacitor behind the choke), U6 (blocked inside, to an antenna), U8 (a shunt inductor holds the line at
        // 0 V, and an antenna brings no DC)
        let found = crate::testing::fingerprints(&super::Rf3, "rf-3_dc_blocks");
        assert_eq!(
            found,
            [
                "RF-3:pin U1.1",
                "RF-3:pin U1.5",
                "RF-3:pin U3.7",
                "RF-3:pin U5.3",
                "RF-3:pin U7.5"
            ],
            "{found:?}"
        );
    }
}
