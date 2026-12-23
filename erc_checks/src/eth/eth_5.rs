//! `ETH-5` Unused pairs and centre taps without Bob Smith termination

use crate::component::{Ratings, candidates, field, quantity};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::power::GroundKind;
use erc_analysis::value::format_si;
use erc_model::class::ConnectorKind;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Eth5;

static META: CheckMeta = CheckMeta {
    id: "ETH-5",
    category: "ETH",
    severity: Severity::Suggestion,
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
        name: "min_capacitor_voltage",
        default: 2000.0,
        unit: "V",
        doc: "least rated voltage of the capacitor between the cable side and the chassis",
        choices: &[],
    }],
};

/// A fact of the parts snapshot
const RATED_VOLTAGE: &str = "rated_voltage";

/// An RJ45 jack with its discrete magnetics
struct Port {
    jack: PartId,
    magnetics: PartId,
    /// The jack's contacts that are on no winding, and the cable-side centre taps
    ends: Vec<PinId>,
    /// The centre taps on the side of the PHY
    phy_taps: Vec<PinId>,
}

/// A resistor and capacitor network from a pin to a ground
struct Network {
    ground: NetId,
    capacitors: Vec<PartId>,
    resistor: bool,
}

impl Check for Eth5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// RJ45 jacks with a discrete transformer: contacts on no winding and cable-side centre taps that are open or on
    /// resistors that lead to no ground through a capacitor, and
    /// the networks from them to a ground: one that is not the chassis where the board has a chassis ground, a
    /// capacitor below the rating, a network on the PHY's side. A jack with a contact or tap that goes anywhere
    /// else (power over Ethernet) is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.view()
            .fitted_components()
            .filter_map(|jack| port(cx, jack))
            .flat_map(|port| judged(cx, &port))
            .collect()
    }
}

/// The jack's eight contacts, by their numbers
fn contacts(cx: &Ctx, jack: PartId) -> Vec<PinId> {
    let b = cx.board();
    let pins = b.part(jack).pins.iter().copied();
    pins.filter(|p| matches!(b.pin(*p).number.parse::<u8>(), Ok(1..=8)))
        .collect()
}

fn port(cx: &Ctx, jack: PartId) -> Option<Port> {
    let b = cx.board();
    let rj45 = PartClass::Connector {
        kind: Some(ConnectorKind::Rj45),
    };
    if cx.classes().get(jack) != rj45 {
        return None;
    }
    let contacts = contacts(cx, jack);
    if contacts.len() != 8 {
        return None;
    }
    let transformer = |p: &PinId| {
        let net = b.pin(*p).net?;
        net_pins(b, net)
            .map(|q| b.pin(q).part)
            .find(|q| cx.fitted(*q) && cx.classes().get(*q) == PartClass::Transformer)
    };
    let found: BTreeSet<PartId> = contacts.iter().filter_map(transformer).collect();
    let [magnetics] = found.iter().copied().collect::<Vec<PartId>>()[..] else {
        return None;
    };
    let cable: BTreeSet<NetId> = contacts.iter().filter_map(|p| b.pin(*p).net).collect();
    let on_cable = |p: PinId| b.pin(p).net.is_some_and(|n| cable.contains(&n));
    let windings = b.part(magnetics).pins.iter().copied();
    let (cable_side, phy_side): (Vec<PinId>, Vec<PinId>) = windings
        .filter(|p| winding_end(&b.pin(*p).name).is_some())
        .partition(|p| on_cable(*p));
    // Two whole pairs
    if cable_side.len() < 4 {
        return None;
    }
    let winding = |pins: &[PinId], tap: &str| {
        let mut ends = pins.iter().filter_map(|p| winding_end(&b.pin(*p).name));
        ends.any(|w| w == tap)
    };
    let (mut ends, mut phy_taps) = (Vec::new(), Vec::new());
    for pin in b.part(magnetics).pins.iter().copied() {
        let Some(tap) = tap_of(&b.pin(pin).name) else {
            continue;
        };
        match (winding(&cable_side, &tap), winding(&phy_side, &tap)) {
            (true, false) => ends.push(pin),
            (false, true) => phy_taps.push(pin),
            _ => {}
        }
    }
    let on_winding: BTreeSet<NetId> = cable_side.iter().filter_map(|p| b.pin(*p).net).collect();
    ends.extend(contacts.into_iter().filter(|p| {
        let net = b.pin(*p).net;
        net.is_none_or(|n| !on_winding.contains(&n))
    }));
    Some(Port {
        jack,
        magnetics,
        ends,
        phy_taps,
    })
}

