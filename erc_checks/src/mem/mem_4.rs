//! `MEM-4` SPI / QSPI flash WP#, HOLD# or RESET# floating

use crate::meta::*;
use crate::ser::spi_lines::{Holder, holder, must_be_set, open_facts, spi_slave};
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::pins::PinUse;
use erc_model::class::MemoryKind;
use erc_model::{PartClass, PartId, PinId};

pub struct Mem4;

static META: CheckMeta = CheckMeta {
    id: "MEM-4",
    category: "MEM",
    severity: Severity::Error,
    tier: Tier::Mid,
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

/// Whether the part is a flash memory on an SPI bus, whose write protect is this check's and not MEM-11's
pub(super) fn is_spi_flash(cx: &Ctx, part: PartId) -> bool {
    let flash = PartClass::Memory {
        kind: Some(MemoryKind::Flash),
    };
    cx.classes().get(part) == flash && spi_slave(cx, part).is_some()
}

impl Check for Mem4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The write-protect, hold and reset pins of an SPI flash that nothing on the board drives or pulls, where the
    /// part data forbids leaving them open. A pin on a controller is a quad data line or set by firmware before the
    /// first access.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.view()
            .fitted_components()
            .filter(|p| is_spi_flash(cx, *p))
            .filter_map(|part| {
                let pins: Vec<PinId> = cx
                    .pins()
                    .of_part(cx.view(), part, |u| {
                        matches!(
                            u,
                            PinUse::WriteProtect { .. }
                                | PinUse::Hold { .. }
                                | PinUse::Reset { .. }
                        )
                    })
                    .filter(|p| must_be_set(cx, *p).is_some())
                    .filter(|p| matches!(holder(cx, *p), Holder::Open))
                    .collect();
                (!pins.is_empty()).then(|| floating(cx, part, &pins))
            })
            .collect()
    }
}

fn floating(cx: &Ctx, part: PartId, pins: &[PinId]) -> Finding {
    let mut effects: Vec<&str> = pins
        .iter()
        .filter_map(|p| match cx.pins().what(*p)? {
            PinUse::WriteProtect { .. } => Some("a low write protect can lock the status register"),
            PinUse::Hold { .. } => Some("a low hold pauses the flash in the middle of a read"),
            PinUse::Reset { .. } => Some("a low reset stops the flash"),
            _ => None,
        })
        .collect();
    effects.dedup();
    let verb = if pins.len() == 1 { "floats" } else { "float" };
    let f = cx
        .finding(&META)
        .part(part)
        .pins(pins.iter().copied())
        .message(format!(
            "{} {verb}: {}",
            pin_list(cx, pins),
            effects.join(", ")
        ))
        .fix("a 10 kΩ pull-up from each pin to the flash's supply, or a direct connection when quad mode is not used");
    open_facts(cx, f, pins).build()
}

inventory::submit!(Registered(&Mem4));

#[cfg(test)]
mod tests {
    #[test]
    fn floating_flash_controls() {
        // U2 has both pins open, the hold pin of U6 is on a test point only. Right: U3 pulled and tied, U4 on quad
        // data lines, U5 with pull-ups inside. The data of U7 says nothing on open pins.
        let found = crate::testing::fingerprints(&super::Mem4, "mem-4_flash_control_pins");
        assert_eq!(
            found,
            ["MEM-4:part U2|pin U2.3|pin U2.7", "MEM-4:part U6|pin U6.7"],
            "{found:?}"
        );
    }
}
