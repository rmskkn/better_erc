//! `USB-12` Self-powered USB device without VBUS detection

use super::usb_vbus::joined;
use super::usb_vbus_ports::{cc_lines, device_port};
use super::{cc_path, connected, vbus_nets};
use crate::hs::pair_links::usb_half;
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::names::Half;
use erc_analysis::pins::{Drive, PinUse};
use erc_analysis::power_states::OffWhile;
use erc_analysis::pull::pulls;
use erc_model::{Fact, NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Usb12;

static META: CheckMeta = CheckMeta {
    id: "USB-12",
    category: "USB",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::PartDb,
        Need::Conduction,
        Need::PowerStates,
    ],
    overlaps: &[],
    params: &[],
};

/// The USB controller of a device port
struct Device {
    pin: PinId,
    /// What feeds the pin, and with it the pull-up inside
    supply: NetId,
    /// The nets the port's D+ line runs over
    line: BTreeSet<NetId>,
}

impl Check for Usb12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The device ports whose controller can have power while VBUS is off, with nothing that tells it so: no line from
    /// VBUS or CC to a pin of it or of an MCU, and no pull-up on D+ that goes away with VBUS. A hub has a strap of its
    /// own for this, `USB-14`.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for port in cx
            .view()
            .fitted_components()
            .filter(|p| device_port(cx, *p))
        {
            let vbus = vbus_nets(cx, port);
            for device in devices(cx, port) {
                let off = vbus
                    .iter()
                    .find_map(|net| cx.power_states().off_while(*net, device.supply));
                let Some(off) = off else {
                    continue;
                };
                let own = joined(cx, vbus.iter().copied(), true);
                let knows = told(cx, port, &own, &device)
                    || switched_pull_up(cx, &own, &off.value, &device);
                if !knows {
                    out.push(finding(cx, port, &device, &off));
                }
            }
        }
        out
    }
}

/// A signal line's nets: `net` and those behind resistors, channels and buffers, rails and grounds left out
fn line(cx: &Ctx, net: NetId) -> BTreeSet<NetId> {
    let far = cx
        .conduction()
        .reach(cx.power(), net, Mode::Logic, Limits::default());
    far.into_iter()
        .map(|path| path.end)
        .chain([net])
        .filter(|n| !cx.power().is_power_net(*n))
        .collect()
}

/// The D+ pins of ICs on a connector's D+ line, hubs and parts that only pass the line on left out
fn devices(cx: &Ctx, port: PartId) -> Vec<Device> {
    let b = cx.board();
    let contacts = b.part(port).pins.iter().copied();
    let nets: BTreeSet<NetId> = contacts
        .filter(|pin| usb_half(cx, *pin) == Some(Half::Pos))
        .filter_map(|pin| connected(cx, pin))
        .flat_map(|net| line(cx, net))
        .collect();
    let mut out = Vec::new();
    for net in &nets {
        for pin in net_pins(b, *net) {
            let part = b.pin(pin).part;
            let hub = cx
                .part_data()
                .get(part)
                .is_some_and(|entry| entry.data.usb_hub.is_some());
            let passes_on = cx.conduction().edges_at(*net).any(|e| e.part == part);
            if part == port
                || !cx.fitted(part)
                || !cx.classes().get(part).is_ic()
                || hub
                || passes_on
                || usb_half(cx, pin) != Some(Half::Pos)
            {
                continue;
            }
            let model = cx.pins().get(pin);
            if let Some(supply) = model.and_then(|p| p.supply.as_ref()) {
                out.push(Device {
                    pin,
                    supply: supply.value,
                    line: nets.clone(),
                });
            }
        }
    }
    out
}

