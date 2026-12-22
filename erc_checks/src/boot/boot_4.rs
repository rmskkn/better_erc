//! `BOOT-4` Boot pin wired but ignored by the factory option bytes or fuses

use super::boot_pins::{Level, level, role_source, with_role};
use crate::meta::*;
use crate::mux::mux_pins::shown;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_model::part_data::ResetRole;
use erc_model::{NetId, PartId, PinId};
use std::collections::BTreeSet;

pub struct Boot4;

static META: CheckMeta = CheckMeta {
    id: "BOOT-4",
    category: "BOOT",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::PinFunctions,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// Most pins of a header whose jumper cap joins a pin to a rail
const JUMPER_PINS_MAX: usize = 3;

/// What a net's name holds when it also carries the debug clock, whose header is no boot control
const DEBUG_CLOCKS: [&str; 3] = ["SWCLK", "SWCK", "TCK"];

impl Check for Boot4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The BOOT0 pins that the option bytes as delivered do not read, with something on the board that is there to
    /// drive BOOT0 high
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        with_role(cx, ResetRole::Boot0Ignored)
            .filter_map(|pin| {
                let controls = controls(cx, pin, &level(cx, cx.board().pin(pin).net?));
                (!controls.is_empty()).then(|| finding(cx, pin, controls))
            })
            .collect()
    }
}

fn finding(cx: &Ctx, pin: PinId, controls: BTreeSet<PartId>) -> Finding {
    let name = shown(cx.board(), pin);
    cx.finding(&META)
        .pin(pin)
        .message(format!(
            "{name} has a boot control, {}, but the chip as delivered takes BOOT0 from its option bytes and does not read the pin: the control works only after a programming step",
            designators(cx, controls.iter().copied())
        ))
        .related_parts(controls)
        .fact(
            format!("{name} at reset"),
            "BOOT0, not read with the option bytes as delivered",
            role_source(),
        )
        .fix("clear nBOOT_SEL in the option bytes in production and say so in the bring-up notes, or drop the control and enter the ROM bootloader from firmware")
        .build()
}

/// The parts that can only be there to set BOOT0: a button, transistor or analog switch to a rail, a jumper header
/// to a rail, a connector on a net named after the boot pin. The pin is SWCLK too, so a pull or a debug header says
/// nothing.
fn controls(cx: &Ctx, pin: PinId, held: &Level) -> BTreeSet<PartId> {
    let b = cx.board();
    let switched = held.nets.iter().flat_map(|net| {
        cx.conduction()
            .edges_at(*net)
            .filter(|e| {
                let switches = matches!(
                    e.element,
                    Element::Switch | Element::PassGate | Element::Transistor { .. }
                );
                switches && cx.power().is_rail(e.far(*net))
            })
            .map(|e| e.part)
    });
    let headers = held.others(cx, pin).filter_map(|p| {
        let part = b.pin(p).part;
        let on_boot_net = b.pin(p).net.is_some_and(|net| named_boot(cx, net));
        let header = cx.classes().get(part).is_connector();
        (header && (on_boot_net || jumper(cx, part, held))).then_some(part)
    });
    switched.chain(headers).collect()
}

/// Whether a small header has a rail pin beside the boot pin, and nothing else but ground
fn jumper(cx: &Ctx, header: PartId, held: &Level) -> bool {
    let b = cx.board();
    let nets: Vec<Option<NetId>> = b.part(header).pins.iter().map(|p| b.pin(*p).net).collect();
    let rail = |net: NetId| cx.power().is_rail(net);
    let known = |net: NetId| rail(net) || cx.power().is_ground(net) || held.nets.contains(&net);
    nets.len() <= JUMPER_PINS_MAX
        && nets.iter().flatten().any(|net| rail(*net))
        && nets.iter().all(|net| net.is_some_and(known))
}

/// Whether a label names the net after the boot pin, and not after the debug clock on the same pin
fn named_boot(cx: &Ctx, net: NetId) -> bool {
    let net = cx.board().net(net);
    let name = net.name.rsplit('/').next().unwrap_or("").to_uppercase();
    !net.labels.is_empty()
        && name.contains("BOOT")
        && !DEBUG_CLOCKS.iter().any(|clock| name.contains(clock))
}

inventory::submit!(Registered(&Boot4));

#[cfg(test)]
mod tests {
    #[test]
    fn ignored_boot_controls() {
        // A button on U1, a jumper header on U2, a transistor on U3, a header on a net named after the pin on U4.
        // Right: U5 with a debug header, U6 with a pull-down, U7 of a family that reads the pin
        let found = crate::testing::fingerprints(&super::Boot4, "boot-4_ignored_boot_pin");
        assert_eq!(
            found,
            [
                "BOOT-4:pin U1.36",
                "BOOT-4:pin U2.36",
                "BOOT-4:pin U3.36",
                "BOOT-4:pin U4.36",
            ],
            "{found:?}"
        );
    }
}
