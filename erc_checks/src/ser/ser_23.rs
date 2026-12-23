//! `SER-23` RS-485 or CAN node with no ground reference to the bus

use super::bus_termination::{Bus, Ohms, buses};
use super::bus_transceiver::{can_lines, can_transceivers, rs485_lines, rs485_transceivers};
use crate::gnd::isolation::{Isolation, is_circuit_ground};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Limits, Mode};
use erc_analysis::graph::net_degree;
use erc_analysis::power::ground_pin_word;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, PinId, Unit};
use std::collections::BTreeSet;

pub struct Ser23;

static META: CheckMeta = CheckMeta {
    id: "SER-23",
    category: "SER",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &["CONN-4"],
    params: &[
        Param {
            name: "max_series",
            default: 47.0,
            unit: "ohm",
            doc: "the largest resistor in series with a line that the line is followed through",
            choices: &[],
        },
        Param {
            name: "max_ground_resistance",
            default: 1000.0,
            unit: "ohm",
            doc: "the largest resistance between a contact and the ground of the transceiver that still counts as a ground of the bus",
            choices: &[],
        },
    ],
};

/// Most parts between a contact and the ground: a resistor, a bead, a jumper
const PARTS_MAX: usize = 3;

impl Check for Ser23 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The connectors on both lines of a CAN or RS-485 transceiver. Without isolation, one contact of one of
    /// them has to lead to the transceiver's ground. With isolation the bus side may float, but a connector must not
    /// carry the ground of the other side alone.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        // The range of a termination plays no part here
        let ohms = Ohms {
            min: 0.0,
            max: 0.0,
            series_max: cx.param(&META, "max_series"),
        };
        let can = buses(cx, can_transceivers(cx), can_lines, ohms);
        let rs485 = buses(cx, rs485_transceivers(cx), rs485_lines, ohms);
        if can.is_empty() && rs485.is_empty() {
            return Vec::new();
        }
        let isolation = Isolation::of(cx);
        let can = can.iter().map(|bus| ("CAN", bus));
        let rs485 = rs485.iter().map(|bus| ("RS-485", bus));
        can.chain(rs485)
            .flat_map(|(name, bus)| judged(cx, &isolation, name, bus))
            .collect()
    }
}

fn judged(cx: &Ctx, isolation: &Isolation, name: &str, bus: &Bus) -> Vec<Finding> {
    let Some(domain) = bus_domain(cx, isolation, bus) else {
        return Vec::new();
    };
    let ground = isolation.ground(cx, domain);
    // Of two domains apart, the one with the larger ground is the board's own
    let grounds = cx.power().grounds.keys();
    let isolated = bus.transceivers.iter().any(|p| isolation.is_barrier(*p))
        || grounds
            .filter_map(|net| isolation.domain(*net))
            .filter(|other| isolation.apart(domain, *other))
            .any(|other| {
                let degree = |net: NetId| net_degree(cx.board(), net);
                degree(isolation.ground(cx, other)) > degree(ground)
            });
    let reached: Vec<(PartId, BTreeSet<NetId>)> = bus
        .connectors
        .iter()
        .map(|connector| (*connector, grounds_at(cx, bus, *connector)))
        .collect();
    let grounded = |(_, nets): &(PartId, BTreeSet<NetId>)| {
        nets.iter()
            .any(|net| isolation.domain(*net) == Some(domain))
    };
    // A second connector without a ground may be a header for a termination or a probe
    if reached.iter().any(grounded) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (connector, nets) in reached {
        let foreign: BTreeSet<NetId> = nets
            .into_iter()
            .filter(|net| is_circuit_ground(cx, *net))
            .collect();
        let across = foreign.iter().any(|net| {
            let other = isolation.domain(*net);
            other.is_some_and(|other| isolation.apart(domain, other))
        });
        if across || !isolated && foreign.is_empty() {
            out.push(finding(cx, name, bus, connector, ground, &foreign));
        }
    }
    out
}

/// The domain of the ground on the bus side of the transceivers: the one ground of a transceiver without a barrier
/// inside, else the one that the package puts on the side of the bus lines
fn bus_domain(cx: &Ctx, isolation: &Isolation, bus: &Bus) -> Option<NetId> {
    let mut domains = BTreeSet::new();
    for part in &bus.transceivers {
        if isolation.is_barrier(*part) {
            for pin in line_pins(cx, bus, *part) {
                domains.insert(isolation.domain(cx.board().pin(pin).net?)?);
            }
        } else {
            for net in ground_nets(cx, *part) {
                domains.insert(isolation.domain(net)?);
            }
        }
    }
    let first = domains.pop_first()?;
    domains.is_empty().then_some(first)
}

