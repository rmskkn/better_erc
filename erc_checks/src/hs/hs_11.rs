//! `HS-11` PCIe sideband signals missing, without a pull-up, or a card without its presence loop

use super::hs_12::{Bus, lane, names_own_lanes};
use super::hs_lines::Line;
use super::pair_links::{MAX_HOPS, end_net, line_paths};
use crate::meta::*;
use crate::mux::mux_pins::shown;
use crate::text::and_list;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Mode;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_model::part_data::PullSide;
use erc_model::{EcadPinType, PartId, PinId};
use std::collections::BTreeMap;

pub struct Hs11;

static META: CheckMeta = CheckMeta {
    id: "HS-11",
    category: "HS",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[MAX_HOPS],
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Sideband {
    Reset,
    Wake,
    ClockRequest,
    /// A line of the reference clock pair
    RefClock,
    /// PRSNT1# and PRSNT2#
    Present1,
    Present2,
}

/// The lanes between an IC and another part, by the IC's pin
type Lanes = BTreeMap<PinId, PinId>;

impl Check for Hs11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// PCIe links by the lane names at both ends, two lines or more, each from an IC to a connector or another IC.
    /// At a connector whose contacts are named like the IC's pins the board is the host's, at one with TX on RX it is
    /// a card.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for ((ic, far), lanes) in links(cx) {
            if lanes.len() < 2 {
                continue;
            }
            if cx.classes().get(far).is_connector() {
                out.extend(at_connector(cx, ic, far, &lanes));
            } else {
                out.extend(device_inputs(cx, ic, far));
            }
        }
        out.sort_by(|a, b| a.fingerprint_names().cmp(b.fingerprint_names()));
        out.dedup_by(|a, b| a.fingerprint_names() == b.fingerprint_names());
        out
    }
}

/// The PCIe lanes from each IC to the connectors and other ICs they reach
fn links(cx: &Ctx) -> BTreeMap<(PartId, PartId), Lanes> {
    let b = cx.board();
    let max_hops = cx.param(&META, "max_hops") as usize;
    let is_lane = |pin: PinId| matches!(lane(&b.pin(pin).name), Some((Bus::Pcie, _)));
    let mut out: BTreeMap<(PartId, PartId), Lanes> = BTreeMap::new();
    for part in cx.view().fitted_components() {
        if !names_own_lanes(cx, part) {
            continue;
        }
        for &pin in b.part(part).pins.iter().filter(|p| is_lane(**p)) {
            let Some(net) = end_net(cx, pin) else {
                continue;
            };
            for path in line_paths(cx, net, &[Mode::Logic, Mode::Ac], max_hops) {
                for far in net_pins(b, path.end).filter(|p| is_lane(*p)) {
                    let to = b.pin(far).part;
                    let ends = cx.classes().get(to).is_connector() || names_own_lanes(cx, to);
                    if to != part && cx.fitted(to) && ends {
                        out.entry((part, to)).or_default().entry(pin).or_insert(far);
                    }
                }
            }
        }
    }
    out
}

/// What a pin's name says of the sideband: `~{PERST}`, `PCIE_CLKREQ_N`, `REFCLK+`, `~{PEWAKE}/NC`
fn sideband(name: &str) -> Option<Sideband> {
    name.to_uppercase().split('/').find_map(|function| {
        let plain: String = function
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect();
        let pcie = plain.contains("PCIE");
        let half = function.ends_with(['+', '-', 'P', 'N']);
        if plain.contains("PRSNT1") {
            Some(Sideband::Present1)
        } else if plain.contains("PRSNT2") {
            Some(Sideband::Present2)
        } else if plain.contains("PERST") || (pcie && plain.contains("RST")) {
            Some(Sideband::Reset)
        } else if plain.contains("CLKREQ") || plain.contains("CLKNREQ") {
            Some(Sideband::ClockRequest)
        } else if plain.starts_with("WAKE")
            || plain.contains("PEWAKE")
            || (pcie && plain.contains("WAKE"))
        {
            Some(Sideband::Wake)
        } else if half && (plain.contains("REFCLK") || (pcie && plain.contains("CLK"))) {
            Some(Sideband::RefClock)
        } else {
            None
        }
    })
}

