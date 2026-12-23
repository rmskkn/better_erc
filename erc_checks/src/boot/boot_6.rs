//! `BOOT-6` ROM bootloader interface not reachable from outside with the firmware dead

use super::boot_6_exit::{Exit, causes, exit};
use super::boot_6_rom::{RomPort, rom_ports};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_model::{PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Boot6;

static META: CheckMeta = CheckMeta {
    id: "BOOT-6",
    category: "BOOT",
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
    overlaps: &["LOGIC-5"],
    params: &[],
};

impl Check for Boot6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The MCUs whose ROM bootloader has an interface wired out of the board, none of them with a way that works
    /// before the MCU's own firmware has set up a part on it
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut by_mcu: BTreeMap<PartId, Vec<RomPort>> = BTreeMap::new();
        for port in rom_ports(cx) {
            by_mcu.entry(port.mcu).or_default().push(port);
        }
        by_mcu
            .into_iter()
            .filter_map(|(mcu, ports)| unreachable(cx, mcu, &ports))
            .collect()
    }
}

fn unreachable(cx: &Ctx, mcu: PartId, ports: &[RomPort]) -> Option<Finding> {
    let mut blocked: Vec<(&RomPort, BTreeSet<PartId>)> = Vec::new();
    for port in ports {
        match exit(cx, mcu, &port.pins) {
            Exit::Open => return None,
            Exit::Blocked(parts) => blocked.push((port, parts)),
            Exit::Nowhere => {}
        }
    }
    (!blocked.is_empty()).then(|| finding(cx, mcu, &blocked))
}

fn finding(cx: &Ctx, mcu: PartId, blocked: &[(&RomPort, BTreeSet<PartId>)]) -> Finding {
    let who = designators(cx, [mcu]);
    let ways: Vec<String> = blocked
        .iter()
        .map(|(port, parts)| {
            format!(
                "{} through {}",
                port.data.name,
                designators(cx, parts.iter().copied())
            )
        })
        .collect();
    let lines: BTreeSet<PinId> = blocked
        .iter()
        .flat_map(|(port, _)| port.pins.iter().copied())
        .collect();
    let parts: BTreeSet<PartId> = blocked
        .iter()
        .flat_map(|(_, parts)| parts.iter().copied())
        .collect();
    let mut f = cx
        .finding(&META)
        .part(mcu)
        .related_parts(parts.iter().copied())
        .related_pins(lines);
    let mut reasons = Vec::new();
    for part in parts {
        for cause in causes(cx, part, mcu) {
            f = f.related_pins(cause.pins()).related_parts(cause.parts());
            reasons.push(cause.text(cx, part, mcu));
        }
    }
    for (port, _) in blocked {
        f = f.fact(
            format!("{who} ROM bootloader listens on"),
            &port.data.name,
            Provenance::Datasheet {
                doc: port.data.doc.clone(),
            },
        );
    }
    f.message(format!(
        "no host reaches the ROM bootloader of {who} while its firmware does not run: its {} {}, and {}",
        if ways.len() == 1 {
            "only way out is"
        } else {
            "only ways out are"
        },
        and_list(&ways),
        and_list(&reasons)
    ))
    .fix("a path that works with the controller in reset: a pull that keeps the part on, straps for its built-in configuration, or a connector of its own for the bootloader")
    .build()
}

inventory::submit!(Registered(&Boot6));

#[cfg(test)]
mod tests {
    #[test]
    fn bootloaders_behind_parts_that_wait() {
        // U1 behind a hub held in reset, U2 behind a USB switch with its outputs off. Right: U3 behind a hub that
        // runs by itself, U4 behind a waiting hub but with a UART on a header, U5 straight on a connector
        let found = crate::testing::fingerprints(&super::Boot6, "boot-6_blocked_bootloader");
        assert_eq!(found, ["BOOT-6:part U1", "BOOT-6:part U2"], "{found:?}");
    }
}