/// The winding a `TX+` or `TX-` pin is an end of
fn winding_end(name: &str) -> Option<String> {
    let base = name.strip_suffix(['+', '-'])?;
    (!base.is_empty()).then(|| base.to_uppercase())
}

/// The winding a tap named `TXCT`, `TX_CT`, `CT_TX` or `TXCMT` belongs to
pub(crate) fn tap_of(name: &str) -> Option<String> {
    let name = name.to_uppercase();
    let base = ["CMT", "CT", "TAP"].into_iter().find_map(|word| {
        name.strip_suffix(word)
            .or_else(|| name.strip_prefix(word)?.strip_prefix('_'))
    })?;
    let base = base.trim_matches(['_', '-']);
    (!base.is_empty()).then(|| base.to_owned())
}

/// What a pin of the cable side goes to
enum End {
    Open,
    /// Networks of resistors and at least one capacitor to grounds
    Terminated(Vec<Network>),
    /// Resistors and capacitors that lead to no ground, or to one without a capacitor on the way
    Unfinished,
    /// Parts that are no termination: the pair is in use
    Used,
}

fn end(cx: &Ctx, port: &Port, pin: PinId) -> End {
    let b = cx.board();
    let Some(net) = b.pin(pin).net else {
        return End::Open;
    };
    if cx.power().is_power_net(net) {
        return End::Used;
    }
    let others: BTreeSet<PartId> = net_pins(b, net)
        .map(|p| b.pin(p).part)
        .filter(|p| ![port.jack, port.magnetics].contains(p) && cx.fitted(*p))
        .collect();
    let test_point = |p: &PartId| cx.classes().get(*p) == PartClass::TestPoint;
    let passive = |p: &PartId| {
        let class = cx.classes().get(*p);
        class.is_resistor() || class.is_capacitor() || class.is_dc_tie()
    };
    if others.iter().all(test_point) {
        End::Open
    } else if others.iter().all(|p| test_point(p) || passive(p)) {
        let networks = networks(cx, net);
        if !networks.is_empty() {
            End::Terminated(networks)
        } else if leads_on(cx, port, net) {
            End::Used
        } else {
            End::Unfinished
        }
    } else {
        End::Used
    }
}

/// Whether resistors, ties and capacitors lead from a net to a rail or to a part other than these: the pair is in use
fn leads_on(cx: &Ctx, port: &Port, net: NetId) -> bool {
    let b = cx.board();
    let ends = cx
        .conduction()
        .reach(cx.power(), net, Mode::Ac, Limits::default());
    ends.iter().map(|path| path.end).any(|end| {
        if cx.power().is_ground(end) {
            return false;
        }
        cx.power().is_rail(end)
            || net_pins(b, end).map(|p| b.pin(p).part).any(|part| {
                let class = cx.classes().get(part);
                let ends_here = class.is_resistor()
                    || class.is_capacitor()
                    || class.is_dc_tie()
                    || class == PartClass::TestPoint;
                ![port.jack, port.magnetics].contains(&part) && cx.fitted(part) && !ends_here
            })
    })
}

