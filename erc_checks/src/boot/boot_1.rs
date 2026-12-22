//! `BOOT-1` Boot or strapping pin with no defined level at reset

use super::boot_pins::{Level, level, role_source, with_role};
use crate::meta::*;
use crate::mux::mux_pins::shown;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::pins::Drive;
use erc_model::part_data::ResetRole;
use erc_model::{PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Boot1;

static META: CheckMeta = CheckMeta {
    id: "BOOT-1",
    category: "BOOT",
    severity: Severity::Error,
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

impl Check for Boot1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The BOOT0 pins an MCU as delivered reads at reset that no resistor, rail or output holds: open, or with only
    /// buttons, headers, capacitors, inputs and other MCUs' GPIOs on their net
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        with_role(cx, ResetRole::Boot0)
            .filter_map(|pin| judge(cx, pin))
            .collect()
    }
}

fn judge(cx: &Ctx, pin: PinId) -> Option<Finding> {
    let b = cx.board();
    if cx.pins().get(pin).is_some_and(|p| p.pull.is_some()) {
        return None;
    }
    let held = b
        .pin(pin)
        .net
        .map_or_else(Level::default, |net| level(cx, net));
    let tied = !held.up.is_empty() || !held.down.is_empty();
    if tied || held.always_set_by_part(cx, pin) || held.others(cx, pin).any(|p| may_hold(cx, p)) {
        return None;
    }
    let around: BTreeSet<PartId> = held
        .others(cx, pin)
        .map(|p| b.pin(p).part)
        .filter(|p| !cx.classes().get(*p).is_resistor())
        .collect();
    let why = if around.is_empty() {
        "is open".to_owned()
    } else {
        format!(
            "goes only to {}, with no pull",
            designators(cx, around.iter().copied())
        )
    };
    Some(
        cx.finding(&META)
            .pin(pin)
            .related_parts(around)
            .message(format!(
                "{} {why}: it floats while the chip reads it at reset, and a high level does not start the flash",
                shown(b, pin)
            ))
            .fact(
                format!("{} at reset", shown(b, pin)),
                "BOOT0, read with the option bytes as delivered",
                role_source(),
            )
            .fix("a pull-down of about 10 kΩ to start from the flash")
            .build(),
    )
}

/// Whether the model cannot rule out that a pin holds the net at reset. Another MCU's GPIO is an input until its
/// firmware runs.
fn may_hold(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let class = cx.classes().get(part);
    if class.is_programmable()
        || class.is_connector()
        || class.is_capacitor()
        || class.is_diode()
        || class.is_switch()
        || class.is_mechanical()
        || class == PartClass::TestPoint
    {
        return false;
    }
    if class.is_ic() {
        return cx.pins().drive(pin) != Some(Drive::Input);
    }
    // A resistor followed to its other end holds nothing by itself; an array whose elements do not pair may
    let followed = cx
        .board()
        .pin(pin)
        .net
        .is_some_and(|net| cx.conduction().edges_at(net).any(|e| e.part == part));
    !(followed && (class.is_resistor() || class.is_dc_tie() || class == PartClass::Inductor))
}

inventory::submit!(Registered(&Boot1));

#[cfg(test)]
mod tests {
    #[test]
    fn floating_boot_pins() {
        // U1 with BOOT0 open, U2 with only a button to the rail and a test point, U3 with only an I2C header behind
        // a resistor. Right or not judged: U4 pulled down, U5 on ground, U6 of a family that ignores the pin as
        // delivered, U7 driven by a gate, U8 with a jumper header to rail or ground
        let found = crate::testing::fingerprints(&super::Boot1, "boot-1_floating_boot_pin");
        assert_eq!(
            found,
            ["BOOT-1:pin U1.94", "BOOT-1:pin U2.61", "BOOT-1:pin U3.61"],
            "{found:?}"
        );
    }
}
