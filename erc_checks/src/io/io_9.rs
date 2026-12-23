//! `IO-9` Pins a part drives in its non-firmware modes: ROM bootloader outputs against the level the board holds

use crate::boot::boot_6_rom::{RomPort, rom_ports};
use crate::boot::boot_pins::{Level, Tie, level};
use crate::conn::protect::joined;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_model::{NetId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Io9;

static META: CheckMeta = CheckMeta {
    id: "IO-9",
    category: "IO",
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
    overlaps: &["IO-3"],
    params: &[Param {
        name: "high_min",
        default: 0.7,
        unit: "",
        doc: "the share of the bootloader's high level that must be left at an input, behind series resistors, for it to read high",
        choices: &[],
    }],
};

impl Check for Io9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The control inputs that a resistor holds low until firmware runs, on the line of a pin that the ROM bootloader
    /// of an MCU drives high while it looks for a host
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for port in rom_ports(cx) {
            for (pin, name) in port.pins.iter().zip(&port.data.pins) {
                if port.data.drives_high.contains(name) && seen.insert(*pin) {
                    out.extend(against_the_pull(cx, &port, *pin));
                }
            }
        }
        out
    }
}

fn against_the_pull(cx: &Ctx, port: &RomPort, pin: PinId) -> Option<Finding> {
    let net = connected(cx, pin)?;
    if cx.power().is_power_net(net) {
        return None;
    }
    let held = level(cx, net);
    // A divider from a rail is a signal to measure, no default
    if !held.up.is_empty() {
        return None;
    }
    let pull = Level::strongest(&held.down)?;
    let inputs = control_inputs(cx, &held, pin, pull.ohms?);
    (!inputs.is_empty()).then(|| finding(cx, port, pin, net, pull, &inputs))
}

/// The share of the pin's high level at a net `series` ohms away from it. The pull to ground measures `pull` ohms
/// from the pin and `from_net` ohms from the net: only the resistance ahead of it takes a share, none when it sits
/// at the pin.
fn share(pull: f64, from_net: f64, series: f64) -> f64 {
    if pull > 0.0 {
        (pull + from_net - series) / (2.0 * pull)
    } else {
        0.0
    }
}

/// The control inputs of other parts that the high level of `pin` reaches, with `pull` ohms between it and ground
fn control_inputs(cx: &Ctx, held: &Level, pin: PinId, pull: f64) -> Vec<PinId> {
    let b = cx.board();
    let Some(net) = b.pin(pin).net else {
        return Vec::new();
    };
    let high_min = cx.param(&META, "high_min");
    let mut out: Vec<PinId> = joined(cx, net, f64::INFINITY)
        .into_iter()
        .filter(|(n, _)| held.nets.contains(n))
        .filter(|(n, series)| {
            Level::strongest(&level(cx, *n).down)
                .and_then(|tie| tie.ohms)
                .is_some_and(|ohms| share(pull, ohms, *series) >= high_min)
        })
        .flat_map(|(n, _)| net_pins(b, n))
        .filter(|p| b.pin(*p).part != b.pin(pin).part && cx.fitted(b.pin(*p).part))
        .filter(|p| cx.pins().what(*p).is_some_and(is_control))
        .collect();
    out.sort();
    out
}

/// An input that switches or changes something by its level alone
fn is_control(what: PinUse) -> bool {
    what.runs_high().is_some()
        || matches!(
            what,
            PinUse::WriteProtect { .. }
                | PinUse::Hold { .. }
                | PinUse::Mode
                | PinUse::Direction
                | PinUse::Gate
                | PinUse::Base
        )
}

fn finding(
    cx: &Ctx,
    port: &RomPort,
    pin: PinId,
    net: NetId,
    pull: &Tie,
    inputs: &[PinId],
) -> Finding {
    let b = cx.board();
    let who = pin_list(cx, &[pin]);
    let holds = if pull.parts.len() > 1 {
        "hold"
    } else {
        "holds"
    };
    cx.finding(&META)
        .net(net)
        .pin(pin)
        .related_pins(inputs.iter().copied())
        .related_parts(pull.parts.iter().copied())
        .related_parts([port.mcu])
        .message(format!(
            "{} {holds} {} low until firmware runs, but the ROM bootloader of {} drives {who} high on {} while it looks for a host",
            designators(cx, pull.parts.iter().copied()),
            pin_list(cx, inputs),
            designators(cx, [port.mcu]),
            port.data.name,
        ))
        .fact(
            format!("{} in the ROM bootloader", b.pin_name(pin)),
            "driven high",
            Provenance::Datasheet {
                doc: port.data.doc.clone(),
            },
        )
        .fix("move the control to a pin that the ROM bootloader leaves alone, or make its high level the harmless one")
        .build()
}

inventory::submit!(Registered(&Io9));

#[cfg(test)]
mod tests {
    #[test]
    fn controls_on_bootloader_outputs() {
        // PA9 on the select of a switch, PD1 on the gate of a transistor behind 1 kΩ, PA9 of U20 on a gate behind
        // 4.7 kΩ with the pull-down at the pin. Right: PD1 of U20 with 10 kΩ ahead of a 10 kΩ pull-down, PA2 on an enable pulled
        // up, PC10 on a divider from a rail, PA6 on the enable of a part without a pull, PA10 (an input of the
        // bootloader) on a pulled-down enable, PB14 on a pulled-down logic input
        let found = crate::testing::fingerprints(&super::Io9, "io-9_bootloader_outputs");
        assert_eq!(
            found,
            [
                "IO-9:net /GATE_DRV|pin U1.39",
                "IO-9:net /LOAD_ON|pin U20.29",
                "IO-9:net /USB_SEL|pin U1.29"
            ],
            "{found:?}"
        );
    }
}