/// The ways from a net to a ground through resistors, ties and at least one capacitor
fn networks(cx: &Ctx, net: NetId) -> Vec<Network> {
    let graph = cx.conduction();
    graph
        .reach(cx.power(), net, Mode::Ac, Limits::default())
        .into_iter()
        .filter(|path| cx.power().is_ground(path.end))
        .filter_map(|path| {
            let mut found = Network {
                ground: path.end,
                capacitors: Vec::new(),
                resistor: false,
            };
            for i in &path.edges {
                let edge = &graph.edges[*i];
                match edge.element {
                    Element::Capacitor(_) => found.capacitors.push(edge.part),
                    Element::Resistor(_) => found.resistor = true,
                    Element::Short | Element::Ferrite => {}
                    _ => return None,
                }
            }
            (!found.capacitors.is_empty()).then_some(found)
        })
        .collect()
}

fn is_chassis(cx: &Ctx, net: NetId) -> bool {
    let ground = cx.power().grounds.get(&net);
    ground.is_some_and(|g| matches!(g.kind, GroundKind::Chassis | GroundKind::Earth))
}

fn judged(cx: &Ctx, port: &Port) -> Vec<Finding> {
    let mut open: Vec<PinId> = Vec::new();
    let mut unfinished: Vec<PinId> = Vec::new();
    // The capacitors to each ground, with the pins they terminate
    let mut to_ground: BTreeMap<NetId, (BTreeSet<PartId>, Vec<PinId>)> = BTreeMap::new();
    let mut capacitors: BTreeSet<PartId> = BTreeSet::new();
    for pin in port.ends.iter().copied() {
        let networks = match end(cx, port, pin) {
            End::Used => return Vec::new(),
            End::Open => {
                open.push(pin);
                continue;
            }
            End::Unfinished => {
                unfinished.push(pin);
                continue;
            }
            End::Terminated(networks) => networks,
        };
        capacitors.extend(networks.iter().flat_map(|n| &n.capacitors));
        if networks.iter().any(|n| is_chassis(cx, n.ground)) {
            continue;
        }
        for network in networks {
            let (parts, pins) = to_ground.entry(network.ground).or_default();
            parts.extend(network.capacitors);
            pins.push(pin);
        }
    }
    let mut out = Vec::new();
    if !open.is_empty() {
        out.push(ends_finding(
            cx,
            port,
            &open,
            "left open, without a Bob Smith termination",
        ));
    }
    if !unfinished.is_empty() {
        out.push(ends_finding(
            cx,
            port,
            &unfinished,
            "on resistors that lead to no ground through a capacitor, so the Bob Smith termination is not complete",
        ));
    }
    if cx.power().grounds.keys().any(|n| is_chassis(cx, *n)) {
        for (ground, (parts, pins)) in to_ground {
            out.push(signal_return(cx, ground, &parts, &pins));
        }
    }
    out.extend(capacitors.iter().filter_map(|c| low_rating(cx, *c)));
    out.extend(port.phy_taps.iter().filter_map(|p| phy_side(cx, *p)));
    out
}

/// The finding on contacts and taps without a whole termination
fn ends_finding(cx: &Ctx, port: &Port, ends: &[PinId], what: &str) -> Finding {
    cx.finding(&META)
        .part(port.jack)
        .pins(ends.iter().copied())
        .related_parts([port.magnetics])
        .message(format!(
            "Ethernet jack {} with magnetics {}: {} {what}",
            designators(cx, [port.jack]),
            designators(cx, [port.magnetics]),
            pin_list(cx, ends)
        ))
        .fix("75 Ω from each cable-side centre tap and each unused pair to one 1 nF 2 kV capacitor to the chassis ground")
        .build()
}

fn signal_return(cx: &Ctx, ground: NetId, parts: &BTreeSet<PartId>, pins: &[PinId]) -> Finding {
    cx.finding(&META)
        .parts(parts.iter().copied())
        .net(ground)
        .related_pins(pins.iter().copied())
        .message(format!(
            "termination of {} returns through {} to {}, not to the chassis ground",
            pin_list(cx, pins),
            designators(cx, parts.iter().copied()),
            cx.board().net(ground).name
        ))
        .fix("the capacitor to the chassis ground")
        .build()
}

