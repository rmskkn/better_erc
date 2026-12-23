//! `BKF-11` USB VBUS joined to a system rail with a supply of its own

use crate::lvl::level_links::Network;
use crate::meta::*;
use crate::pin::power_input::terminal_blocks;
use crate::project_file::intent::UsbRole;
use crate::text::{and_list, designators};
use crate::usb::usb_vbus::{joined, power_inputs, regulators};
use crate::usb::usb_vbus_ports::device_port;
use crate::usb::vbus_nets;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::power_states::Control;
use erc_model::{NetId, PartId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Bkf11;

static META: CheckMeta = CheckMeta {
    id: "BKF-11",
    category: "BKF",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values, Need::Rails],
    overlaps: &[],
    params: &[],
};

/// Whether a connector can be a device port, which must never supply VBUS while a host does: by the role that the
/// project file states, else by the circuit
fn can_be_device(cx: &Ctx, part: PartId) -> bool {
    match stated_role(cx, part) {
        Some(UsbRole::Host) => false,
        Some(UsbRole::Device | UsbRole::Otg) => true,
        None => device_port(cx, part),
    }
}

fn stated_role(cx: &Ctx, part: PartId) -> Option<UsbRole> {
    let facts = &cx.config().connectors;
    facts.get(&cx.board().part(part).designator)?.usb_role
}

/// Whether a port is On-The-Go: by the project file, else by an ID contact that an IC reads
fn on_the_go(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    if let Some(role) = stated_role(cx, part) {
        return role == UsbRole::Otg;
    }
    b.part(part)
        .pins
        .iter()
        .map(|pin| b.pin(*pin))
        .filter(|pin| pin.name.eq_ignore_ascii_case("ID"))
        .filter_map(|pin| Network::around(cx, pin.net?))
        .flat_map(|network| network.nets)
        .flat_map(|net| net_pins(b, net))
        .map(|pin| b.pin(pin).part)
        .any(|reader| cx.fitted(reader) && cx.classes().get(reader).is_ic())
}

/// Whether an output of the board switches a regulator
fn switched(cx: &Ctx, regulator: PartId) -> bool {
    cx.power_states()
        .feeds
        .iter()
        .any(|feed| feed.part == regulator && matches!(feed.control.value, Control::Driven { .. }))
}

impl Check for Bkf11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The USB device ports by the nets their VBUS is joined to with no diode, switch or jumper: another supply on
    /// those nets (a regulator's output, a barrel jack, a battery, a terminal block that brings a supply in, a second
    /// device port) is a finding, one per group of joined nets
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        // Joined nets are the same set from every port on them, so the set is the group's key
        let mut groups: BTreeMap<BTreeSet<NetId>, Vec<PartId>> = BTreeMap::new();
        for part in cx.view().fitted_components() {
            if !can_be_device(cx, part) {
                continue;
            }
            let vbus = vbus_nets(cx, part);
            if !vbus.is_empty() {
                groups
                    .entry(joined(cx, vbus, false))
                    .or_default()
                    .push(part);
            }
        }
        let mut out = Vec::new();
        for (nets, ports) in groups {
            let mut supplies = regulators(cx, &nets);
            // As a host an On-The-Go port supplies VBUS: right from a regulator that is off while it is a device
            if ports.iter().all(|port| on_the_go(cx, *port)) {
                supplies.retain(|part| !switched(cx, *part));
            }
            supplies.extend(power_inputs(cx, &nets));
            supplies.extend(terminal_blocks(cx, &nets));
            if supplies.is_empty() && ports.len() < 2 {
                continue;
            }
            let vbus: BTreeSet<NetId> = ports.iter().flat_map(|p| vbus_nets(cx, *p)).collect();
            let names: Vec<&str> = vbus.iter().map(|n| b.net(*n).name.as_str()).collect();
            let who = designators(cx, ports.iter().copied());
            let message = if supplies.is_empty() {
                format!(
                    "VBUS of the USB device ports {who} is joined ({}) with no diode or switch: with two plugged in, \
                     one host feeds the other",
                    and_list(&names)
                )
            } else {
                format!(
                    "VBUS of USB device port {who} ({}) is joined to the supply from {} with no diode or switch: the \
                     board feeds the host's VBUS",
                    and_list(&names),
                    designators(cx, supplies.iter().copied())
                )
            };
            out.push(
                cx.finding(&META)
                    .nets(vbus)
                    .parts(ports)
                    .parts(supplies)
                    .message(message)
                    .fix("an ideal diode, a Schottky diode or a load switch with reverse blocking between VBUS and the rail, or a power multiplexer")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Bkf11));

#[cfg(test)]
mod tests {
    #[test]
    fn vbus_on_supplied_rail() {
        // J1 (Type-C, Rd) on a barrel jack's rail, J3 (Micro-B) on a regulator's output through a fuse, J4 and J5 on
        // one net; J6 (behind a diode), J7 (feeds a regulator only) and J8 (Type-C source with Rp) quiet. J10
        // has its CC lines on a Power Delivery controller. J9 is On-The-Go: the controller switches the boost on it
        assert_eq!(
            crate::testing::fingerprints(&super::Bkf11, "bkf-11_vbus_on_rail"),
            [
                "BKF-11:net /VBUS_10|part J10|part J11",
                "BKF-11:net /VBUS_1|part J1|part J2",
                "BKF-11:net /VBUS_3|part J3|part U3",
                "BKF-11:net /VBUS_4|part J4|part J5"
            ]
        );
    }

    #[test]
    fn terminal_block_that_brings_a_supply_in() {
        // J2 is a terminal block on J1's VBUS, which feeds a regulator; J3 on the regulator's output hands power out
        let found = crate::testing::fingerprints(&super::Bkf11, "bkf-11_terminal_block");
        assert_eq!(found, ["BKF-11:net /VBUS|part J1|part J2"], "{found:?}");
    }
}