/// Whether a pin of the controller or of an MCU can tell that VBUS is there: on VBUS itself or behind resistors,
/// behind a transistor with its gate or base there, behind an IC on VBUS that reports to it, or on a CC line
fn told(cx: &Ctx, port: PartId, vbus: &BTreeSet<NetId>, device: &Device) -> bool {
    let b = cx.board();
    let own = b.pin(device.pin).part;
    let listens = |net: NetId| {
        !device.line.contains(&net)
            && net_pins(b, net).any(|pin| {
                let part = b.pin(pin).part;
                cx.fitted(part) && (part == own || cx.classes().get(part).is_programmable())
            })
    };
    let near: BTreeSet<NetId> = vbus
        .iter()
        .flat_map(|net| line(cx, *net))
        .chain(vbus.iter().copied())
        .collect();
    if near.iter().any(|net| listens(*net)) {
        return true;
    }
    let mut on_cc = cc_lines(cx, port)
        .into_iter()
        .flat_map(|(_, net)| cc_path(cx, net));
    if on_cc.any(listens) {
        return true;
    }
    near.iter()
        .flat_map(|net| net_pins(b, *net))
        .filter(|pin| cx.fitted(b.pin(*pin).part))
        .flat_map(|pin| outputs(cx, pin))
        .flat_map(|net| line(cx, net))
        .any(listens)
}

/// The nets that a part on VBUS sets in turn: those of a transistor with its gate or base on it, those of an IC's
/// outputs. A switch or translator only passes on what others drive.
fn outputs(cx: &Ctx, pin: PinId) -> Vec<NetId> {
    let b = cx.board();
    let part = b.pin(pin).part;
    let class = cx.classes().get(part);
    let transistor =
        class.is_transistor() && matches!(cx.pins().what(pin), Some(PinUse::Gate | PinUse::Base));
    let ic = class.is_ic() && !class.is_translator() && class != PartClass::AnalogSwitch;
    if !transistor && !ic {
        return Vec::new();
    }
    let others = b.part(part).pins.iter().copied().filter(|p| *p != pin);
    others
        .filter(|p| transistor || cx.pins().drive(*p).is_some_and(|d| d != Drive::Input))
        .filter_map(|p| b.pin(p).net)
        .filter(|net| !cx.power().is_power_net(*net))
        .collect()
}

/// Whether D+ has a pull-up on the board that goes away with VBUS, or that a pin switches
fn switched_pull_up(cx: &Ctx, vbus: &BTreeSet<NetId>, off: &OffWhile, device: &Device) -> bool {
    device.line.iter().any(|net| {
        let pulls = pulls(
            cx.view(),
            cx.classes(),
            cx.values(),
            cx.power(),
            cx.feeds(),
            *net,
        );
        let gone = |to: NetId| vbus.contains(&to) || cx.power_states().needs(to, off.off);
        !pulls.switched.is_empty() || pulls.up.iter().any(|pull| gone(pull.to))
    })
}

fn finding(cx: &Ctx, port: PartId, device: &Device, off: &Fact<OffWhile>) -> Finding {
    let b = cx.board();
    let own = b.pin(device.pin).part;
    let name = &b.part(own).designator;
    let connector = &b.part(port).designator;
    let (vbus, supply) = (&b.net(off.value.off).name, &b.net(off.value.on).name);
    cx.finding(&META)
        .part(port)
        .pin(device.pin)
        .related_parts([own])
        .related_nets([off.value.off, off.value.on])
        .related_parts(off.value.parts(b))
        .related_pins(off.value.pins())
        .message(format!(
            "{name} is the USB device at {connector} and can have power without the host: {vbus} is off while \
             {supply} is on when {}. Nothing tells {name} that VBUS is gone, so {} keeps its pull-up on and feeds \
             the unpowered host",
            off.value.reason(b),
            pin_list(cx, &[device.pin]),
        ))
        .fact("power state", &off.value.state, off.source.clone())
        .fix(
            "VBUS through a divider (USB-13) to the controller's VBUS-sense pin or a GPIO, and the pull-up on only \
             while VBUS is there",
        )
        .build()
}

inventory::submit!(Registered(&Usb12));

#[cfg(test)]
mod tests {
    #[test]
    fn devices_blind_to_vbus() {
        // U1 runs from a battery as well as from J1, and only D+, D- and the grounds go between them. Right: U2 with a
        // divider from VBUS, U3 that only VBUS feeds
        let found = crate::testing::fingerprints(&super::Usb12, "usb-12_battery_devices");
        assert_eq!(found, ["USB-12:part J1|pin U1.34"], "{found:?}");
    }
}
