//! `RF-8` DC present on an RF port that cannot take it

use super::rf_dc::{DcPort, FEED_MAX, Reached, dc_ports, dc_reach, is_rail};
use super::rf_ports::{PARTS_MAX, feeds, signal_nets, sources};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::part_data::RfDc;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Rf8;

static META: CheckMeta = CheckMeta {
    id: "RF-8",
    category: "RF",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &["RF-3"],
    params: &[
        PARTS_MAX,
        FEED_MAX,
        Param {
            name: "short_max",
            default: 100.0,
            unit: "ohm",
            doc: "the largest resistance from a rail over an RF line to ground that counts as a short",
            choices: &[],
        },
    ],
};

/// A rail and the part that connects it to an RF line
type Feed = (NetId, PartId);

impl Check for Rf8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The RF pins that a rail feeds with DC against their part data, one finding for each feed, and the rails that
    /// conduct to ground over an RF line
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let ports = dc_ports(cx);
        let mut out = fed_ports(cx, &ports);
        out.extend(shorted_feeds(cx, &ports));
        out
    }
}

fn reach(cx: &Ctx, net: NetId, ohms_max: &str) -> Vec<Reached> {
    dc_reach(
        cx,
        net,
        cx.param(&META, ohms_max),
        cx.param(&META, "parts_max"),
    )
}

/// A rail among the nets reached, the nearest one, and the part that joins it to the line
fn rail_of(cx: &Ctx, reached: &[Reached]) -> Option<Feed> {
    reached
        .iter()
        .filter(|r| is_rail(cx, r.net))
        .find_map(|r| Some((r.net, *r.parts.last()?)))
}

fn fed_ports(cx: &Ctx, ports: &[DcPort]) -> Vec<Finding> {
    let mut fed: BTreeMap<Feed, Vec<&DcPort>> = BTreeMap::new();
    for port in ports {
        let reached = reach(cx, port.net, "feed_max");
        let Some(feed) = rail_of(cx, &reached) else {
            continue;
        };
        let harmed = match port.dc {
            RfDc::MustBlock | RfDc::BlockOrZero => true,
            RfDc::Supplied => false,
            // A way to ground divides the rail's voltage
            RfDc::Blocked => {
                let volts = cx.power_tree().volts(feed.0);
                !reached.iter().any(|r| cx.power().is_ground(r.net))
                    && matches!((volts, port.volts_max), (Some(v), Some(max)) if v > max)
            }
        };
        if harmed {
            fed.entry(feed).or_default().push(port);
        }
    }
    fed.into_iter()
        .map(|(feed, ports)| fed_finding(cx, feed, &ports))
        .collect()
}

fn fed_finding(cx: &Ctx, (rail, part): Feed, ports: &[&DcPort]) -> Finding {
    let b = cx.board();
    let pins: Vec<PinId> = ports.iter().map(|p| p.pin).collect();
    let blocked = ports.iter().all(|p| p.dc == RfDc::Blocked);
    let (why, fix) = if blocked {
        (
            "more than the capacitor in the part takes",
            "a lower antenna supply, or a series capacitor between the DC feed and the RF pin",
        )
    } else {
        (
            "with no series capacitor in between",
            "a series capacitor between the DC feed and the RF pin",
        )
    };
    let mut finding = cx
        .finding(&META)
        .pins(pins.iter().copied())
        .related_nets([rail])
        .related_parts([part])
        .message(format!(
            "{} feeds DC from {} to {}, {why}",
            designators(cx, [part]),
            b.net(rail).name,
            pin_list(cx, &pins)
        ))
        .fix(fix);
    for port in ports {
        let name = b.pin_name(port.pin);
        let stated = match (port.dc, port.volts_max) {
            (RfDc::Blocked, Some(max)) => format!("at most {max} V ({})", port.doc),
            _ => format!("{} ({})", port.asks(), port.doc),
        };
        finding = finding
            .fact(format!("DC at {name}"), stated, port.source.clone())
            .input(format!("{name}.dc"), port.asks());
        if let Some(max) = port.volts_max {
            finding = finding.input(format!("{name}.volts_max"), max);
        }
    }
    if let Some(volts) = cx.power_tree().voltage(rail) {
        finding = finding
            .fact(
                b.net(rail).name.clone(),
                format!("{} V", volts.value.0.nominal),
                volts.source.clone(),
            )
            .input(b.net(rail).name.clone(), volts.value.0.nominal);
    }
    finding.build()
}

