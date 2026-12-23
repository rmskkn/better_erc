//! `USB-14` Hub straps and upstream VBUS detect not per the datasheet

use super::usb_vbus::joined;
use super::usb_vbus_ports::usb_kind;
use crate::boot::boot_pins::{Level, level};
use crate::finding::FindingBuilder;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_model::part_data::{PartEntry, UsbHub};
use erc_model::{NetId, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Usb14;

static META: CheckMeta = CheckMeta {
    id: "USB-14",
    category: "USB",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// Most series parts between a hub's data line and the connector or device at its end
const LINE: Limits = Limits {
    parts_max: 3,
    stop_at_power: true,
};

/// Most converters followed from the hub's supply back to VBUS
const CONVERTERS_MAX: usize = 4;

/// A hub on the board
struct Hub<'a> {
    part: PartId,
    data: &'a UsbHub,
    entry: &'a PartEntry,
}

/// What the data lines of a port reach
#[derive(Default)]
struct Reached {
    /// USB connectors
    connectors: BTreeSet<PartId>,
    /// MCUs, SoCs, FPGAs and other hubs
    devices: BTreeSet<PartId>,
}

impl Check for Usb14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each hub with part data: the VBUS detect input, the mode and strap pins that nothing holds, and the straps
    /// of the soldered ports against what each port goes to
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.part_data()
            .entries
            .iter()
            .filter_map(|(part, entry)| {
                Some(Hub {
                    part: *part,
                    data: entry.data.usb_hub.as_ref()?,
                    entry,
                })
            })
            .flat_map(|hub| {
                [
                    vbus_detect(cx, &hub),
                    open_straps(cx, &hub),
                    soldered_ports(cx, &hub),
                ]
            })
            .flatten()
            .collect()
    }
}

impl Hub<'_> {
    fn pin(&self, cx: &Ctx, name: &str) -> Option<PinId> {
        match named_pins(cx.view(), self.part, &[name.to_owned()])[..] {
            [pin] => Some(pin),
            _ => None,
        }
    }

    /// What holds a pin without firmware; nothing for one without a net
    fn level(&self, cx: &Ctx, pin: PinId) -> Level {
        cx.board()
            .pin(pin)
            .net
            .map(|net| level(cx, net))
            .unwrap_or_default()
    }

    /// Whether resistors hold a strap high; `None` for one pulled both ways, held by nothing or by another part
    fn reads(&self, cx: &Ctx, name: &str) -> Option<bool> {
        let held = self.level(cx, self.pin(cx, name)?);
        match (held.up.is_empty(), held.down.is_empty()) {
            (false, true) => Some(true),
            (true, false) => Some(false),
            _ => None,
        }
    }

    /// The hub configures itself from its straps
    fn reads_straps(&self, cx: &Ctx) -> bool {
        self.reads(cx, &self.data.straps_when_low) == Some(false)
    }

    fn reached(&self, cx: &Ctx, lines: &[String]) -> Reached {
        let b = cx.board();
        let mut out = Reached::default();
        for net in named_pins(cx.view(), self.part, lines)
            .into_iter()
            .filter_map(|pin| b.pin(pin).net)
        {
            let far = cx.conduction().reach(cx.power(), net, Mode::Logic, LINE);
            for pin in far
                .iter()
                .map(|path| path.end)
                .filter(|end| !cx.power().is_power_net(*end))
                .chain([net])
                .flat_map(|n| net_pins(b, n))
            {
                let part = b.pin(pin).part;
                if part == self.part || !cx.fitted(part) {
                    continue;
                }
                if usb_kind(cx, part).is_some() {
                    out.connectors.insert(part);
                }
                let hub = cx
                    .part_data()
                    .get(part)
                    .is_some_and(|e| e.data.usb_hub.is_some());
                if hub || cx.classes().get(part).is_programmable() {
                    out.devices.insert(part);
                }
            }
        }
        out
    }

    fn finding<'c, 'a>(&self, cx: &'c Ctx<'a>, key: &str) -> FindingBuilder<'c, 'a> {
        let name = &cx.board().part(self.part).designator;
        cx.finding(&META).part(self.part).key(key).fact(
            format!("{name} configuration"),
            &self.data.doc,
            Provenance::PartDb {
                file: self.entry.file.clone(),
                entry: self.entry.entry.clone(),
            },
        )
    }
}

/// The VBUS detect input left open, or on the hub's own supply although the host is behind a connector. A supply made
/// from that connector's VBUS alone comes and goes with the host, so it may stand for VBUS.
fn vbus_detect(cx: &Ctx, hub: &Hub) -> Option<Finding> {
    let b = cx.board();
    let name = &b.part(hub.part).designator;
    let pin = hub.pin(cx, &hub.data.vbus_detect)?;
    let shown = pin_list(cx, &[pin]);
    let held = hub.level(cx, pin);
    if held.up.is_empty() {
        if !held.down.is_empty() || held.may_be_held(cx, pin) {
            return None;
        }
        return Some(
            hub.finding(cx, "vbus open")
                .related_pins([pin])
                .message(format!(
                    "{shown} is not connected: {name} watches the host's VBUS there and may never connect to the host"
                ))
                .fix("the upstream connector's VBUS through the divider of the datasheet")
                .build(),
        );
    }
    let connectors = hub.reached(cx, &hub.data.upstream).connectors;
    let supplies: BTreeSet<NetId> = b
        .part(hub.part)
        .pins
        .iter()
        .filter_map(|p| b.pin(*p).net)
        .filter(|net| cx.power().is_rail(*net))
        .collect();
    let tie = Level::strongest(&held.up).filter(|tie| supplies.contains(&tie.to))?;
    let from_host = |net: NetId| connectors.iter().any(|c| made_from_vbus(cx, *c, net));
    if connectors.is_empty() || held.up.len() > 1 || from_host(tie.to) {
        return None;
    }
    Some(
        hub.finding(cx, "vbus tied")
            .related_pins([pin])
            .related_parts(connectors.iter().copied())
            .related_nets([tie.to])
            .severity(Severity::Warning)
            .message(format!(
                "{shown} is held high from {name}'s own supply {}, but the host is behind {}: the hub signals a \
                 connection with no host there, and does not see the host switch VBUS off",
                b.net(tie.to).name,
                designators(cx, connectors.iter().copied())
            ))
            .fix("the upstream connector's VBUS through the divider of the datasheet")
            .build(),
    )
}

