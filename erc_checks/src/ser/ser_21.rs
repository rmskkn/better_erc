//! `SER-21` USB-UART bridge RTS and DTR wired to boot and reset, or deliberately not

use crate::boot::boot_6_rom::{RomPort, rom_ports};
use crate::meta::*;
use crate::mux::mux_pins::reached;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Mode;
use erc_analysis::graph::net_pins;
use erc_analysis::interface::usb_data;
use erc_analysis::pin_name::{PinFunction, states};
use erc_analysis::pins::{PinUse, named_pins};
use erc_model::part_data::ResetRole;
use erc_model::{PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Ser21;

static META: CheckMeta = CheckMeta {
    id: "SER-21",
    category: "SER",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// Most parts between a bridge and an MCU: series resistors, a jumper, a translator
const PARTS_MAX: usize = 4;

/// Words of a note on a sheet that says how the board gets into its bootloader
const NOTED: [&str; 4] = ["RTS", "DTR", "BOOTLOADER", "AUTO-PROGRAM"];

impl Check for Ser21 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Two cases on a USB-UART bridge. RTS or DTR sets an MCU's reset through nothing but resistors and diodes: a
    /// host that opens the port holds the MCU in reset. And a bridge on the UART of an MCU's ROM bootloader with RTS
    /// and DTR open, on a design whose sheets say nothing of it.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let ports = rom_ports(cx);
        let mut out = Vec::new();
        for bridge in cx.view().fitted_components() {
            let Some(bridge) = Bridge::of(cx, bridge) else {
                continue;
            };
            let holds = resets(cx, &bridge);
            if holds.is_empty() {
                out.extend(left_open(cx, &bridge, &ports));
            } else {
                out.extend(
                    holds
                        .into_iter()
                        .map(|(mcu, pairs)| held_finding(cx, &bridge, mcu, &pairs)),
                );
            }
        }
        out
    }
}

/// A USB-UART bridge by the names of its pins
struct Bridge {
    part: PartId,
    tx: Vec<PinId>,
    rx: Vec<PinId>,
    /// RTS and DTR
    modem: Vec<PinId>,
}

impl Bridge {
    fn of(cx: &Ctx, part: PartId) -> Option<Bridge> {
        let b = cx.board();
        let class = cx.classes().get(part);
        if !class.is_ic() || class.is_programmable() {
            return None;
        }
        let pins = &b.part(part).pins;
        let named = |wanted: &dyn Fn(&str) -> bool| -> Vec<PinId> {
            pins.iter()
                .copied()
                .filter(|p| wanted(&b.pin(*p).name))
                .collect()
        };
        if named(&|n| usb_data(n).is_some()).is_empty() {
            return None;
        }
        let bridge = Bridge {
            part,
            tx: named(&|n| states(n, PinFunction::UartTx)),
            rx: named(&|n| states(n, PinFunction::UartRx)),
            modem: named(&|n| states(n, PinFunction::UartRts) || is_dtr(n)),
        };
        let whole = !bridge.tx.is_empty() && !bridge.rx.is_empty() && !bridge.modem.is_empty();
        whole.then_some(bridge)
    }
}

/// `DTR`, `~{DTR}`, `DTR#`, `nDTR`, `DTR_N`
fn is_dtr(name: &str) -> bool {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| matches!(w.to_ascii_uppercase().as_str(), "DTR" | "NDTR" | "DTRN"))
}

/// The pins of an MCU that RTS and DTR set, each after the bridge's pin
type Pairs = Vec<(PinId, PinId)>;

/// The MCUs whose reset RTS or DTR sets, with those pins, and their boot pins set in the same way. A capacitor in
/// between only gives a pulse, and transistors are how a pair of them stays off with both lines asserted.
fn resets(cx: &Ctx, bridge: &Bridge) -> BTreeMap<PartId, Pairs> {
    let b = cx.board();
    let mut out: BTreeMap<PartId, Pairs> = BTreeMap::new();
    for modem in &bridge.modem {
        for pin in ends(cx, *modem, Mode::Dc) {
            let mcu = b.pin(pin).part;
            if cx.classes().get(mcu).is_programmable() && (is_reset(cx, pin) || is_boot(cx, pin)) {
                out.entry(mcu).or_default().push((*modem, pin));
            }
        }
    }
    out.retain(|_, pairs| pairs.iter().any(|(_, pin)| is_reset(cx, *pin)));
    out
}

/// The pins of other fitted parts that a pin's signal reaches
fn ends(cx: &Ctx, pin: PinId, mode: Mode) -> BTreeSet<PinId> {
    let b = cx.board();
    connected(cx, pin)
        .into_iter()
        .flat_map(|net| reached(cx, net, mode, PARTS_MAX))
        .flat_map(|net| net_pins(b, net))
        .filter(|p| b.pin(*p).part != b.pin(pin).part && cx.fitted(b.pin(*p).part))
        .collect()
}

/// The reset of a controller; the enable of a module such as an ESP32's is one
fn is_reset(cx: &Ctx, pin: PinId) -> bool {
    cx.mcu_pins().at_reset(pin).contains(&ResetRole::Reset)
        || matches!(
            cx.pins().what(pin),
            Some(PinUse::Reset { .. } | PinUse::Enable { .. })
        )
}