/// The rails that an RF line connects to ground over a few ohms, such as a bias tee on the wrong side of the DC
/// block from a shunt inductor
fn shorted_feeds(cx: &Ctx, ports: &[DcPort]) -> Vec<Finding> {
    let short_max = cx.param(&META, "short_max");
    let mut lines: BTreeSet<NetId> = ports.iter().map(|p| p.net).collect();
    lines.extend(sources(cx).into_keys());
    lines.extend(
        feeds(cx)
            .into_iter()
            .flat_map(|(part, _)| signal_nets(cx, part)),
    );
    let mut told: BTreeSet<(Feed, PartId)> = BTreeSet::new();
    let mut out = Vec::new();
    for net in lines {
        if cx.power().is_power_net(net) {
            continue;
        }
        let reached = reach(cx, net, "short_max");
        let rail = reached.iter().find(|r| is_rail(cx, r.net));
        let ground = reached.iter().find(|r| cx.power().is_ground(r.net));
        let (Some(rail), Some(ground)) = (rail, ground) else {
            continue;
        };
        let (Some(feed), Some(shunt)) = (rail.parts.last(), ground.parts.last()) else {
            continue;
        };
        // The line's own resistance up to where the two ways part carries none of the current
        let shared = rail.parts.iter().zip(&ground.parts);
        let shared = shared.take_while(|(a, b)| a == b).count();
        let to_fork = reached
            .iter()
            .find(|r| r.parts == rail.parts[..shared])
            .map_or(0.0, |r| r.ohms);
        let ohms = rail.ohms + ground.ohms - 2.0 * to_fork;
        if ohms > short_max || !told.insert(((rail.net, *feed), *shunt)) {
            continue;
        }
        out.push(short_finding(cx, (rail.net, *feed), *shunt, ohms));
    }
    out
}

fn short_finding(cx: &Ctx, (rail, feed): Feed, shunt: PartId, ohms: f64) -> Finding {
    let name = &cx.board().net(rail).name;
    let through = if ohms > 0.0 {
        format!("over only {}", format_si(ohms, Unit::Ohm))
    } else {
        "with no resistance in between".to_owned()
    };
    cx.finding(&META)
        .parts([feed, shunt])
        .related_nets([rail])
        .message(format!(
            "{} feeds {name} to an RF line that {} connects to ground, {through}",
            designators(cx, [feed]),
            designators(cx, [shunt])
        ))
        .fact(
            "DC resistance",
            format_si(ohms, Unit::Ohm),
            Provenance::Derived {
                rule:
                    "the sum of the resistors between the rail and ground, inductors taken as 0 Ω"
                        .into(),
            },
        )
        .input("DC resistance", ohms)
        .fix("a series capacitor between the DC feed and the part to ground")
        .build()
}

inventory::submit!(Registered(&Rf8));

#[cfg(test)]
mod tests {
    #[test]
    fn dc_at_ports_that_take_none() {
        // L1 feeds a switch, L2 an LNA through the filter inductor, L3 12 V to a receiver that takes 5.5 V, L4 a line
        // with a shunt inductor to ground, L12 the same behind a resistor in the line. Right: U4 (3.3 V to the same
        // receiver), U5 (a capacitor behind the feed), U6 (an amplifier supplied over its output), U7 (a capacitor
        // before the shunt inductor)
        let found = crate::testing::fingerprints(&super::Rf8, "rf-8_dc_feeds");
        assert_eq!(
            found,
            [
                "RF-8:part L12|part L13",
                "RF-8:part L4|part L5",
                "RF-8:pin U1.5",
                "RF-8:pin U2.3",
                "RF-8:pin U3.11"
            ],
            "{found:?}"
        );
    }
}
