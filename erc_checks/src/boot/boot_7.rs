//! `BOOT-7` Boot memory on pins or a bus the ROM cannot boot from

use super::boot_pins::level;
use crate::mem::line_nets;
use crate::meta::*;
use crate::mux::mux_pins::shown;
use crate::ser::spi_lines::spi_slave;
use crate::text::designators;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_model::class::MemoryKind;
use erc_model::part_data::PartEntry;
use erc_model::{PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

pub struct Boot7;

static META: CheckMeta = CheckMeta {
    id: "BOOT-7",
    category: "BOOT",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// A flash memory that another pin of the MCU selects than the one its ROM boots from
struct Stray {
    flash: PartId,
    /// The flash's chip select
    select: PinId,
    /// The MCU's pin that drives it
    host: PinId,
}

impl Check for Boot7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The MCUs without flash of their own whose ROM boots through one chip select, with no memory to boot from on
    /// it and a flash on another of their pins
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.part_data()
            .entries
            .iter()
            .filter_map(|(part, entry)| judge(cx, *part, entry))
            .collect()
    }
}

fn judge(cx: &Ctx, part: PartId, entry: &PartEntry) -> Option<Finding> {
    if entry.data.figures.contains_key("flash_in_package") {
        return None;
    }
    let data = entry
        .data
        .pins
        .iter()
        .find(|p| p.boot_select == Some(true))?;
    let [select] = named_pins(cx.view(), part, &data.names)[..] else {
        return None;
    };
    let others = without_flash(cx, select)?;
    let strays = strays(cx, part, select);
    let first = strays.first()?;
    let b = cx.board();
    let name = shown(b, select);
    let on_it = if others.is_empty() {
        "nothing is".to_owned()
    } else {
        format!("only {} is", designators(cx, others.iter().copied()))
    };
    Some(
        cx.finding(&META)
            .pin(select)
            .parts(strays.iter().map(|s| s.flash))
            .related_parts(others)
            .related_pins(strays.iter().flat_map(|s| [s.select, s.host]))
            .message(format!(
                "flash {} is selected by {}, but the chip's ROM boots only from a memory on {name}, and {on_it} there: the chip has no flash of its own and nothing to start from",
                designators(cx, strays.iter().map(|s| s.flash)),
                shown(b, first.host)
            ))
            .fact(
                format!("{name} boot"),
                format!("the chip select the ROM boots from ({})", data.doc),
                Provenance::PartDb {
                    file: entry.file.clone(),
                    entry: entry.entry.clone(),
                },
            )
            .fix(format!(
                "the flash to start from on {name}, any other memory on the second chip select"
            ))
            .build(),
    )
}

/// The memories that lose their contents on the boot chip select, when nothing on it may be a flash or another way
/// to start the chip: `None` for a pin held low, which selects the ROM's bootloaders, and for a connector, another
/// chip or a part of no known class.
fn without_flash(cx: &Ctx, select: PinId) -> Option<BTreeSet<PartId>> {
    let ram = PartClass::Memory {
        kind: Some(MemoryKind::Sram),
    };
    let mut memories = BTreeSet::new();
    let Some(net) = connected(cx, select) else {
        return Some(memories);
    };
    let held = level(cx, net);
    if cx.power().is_power_net(net) || !held.down.is_empty() {
        return None;
    }
    for pin in held.others(cx, select) {
        let part = cx.board().pin(pin).part;
        let class = cx.classes().get(part);
        if class == ram {
            memories.insert(part);
            continue;
        }
        let harmless = class.is_resistor()
            || class.is_capacitor()
            || class.is_diode()
            || class.is_switch()
            || class.is_dc_tie()
            || class == PartClass::TestPoint;
        if !harmless {
            return None;
        }
    }
    Some(memories)
}

/// The SPI flash memories that a pin of `mcu` other than `boot` selects, directly or through a series part
fn strays(cx: &Ctx, mcu: PartId, boot: PinId) -> Vec<Stray> {
    let b = cx.board();
    let flash = PartClass::Memory {
        kind: Some(MemoryKind::Flash),
    };
    cx.view()
        .fitted_components()
        .filter(|part| cx.classes().get(*part) == flash)
        .filter_map(|part| {
            let slave = spi_slave(cx, part)?;
            slave.selects.into_iter().find_map(|select| {
                let net = connected(cx, select)?;
                if cx.power().is_power_net(net) {
                    return None;
                }
                let host = line_nets(cx, net)
                    .into_iter()
                    .flat_map(|n| net_pins(b, n))
                    .find(|p| b.pin(*p).part == mcu && *p != boot)?;
                Some(Stray {
                    flash: part,
                    select,
                    host,
                })
            })
        })
        .collect()
}

inventory::submit!(Registered(&Boot7));

#[cfg(test)]
mod tests {
    #[test]
    fn boot_memory_off_the_boot_select() {
        // The flash U2 of U1 on GPIO0, with a PSRAM on QSPI_SS; the flash U5 of U4 on GPIO8 with QSPI_SS open but
        // for a pull-up and a button. Right or not judged: U6 with its flash on QSPI_SS and a PSRAM on GPIO0, U9
        // with flash in its package, U11 with QSPI_SS held low for the serial bootloader
        let found = crate::testing::fingerprints(&super::Boot7, "boot-7_flash_on_second_select");
        assert_eq!(
            found,
            ["BOOT-7:part U2|pin U1.60", "BOOT-7:part U5|pin U4.60"],
            "{found:?}"
        );
    }
}