/// The lowest rated voltage of a capacitor's MPNs in the parts snapshot, else what its `Voltage` field or its value
/// states
fn rated(cx: &Ctx, part: PartId) -> Option<(f64, Provenance)> {
    let candidates = candidates(cx, part);
    if let Some((volts, by)) = Ratings::of(&candidates, RATED_VOLTAGE).lowest() {
        return Some((volts, by.source(RATED_VOLTAGE)));
    }
    if let Some(stated) = field(cx, part, "Voltage")
        && let Some(volts) = quantity(&stated.text, Unit::Volt)
    {
        return Some((volts, stated.source));
    }
    let value = cx.values().get(part);
    let rating = value.ratings.iter().find(|r| r.unit == Unit::Volt)?;
    Some((rating.value, value.source.clone()?))
}

fn low_rating(cx: &Ctx, part: PartId) -> Option<Finding> {
    let min = cx.param(&META, "min_capacitor_voltage");
    let (volts, source) = rated(cx, part)?;
    if volts >= min {
        return None;
    }
    Some(
        cx.finding(&META)
            .part(part)
            .message(format!(
                "{} terminates the cable side of an Ethernet port and is rated {}, below {}",
                designators(cx, [part]),
                format_si(volts, Unit::Volt),
                format_si(min, Unit::Volt)
            ))
            .fact("rated voltage", format_si(volts, Unit::Volt), source)
            .fact(
                "least rated voltage",
                format_si(min, Unit::Volt),
                cx.param_source(&META, "min_capacitor_voltage"),
            )
            .fix("a 1 nF capacitor rated for 2 kV or more")
            .build(),
    )
}

/// The finding on a resistor and capacitor from a PHY-side centre tap to the chassis
fn phy_side(cx: &Ctx, pin: PinId) -> Option<Finding> {
    let net = cx.board().pin(pin).net?;
    if cx.power().is_power_net(net) {
        return None;
    }
    let network = networks(cx, net)
        .into_iter()
        .find(|n| n.resistor && is_chassis(cx, n.ground))?;
    Some(
        cx.finding(&META)
            .pin(pin)
            .parts(network.capacitors.iter().copied())
            .related_nets([network.ground])
            .message(format!(
                "{} is a centre tap on the side of the PHY and is terminated to {} through {}: the Bob Smith network belongs on the side of the cable",
                pin_list(cx, &[pin]),
                cx.board().net(network.ground).name,
                designators(cx, network.capacitors.iter().copied())
            ))
            .fix("the network on the cable-side centre tap; the PHY-side tap as the PHY's datasheet shows")
            .build(),
    )
}

inventory::submit!(Registered(&Eth5));

#[cfg(test)]
mod tests {
    use super::{tap_of, winding_end};

    #[test]
    fn cable_side_terminations() {
        // Right: J1 with T1, terminated to the chassis at 2 kV; J5 with T5, whose spare pairs carry power, and J8
        // with T7, where they do so over beads. J7 with T6 lacks the capacitor of its star
        let found = crate::testing::fingerprints(&super::Eth5, "eth-5_bob_smith");
        assert_eq!(
            found,
            [
                "ETH-5:net GND|part C3",
                "ETH-5:part C4",
                "ETH-5:part C5|pin T4.7",
                "ETH-5:part J2|pin J2.4|pin J2.5|pin J2.7|pin J2.8|pin T2.12|pin T2.9",
                "ETH-5:part J7|pin J7.4|pin J7.5|pin J7.7|pin J7.8|pin T6.12|pin T6.9",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn magnetics_pin_names() {
        assert_eq!(winding_end("TX+").as_deref(), Some("TX"));
        assert_eq!(winding_end("CT"), None);
        assert_eq!(tap_of("TXCT").as_deref(), Some("TX"));
        assert_eq!(tap_of("RX_CT").as_deref(), Some("RX"));
        assert_eq!(tap_of("CT_RD").as_deref(), Some("RD"));
        assert_eq!(tap_of("CT"), None);
        assert_eq!(tap_of("TX+"), None);
    }
}
