//! `I2C-16` Device at a reserved address

use super::i2c_address::{Addressed, address_fact, shown, with_values};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::i2c_address::I2cDevice;

pub struct I2c16;

static META: CheckMeta = CheckMeta {
    id: "I2C-16",
    category: "I2C",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// What UM10204 (table 4) reserves an address for
fn reserved_for(address: u8) -> Option<&'static str> {
    Some(match address {
        0x00 => "the general call",
        0x01 => "CBUS",
        0x02 => "other bus formats",
        0x03 => "future use",
        0x04..=0x07 => "high-speed mode",
        0x78..=0x7B => "10-bit addressing",
        0x7C..=0x7F => "the device ID",
        _ => return None,
    })
}

/// The reserved addresses the device answers at, whichever of its possible addresses it has; empty when one of them
/// is free
fn reserved(device: &I2cDevice) -> Vec<u8> {
    let mut out = Vec::new();
    for first in &device.possible {
        let before = out.len();
        out.extend(
            (*first..first.saturating_add(device.count)).filter(|a| reserved_for(*a).is_some()),
        );
        if out.len() == before {
            return Vec::new();
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

impl Check for I2c16 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The parts whose own address, by the part database and the strap pins, is reserved
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for device in &Addressed::of(cx).devices {
            let addresses = reserved(device);
            if addresses.is_empty() {
                continue;
            }
            let mut uses: Vec<&str> = addresses.iter().filter_map(|a| reserved_for(*a)).collect();
            uses.dedup();
            let settled = if device.address().is_some() {
                ""
            } else {
                "one of "
            };
            let f = cx
                .finding(&META)
                .part(device.part)
                .related_nets([device.scl, device.sda])
                .message(format!(
                    "{} answers at {settled}{}, which the I2C standard reserves for {}",
                    with_values(cx, [device.part]),
                    shown(&addresses),
                    and_list(&uses)
                ))
                .fix("another strap setting");
            out.push(address_fact(f, cx, device).build());
        }
        out
    }
}

inventory::submit!(Registered(&I2c16));

#[cfg(test)]
mod tests {
    #[test]
    fn reserved_addresses() {
        // U1 is strapped to 0x78. The straps of U3 leave 0x7E and 0x7F. U2 is at 0x77, and U4 can be at 0x77 or 0x7F.
        let found = crate::testing::fingerprints(&super::I2c16, "i2c-16_reserved_address");
        assert_eq!(found, ["I2C-16:part U1", "I2C-16:part U3"], "{found:?}");
    }
}
