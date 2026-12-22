//! `BKF-11` USB VBUS joined to a system rail with a supply of its own

use crate::meta::*;
use crate::pin::power_input::terminal_blocks;
use crate::text::{and_list, designators};
use crate::usb::usb_vbus::{cc_pulls, joined, power_inputs, regulators};
use crate::usb::vbus_nets;
use crate::{Ctx, Finding};
use erc_analysis::connector::is_plug;
use erc_model::class::ConnectorKind;
use erc_model::{NetId, PartClass, PartId};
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

/// Whether a connector is a USB device port, which must never supply VBUS: a Type-B, Mini-B or Micro-B receptacle
/// whose ID pin is not grounded (a grounded one is a host), a Type-A plug, or a Type-C connector with a pull-down
/// (Rd) and no pull-up on CC
fn device_port(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let PartClass::Connector { kind: Some(kind) } = cx.classes().get(part) else {
        return false;
    };
    match kind {
        ConnectorKind::UsbB | ConnectorKind::UsbMicro => {
            !b.part(part).pins.iter().map(|p| b.pin(*p)).any(|p| {
                p.name.eq_ignore_ascii_case("ID") && p.net.is_some_and(|n| cx.power().is_ground(n))
            })
        }
        ConnectorKind::UsbA => is_plug(b, part),
        ConnectorKind::UsbC => {
            let cc = cc_pulls(cx, part);
            !cc.down.is_empty() && cc.up.is_empty()
        }
        _ => false,
    }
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
            if !device_port(cx, part) {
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
        // one net; J6 (behind a diode), J7 (feeds a regulator only) and J8 (Type-C source with Rp) quiet
        assert_eq!(
            crate::testing::fingerprints(&super::Bkf11, "bkf-11_vbus_on_rail"),
            [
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