fn sideband_pins(cx: &Ctx, part: PartId, wanted: Sideband) -> Vec<PinId> {
    let b = cx.board();
    b.part(part)
        .pins
        .iter()
        .copied()
        .filter(|p| sideband(&b.pin(*p).name) == Some(wanted))
        .collect()
}

/// The pins, when there are any and none is connected
fn all_open(cx: &Ctx, pins: Vec<PinId>) -> Vec<PinId> {
    if pins.iter().any(|p| connected(cx, *p).is_some()) {
        Vec::new()
    } else {
        pins
    }
}

fn at_connector(cx: &Ctx, ic: PartId, connector: PartId, lanes: &Lanes) -> Vec<Finding> {
    let b = cx.board();
    let direction = |pin: PinId| lane(&b.pin(pin).name).map(|(_, direction)| direction);
    let same = lanes
        .iter()
        .filter(|(pin, far)| direction(**pin) == direction(**far))
        .count();
    let host = same == lanes.len();
    let card = same == 0;
    let mut open = all_open(cx, sideband_pins(cx, connector, Sideband::Reset));
    if host {
        open.extend(all_open(
            cx,
            sideband_pins(cx, connector, Sideband::RefClock),
        ));
    }
    let mut out = Vec::new();
    if !open.is_empty() {
        out.push(missing(cx, connector, ic, open));
    }
    if host {
        for wanted in [Sideband::Wake, Sideband::ClockRequest] {
            for pin in sideband_pins(cx, connector, wanted) {
                out.extend(unpulled(cx, connector, pin));
            }
        }
    } else if card {
        out.extend(no_presence_loop(cx, connector));
    }
    out
}

/// A device's reset and clock inputs left open on a link between two ICs. An output, and a clock input of a part with
/// a crystal or clock of its own, may stay open.
fn device_inputs(cx: &Ctx, ic: PartId, far: PartId) -> Option<Finding> {
    let b = cx.board();
    let inputs = |wanted| {
        let pins = sideband_pins(cx, ic, wanted);
        let all = pins
            .iter()
            .all(|p| matches!(b.pin(*p).etype.get(), Some(EcadPinType::Input)));
        all_open(cx, if all { pins } else { Vec::new() })
    };
    let own_clock = b.part(ic).pins.iter().any(|p| {
        let clock = matches!(
            cx.pins().what(*p),
            Some(PinUse::CrystalIn | PinUse::ClockIn)
        );
        clock && connected(cx, *p).is_some()
    });
    let mut open = inputs(Sideband::Reset);
    if !own_clock {
        open.extend(inputs(Sideband::RefClock));
    }
    (!open.is_empty()).then(|| missing(cx, ic, far, open))
}

fn missing(cx: &Ctx, part: PartId, other: PartId, open: Vec<PinId>) -> Finding {
    let b = cx.board();
    let names: Vec<String> = open.iter().map(|p| shown(b, *p)).collect();
    cx.finding(&META)
        .part(part)
        .pins(open)
        .related_parts([other])
        .message(format!(
            "PCIe link between {} and {} without its sideband: {} not connected",
            b.part(other).designator,
            b.part(part).designator,
            and_list(&names)
        ))
        .fix("connect PERST# to the host's reset output and the REFCLK pair to the host's clock output")
        .build()
}

