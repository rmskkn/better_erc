//! `MEM-11` EEPROM or flash write-protect pin floating

use super::mem_4::is_spi_flash;
use crate::meta::*;
use crate::ser::spi_lines::{Holder, holder, must_be_set, open_facts, reset_facts};
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::pins::PinUse;
use erc_model::{PartClass, PartId, PinId};

pub struct Mem11;

static META: CheckMeta = CheckMeta {
    id: "MEM-11",
    category: "MEM",
    severity: Severity::Warning,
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

impl Check for Mem11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The write-protect pin of a memory other than an SPI flash (MEM-4), where the part data forbids leaving it
    /// open and nothing sets its level, or only a GPIO does and no pull holds it before firmware runs
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            let memory = matches!(cx.classes().get(part), PartClass::Memory { .. });
            if !memory || is_spi_flash(cx, part) {
                continue;
            }
            let protects = cx.pins().of_part(cx.view(), part, |u| {
                matches!(u, PinUse::WriteProtect { .. })
            });
            for pin in protects.filter(|p| must_be_set(cx, *p).is_some()) {
                match holder(cx, pin) {
                    Holder::Settled => {}
                    Holder::Open => out.push(floating(cx, part, pin, &[])),
                    Holder::Firmware(hosts) => out.push(floating(cx, part, pin, &hosts)),
                }
            }
        }
        out
    }
}

fn floating(cx: &Ctx, part: PartId, pin: PinId, hosts: &[PinId]) -> Finding {
    let name = pin_list(cx, &[pin]);
    let message = if hosts.is_empty() {
        format!("{name} floats: whether the memory takes writes is left to chance")
    } else {
        format!(
            "{name} has no pull: only {} drives it, so it floats until firmware runs and the memory may take writes",
            pin_list(cx, hosts)
        )
    };
    let f = cx
        .finding(&META)
        .part(part)
        .pin(pin)
        .related_pins(hosts.iter().copied())
        .message(message)
        .fix(
            "a resistor to the wanted default: to the supply for protected, to ground for writable",
        );
    let f = open_facts(cx, f, &[pin]);
    reset_facts(cx, f, hosts).build()
}

inventory::submit!(Registered(&Mem11));

#[cfg(test)]
mod tests {
    #[test]
    fn floating_write_protects() {
        // U2 is open, U3 on a GPIO alone. Right: U4 pulled up, U5 tied to ground, U6 on a GPIO with a pull-down. U7
        // has no part data.
        let found = crate::testing::fingerprints(&super::Mem11, "mem-11_eeprom_write_protect");
        assert_eq!(
            found,
            ["MEM-11:part U2|pin U2.7", "MEM-11:part U3|pin U3.7"],
            "{found:?}"
        );
    }
}