/// Whether a rail comes from a connector's VBUS and nothing else: through converters with one power input each
fn made_from_vbus(cx: &Ctx, connector: PartId, rail: NetId) -> bool {
    let b = cx.board();
    let contacts = b
        .part(connector)
        .pins
        .iter()
        .map(|pin| b.pin(*pin))
        .filter(|pin| pin.name.to_uppercase().starts_with("VBUS"))
        .filter_map(|pin| pin.net);
    let vbus = joined(cx, contacts, true);
    let mut net = rail;
    for _ in 0..=CONVERTERS_MAX {
        if vbus.contains(&net) {
            return true;
        }
        let Some(input) = cx.power_tree().made_by(net).and_then(|c| c.power_input) else {
            return false;
        };
        net = input;
    }
    false
}

/// The mode pins that nothing holds, and the strap pins when the hub reads them
fn open_straps(cx: &Ctx, hub: &Hub) -> Option<Finding> {
    let straps: &[String] = if hub.reads_straps(cx) {
        &hub.data.non_removable
    } else {
        &[]
    };
    let open: Vec<PinId> = hub
        .data
        .mode
        .iter()
        .chain(straps)
        .filter_map(|name| hub.pin(cx, name))
        .filter(|pin| {
            let held = hub.level(cx, *pin);
            held.up.is_empty() && held.down.is_empty() && !held.may_be_held(cx, *pin)
        })
        .collect();
    if open.is_empty() {
        return None;
    }
    let name = &cx.board().part(hub.part).designator;
    Some(
        hub.finding(cx, "open")
            .related_pins(open.iter().copied())
            .message(format!(
                "nothing holds {} of {name}, which reads its configuration there at reset and has no pull inside: it \
                 may start in any mode",
                pin_list(cx, &open)
            ))
            .fix("a resistor to the supply or to ground at each pin, for the configuration the board needs")
            .build(),
    )
}

/// The straps that count the soldered ports against what the ports go to: a port with a USB connector that is counted,
/// or the first port with a soldered device that is not
fn soldered_ports(cx: &Ctx, hub: &Hub) -> Option<Finding> {
    if !hub.reads_straps(cx) {
        return None;
    }
    let names = &hub.data.non_removable;
    let mut counted = 0;
    for (bit, name) in names.iter().enumerate() {
        counted |= usize::from(hub.reads(cx, name)?) << bit;
    }
    let pins: Vec<PinId> = names.iter().filter_map(|n| hub.pin(cx, n)).collect();
    let ports: Vec<Reached> = hub.data.ports.iter().map(|p| hub.reached(cx, p)).collect();
    let name = &cx.board().part(hub.part).designator;
    let straps = pin_list(cx, &pins);
    let wrong = ports
        .iter()
        .take(counted)
        .position(|port| !port.connectors.is_empty() && port.devices.is_empty());
    let builder = if let Some(i) = wrong {
        let connectors = ports[i].connectors.iter().copied();
        hub.finding(cx, "removable port")
            .severity(Severity::Warning)
            .related_parts(connectors.clone())
            .message(format!(
                "{straps} mark the first {counted} ports of {name} as soldered devices, but port {} goes to {}: the \
                 host is told that nothing can be unplugged there",
                i + 1,
                designators(cx, connectors)
            ))
    } else {
        let next = ports
            .get(counted)
            .filter(|port| port.connectors.is_empty() && !port.devices.is_empty())?;
        let devices = next.devices.iter().copied();
        hub.finding(cx, "soldered port")
            .severity(Severity::Suggestion)
            .related_parts(devices.clone())
            .message(format!(
                "port {} of {name} goes to {} on this board, but {straps} mark it as removable: the host shows a \
                 soldered device as one that can be unplugged",
                counted + 1,
                designators(cx, devices)
            ))
    };
    Some(
        builder
            .related_pins(pins)
            .input("ports marked as soldered", counted)
            .fix("straps that count the ports with soldered devices, which have to be the first ones")
            .build(),
    )
}

inventory::submit!(Registered(&Usb14));

#[cfg(test)]
mod tests {
    #[test]
    fn hub_straps() {
        // U1: VBUS_DET on the 3.3 V rail that no USB host feeds. U2: CFG_SEL1 and NON_REM1 open. U3: port 1 goes to a
        // connector but is marked as soldered. U4: VBUS_DET open. Right: U5 with the divider, a soldered MCU at port 1
        // and the straps for it
        let found = crate::testing::fingerprints(&super::Usb14, "usb-14_hub_straps");
        assert_eq!(
            found,
            [
                "USB-14:part U1",
                "USB-14:part U2",
                "USB-14:part U3",
                "USB-14:part U4"
            ],
            "{found:?}"
        );
    }
}