/// A pin read at reset
fn is_boot(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let by_role = cx.mcu_pins().at_reset(pin).iter().any(|role| {
        matches!(
            role,
            ResetRole::Boot0 | ResetRole::Boot0Ignored | ResetRole::BootLow
        )
    });
    by_role
        || cx.part_data().get(part).is_some_and(|entry| {
            entry
                .data
                .pins
                .iter()
                .filter(|data| data.strap.is_some())
                .any(|data| named_pins(cx.view(), part, &data.names).contains(&pin))
        })
}

fn held_finding(cx: &Ctx, bridge: &Bridge, mcu: PartId, pairs: &[(PinId, PinId)]) -> Finding {
    let who = designators(cx, [mcu]);
    let of = |wanted: &dyn Fn(PinId) -> bool| -> (Vec<PinId>, Vec<PinId>) {
        pairs
            .iter()
            .filter(|(_, pin)| wanted(*pin))
            .copied()
            .unzip()
    };
    let (lines, inputs) = of(&|pin| is_reset(cx, pin));
    let (boot_lines, boot_inputs) = of(&|pin| !is_reset(cx, pin));
    let boot = if boot_lines.is_empty() {
        String::new()
    } else {
        format!(
            ", and {} the boot pin {}",
            pin_list(cx, &boot_lines),
            pin_list(cx, &boot_inputs)
        )
    };
    cx.finding(&META)
        .part(bridge.part)
        .part(mcu)
        .related_pins(pairs.iter().flat_map(|(line, pin)| [*line, *pin]))
        .message(format!(
            "{} sets the reset {} of {who} without a transistor{boot}: a terminal program or driver that asserts the line when it opens the port holds {who} in reset",
            pin_list(cx, &lines),
            pin_list(cx, &inputs),
        ))
        .fix("two transistors crossed between RTS and DTR, so that both asserted together do nothing, or a capacitor in series with a pull-up for a pulse")
        .candidate()
        .build()
}

/// The finding on a bridge at a ROM bootloader's UART with RTS and DTR open and no word of it on the sheets
fn left_open(cx: &Ctx, bridge: &Bridge, ports: &[RomPort]) -> Option<Finding> {
    if bridge.modem.iter().any(|p| connected(cx, *p).is_some()) || is_noted(cx) {
        return None;
    }
    let lines = |pins: &[PinId]| -> BTreeSet<PinId> {
        pins.iter()
            .flat_map(|p| ends(cx, *p, Mode::Logic))
            .collect()
    };
    let (tx, rx) = (lines(&bridge.tx), lines(&bridge.rx));
    let port = ports.iter().find(|port| {
        let [a, b] = port.pins[..] else {
            return false;
        };
        let crossed = tx.contains(&a) && rx.contains(&b) || tx.contains(&b) && rx.contains(&a);
        crossed && (port.data.name.contains("UART") || port.data.name.contains("USART"))
    })?;
    let who = designators(cx, [port.mcu]);
    Some(
        cx.finding(&META)
            .part(bridge.part)
            .part(port.mcu)
            .related_pins(bridge.modem.iter().copied())
            .related_pins(port.pins.iter().copied())
            .message(format!(
                "{} is on {}, where the ROM bootloader of {who} listens, but {} go nowhere and no note says why: a flashing tool cannot start the bootloader by itself",
                designators(cx, [bridge.part]),
                port.data.name,
                pin_list(cx, &bridge.modem),
            ))
            .fact(
                format!("{who} ROM bootloader listens on"),
                &port.data.name,
                Provenance::Datasheet {
                    doc: port.data.doc.clone(),
                },
            )
            .fix("RTS and DTR to the reset and boot pins through the maker's transistor circuit, or a note on the sheet that they are left open and how to enter the bootloader by hand")
            .candidate()
            .build(),
    )
}

/// Whether a text on a sheet speaks of the lines or of the bootloader
fn is_noted(cx: &Ctx) -> bool {
    let speaks = |text: &str| {
        let text = text.to_uppercase();
        NOTED.iter().any(|word| text.contains(word))
    };
    cx.board().geometry.as_ref().is_some_and(|g| {
        g.sheets.iter().any(|sheet| {
            sheet.texts.iter().any(|t| speaks(&t.text.text))
                || sheet.text_boxes.iter().any(|t| speaks(&t.text.text))
        })
    })
}

inventory::submit!(Registered(&Ser21));

#[cfg(test)]
mod tests {
    #[test]
    fn modem_lines_of_bridges() {
        // U1 with RTS on the enable and DTR on the boot pin of U2 directly, U3 on the bootloader's UART of U4 with
        // both open. Right: U5 with crossed transistors to U6, U7 with a capacitor to the reset of U8, U9 on a UART
        // of U10 that its bootloader does not use
        let found = crate::testing::fingerprints(&super::Ser21, "ser-21_modem_lines");
        assert_eq!(
            found,
            ["SER-21:part U1|part U2", "SER-21:part U3|part U4"],
            "{found:?}"
        );
    }
}