/// An open-drain line from a connector on the host's board to a part known to have no pull-up inside, without a
/// resistor to a rail
fn unpulled(cx: &Ctx, connector: PartId, pin: PinId) -> Option<Finding> {
    let b = cx.board();
    let net = connected(cx, pin).filter(|n| !cx.power().is_power_net(*n))?;
    let line = Line::of(cx, net, cx.param(&META, "max_hops") as usize);
    let holders = line.holders(cx, connector, PullSide::Up);
    let bare = !holders.is_empty() && holders.iter().all(|(_, holds)| *holds == Some(false));
    if !bare || !line.pulls(cx, PullSide::Up).is_empty() {
        return None;
    }
    let readers: Vec<String> = holders.iter().map(|(p, _)| shown(b, *p)).collect();
    Some(
        cx.finding(&META)
            .part(connector)
            .net(net)
            .related_pins(holders.iter().map(|(p, _)| *p).chain([pin]))
            .message(format!(
                "PCIe sideband line {} from {} to {} has no pull-up: the card's output is open drain and never drives it high",
                b.net(net).name,
                shown(b, pin),
                and_list(&readers)
            ))
            .fix("add a pull-up resistor to a 3.3 V rail, the auxiliary one for WAKE#")
            .build(),
    )
}

/// A card's connector whose PRSNT1# does not reach a PRSNT2#
fn no_presence_loop(cx: &Ctx, connector: PartId) -> Option<Finding> {
    let b = cx.board();
    let first = sideband_pins(cx, connector, Sideband::Present1);
    let second = sideband_pins(cx, connector, Sideband::Present2);
    if first.is_empty() || second.is_empty() {
        return None;
    }
    let max_hops = cx.param(&META, "max_hops") as usize;
    let joined = first.iter().filter_map(|p| connected(cx, *p)).any(|net| {
        let line = Line::of(cx, net, max_hops);
        second
            .iter()
            .filter_map(|p| connected(cx, *p))
            .any(|n| line.nets.contains(&n))
    });
    if joined {
        return None;
    }
    let names = |pins: &[PinId]| and_list(&pins.iter().map(|p| shown(b, *p)).collect::<Vec<_>>());
    let message = format!(
        "PCIe card connector {}: {} is not joined to {}, so a slot takes itself for empty",
        b.part(connector).designator,
        names(&first),
        names(&second)
    );
    Some(
        cx.finding(&META)
            .part(connector)
            .pins(first)
            .related_pins(second)
            .message(message)
            .fix("join PRSNT1# to the PRSNT2# contact farthest from it that the card's lane count has")
            .build(),
    )
}

inventory::submit!(Registered(&Hs11));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sideband_names() {
        for (name, wanted) in [
            ("~{PERST}/NC", Some(Sideband::Reset)),
            ("PCIe_nRST", Some(Sideband::Reset)),
            ("PCIe_CLK_nREQ", Some(Sideband::ClockRequest)),
            ("~{PEWAKE}", Some(Sideband::Wake)),
            ("REFCLK+", Some(Sideband::RefClock)),
            ("PCIE_CLK_N", Some(Sideband::RefClock)),
            ("REFCLK", None),
            ("~{PRSNT2}", Some(Sideband::Present2)),
            ("PETP0", None),
        ] {
            assert_eq!(sideband(name), wanted, "{name}");
        }
    }

    #[test]
    fn sideband_lines() {
        // The slot J1 without reset and clock, J2 with WAKE# and CLKREQ# to a gate and a transistor and no pull-up,
        // the device U6 with its inputs open, the card edge J4 without its loop. Right: the slot J3, the device U8,
        // the card edge J5
        let found = crate::testing::fingerprints(&Hs11, "hs-11_sideband");
        assert_eq!(
            found,
            [
                "HS-11:net /B_CLKREQ|part J2",
                "HS-11:net /B_WAKE|part J2",
                "HS-11:part J1|pin J1.5|pin J1.6|pin J1.7",
                "HS-11:part J4|pin J4.10",
                "HS-11:part U6|pin U6.5|pin U6.6|pin U6.7",
            ],
            "{found:?}"
        );
    }
}