fn line_pins(cx: &Ctx, bus: &Bus, part: PartId) -> Vec<PinId> {
    let b = cx.board();
    let on_line = |net: NetId| bus.lines.iter().any(|line| line.contains(&net));
    let pins = b.part(part).pins.iter().copied();
    pins.filter(|p| b.pin(*p).net.is_some_and(on_line))
        .collect()
}

/// The circuit grounds on the pins that a part names as grounds
fn ground_nets(cx: &Ctx, part: PartId) -> BTreeSet<NetId> {
    let b = cx.board();
    b.part(part)
        .pins
        .iter()
        .map(|p| b.pin(*p))
        .filter(|p| p.name.split('/').any(|n| ground_pin_word(n).is_some()))
        .filter_map(|p| p.net)
        .filter(|net| is_circuit_ground(cx, *net))
        .collect()
}

/// The grounds that the contacts of a connector lead to, the contacts of the bus lines left out: directly, or through
/// a switch, a transistor or up to `max_ground_resistance`
fn grounds_at(cx: &Ctx, bus: &Bus, connector: PartId) -> BTreeSet<NetId> {
    let ohms_max = cx.param(&META, "max_ground_resistance");
    let limits = Limits {
        parts_max: PARTS_MAX,
        stop_at_power: true,
    };
    let lines = line_pins(cx, bus, connector);
    let pins = cx.board().part(connector).pins.iter();
    let mut out = BTreeSet::new();
    for net in pins
        .filter(|p| !lines.contains(p))
        .filter_map(|p| connected(cx, *p))
    {
        if cx.power().is_ground(net) {
            out.insert(net);
            continue;
        }
        let paths = cx
            .conduction()
            .reach(cx.power(), net, Mode::Logic, limits)
            .into_iter()
            .filter(|path| cx.power().is_ground(path.end))
            .filter(|path| path.ohms.is_none_or(|ohms| ohms <= ohms_max));
        out.extend(paths.map(|path| path.end));
    }
    out
}

fn finding(
    cx: &Ctx,
    name: &str,
    bus: &Bus,
    connector: PartId,
    ground: NetId,
    foreign: &BTreeSet<NetId>,
) -> Finding {
    let b = cx.board();
    let transceivers = || bus.transceivers.iter().copied();
    let jack = &b.part(connector).designator;
    let own = &b.net(ground).name;
    let others: Vec<&str> = foreign.iter().map(|n| b.net(*n).name.as_str()).collect();
    let (what, fix) = if others.is_empty() {
        (
            format!(
                "{jack} has no contact to {own}, and the node is not isolated: a difference between the grounds of the nodes adds to the common-mode voltage of the transceiver"
            ),
            format!(
                "a contact for {own}, through about 100 Ω where the other nodes are grounded too, or an isolated transceiver with an isolated supply"
            ),
        )
    } else {
        (
            format!(
                "{jack} carries {}, which the isolation keeps apart from {own}, the ground of the bus side",
                and_list(&others)
            ),
            format!("{own} on the ground contact of {jack}"),
        )
    };
    cx.finding(&META)
        .part(connector)
        .related_parts(transceivers())
        .related_nets(bus.lines.iter().flatten().copied())
        .related_nets([ground])
        .related_nets(foreign.iter().copied())
        .message(format!(
            "{name} bus of {} on {jack}: {what}",
            designators(cx, transceivers())
        ))
        .fact(
            "max_ground_resistance",
            format_si(cx.param(&META, "max_ground_resistance"), Unit::Ohm),
            cx.param_source(&META, "max_ground_resistance"),
        )
        .fix(fix)
        .build()
}

inventory::submit!(Registered(&Ser23));

#[cfg(test)]
mod tests {
    #[test]
    fn grounds_of_the_bus() {
        // No ground: J1 (CAN) and J3 (RS-485, the shield on the chassis only); J5 carries the logic ground of an
        // isolated node. Right: J2, J4 through 100 Ω, J6 on the isolated ground, J7 isolated and floating
        let found = crate::testing::fingerprints(&super::Ser23, "ser-23_bus_ground");
        assert_eq!(
            found,
            ["SER-23:part J1", "SER-23:part J3", "SER-23:part J5"],
            "{found:?}"
        );
    }
}
