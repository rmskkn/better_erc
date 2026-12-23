//! `BOOT-3` Strapping pin pulled to a mode the design does not want

use super::boot_pins::{Level, Tie, level, role_source, with_role};
use crate::meta::*;
use crate::mux::mux_pins::shown;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::part_data::ResetRole;
use erc_model::{PartId, PinId, Unit};

pub struct Boot3;

static META: CheckMeta = CheckMeta {
    id: "BOOT-3",
    category: "BOOT",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::PinFunctions,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "high_share",
            default: 0.7,
            unit: "",
            doc: "share of the rail from which BOOT0 reads high, for a pin with a pull-up and a pull-down",
            choices: &[],
        },
        Param {
            name: "strong_pull_down",
            default: 10e3,
            unit: "ohm",
            doc: "largest resistance to ground that holds a boot pin low against the chip's internal pull-up",
            choices: &[],
        },
    ],
};

impl Check for Boot3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The boot pins whose resistors select another memory than the flash: BOOT0 of an STM32 high, QSPI_SS of an
    /// RP2350 low. A pin that a push-pull output, a latching switch or a jumper header sets too is chosen on the board and
    /// left alone.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let high = with_role(cx, ResetRole::Boot0).filter_map(|pin| {
            let held = held(cx, pin)?;
            if held.share()? < cx.param(&META, "high_share") {
                return None;
            }
            finding(cx, pin, Level::strongest(&held.up)?, true)
        });
        let low = with_role(cx, ResetRole::BootLow).filter_map(|pin| {
            let held = held(cx, pin)?;
            let tie = Level::strongest(&held.down)?;
            if !held.up.is_empty() || tie.ohms? > cx.param(&META, "strong_pull_down") {
                return None;
            }
            finding(cx, pin, tie, false)
        });
        high.chain(low).collect()
    }
}

/// What the resistors on a pin's net do, when nothing else sets its level
fn held(cx: &Ctx, pin: PinId) -> Option<Level> {
    let held = level(cx, cx.board().pin(pin).net?);
    (!held.set_by_part(cx, pin)).then_some(held)
}

fn finding(cx: &Ctx, pin: PinId, tie: &Tie, high: bool) -> Option<Finding> {
    let b = cx.board();
    let net = b.pin(pin).net?;
    let to = &b.net(tie.to).name;
    let holds = if tie.parts.is_empty() {
        format!("is on {to}")
    } else {
        format!(
            "is pulled to {to} by {}",
            designators(cx, tie.parts.iter().copied())
        )
    };
    let (starts, role, fix) = if high {
        (
            "BOOT0 is high at reset and the chip starts its ROM bootloader or SRAM instead of the flash",
            "BOOT0, read with the option bytes as delivered",
            "a pull-down on the pin, and a signal that idles high on another pin",
        )
    } else {
        (
            "it is low at reset and the chip starts its USB bootloader instead of the flash",
            "low starts the USB bootloader",
            "no pull-down: the chip's own pull-up starts the flash, a button to ground the bootloader",
        )
    };
    let mut f = cx
        .finding(&META)
        .net(net)
        .pin(pin)
        .related_parts(tie.parts.iter().copied())
        .related_nets([tie.to])
        .message(format!("{} {holds}: {starts}", shown(b, pin)))
        .fact(format!("{} at reset", shown(b, pin)), role, role_source())
        .input("high", high);
    for part in &tie.parts {
        f = value_fact(cx, f, *part);
    }
    Some(f.fix(fix).build())
}

/// Adds a resistor's value as a fact and an input of the verdict
fn value_fact<'c, 'a>(
    cx: &Ctx,
    f: crate::finding::FindingBuilder<'c, 'a>,
    part: PartId,
) -> crate::finding::FindingBuilder<'c, 'a> {
    let name = &cx.board().part(part).designator;
    let value = cx.values().get(part);
    match (value.value, &value.source) {
        (Some(ohms), Some(source)) => f
            .fact(name, format_si(ohms, Unit::Ohm), source.clone())
            .input(format!("{name}.value"), ohms),
        _ => f,
    }
}

inventory::submit!(Registered(&Boot3));

#[cfg(test)]
mod tests {
    #[test]
    fn boot_pins_at_the_wrong_level() {
        // The I2C pull-up R1 on PB8-BOOT0 of U1, BOOT0 of U2 on the rail, a strong pull-up R3 against the pull-down
        // R4 on U3, QSPI_SS of U4 pulled down. Right or not judged: U5 pulled down, U6 with a jumper header, U7 of a
        // family that ignores the pin as delivered, U8 pulled up like a flash's chip select. U10 behind 10 kΩ and U11
        // with two pull-ups stand at 0.91 and 0.71 of the rail; the button of U12 only pulls low while it is pressed.
        // Right: U13 with a button to the rail, U14 with a DIP switch to ground
        let found = crate::testing::fingerprints(&super::Boot3, "boot-3_wrong_boot_level");
        assert_eq!(
            found,
            [
                "BOOT-3:net /+3V3|pin U2.94",
                "BOOT-3:net /KEY|pin U12.94",
                "BOOT-3:net /LONG|pin U10.94",
                "BOOT-3:net /PAIR|pin U11.94",
                "BOOT-3:net /QSPI_SS1|pin U4.60",
                "BOOT-3:net /SCL|pin U1.61",
                "BOOT-3:net /STRAP|pin U3.61",
            ],
            "{found:?}"
        );
    }
}
