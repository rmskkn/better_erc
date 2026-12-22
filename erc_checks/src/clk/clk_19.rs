//! `CLK-19` Crystal tolerance vs the interface that uses it

use super::clk_accuracy::{Owner, inaccurate};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Clk19;

/// The setting with the largest clock error of USB
pub(super) const USB: &str = "usb_tolerance";

/// The setting with the largest clock error of CAN
pub(super) const CAN: &str = "can_tolerance";

pub(super) static META: CheckMeta = CheckMeta {
    id: "CLK-19",
    category: "CLK",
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
    ],
    overlaps: &[],
    params: &[
        Param {
            name: USB,
            default: 0.0025,
            unit: "",
            doc: "largest clock error of an MCU that uses USB, as a fraction: full speed (USB 2.0 section 7.1.11)",
            choices: &[],
        },
        Param {
            name: CAN,
            default: 0.005,
            unit: "",
            doc: "largest clock error of an MCU that uses CAN, as a fraction; CAN FD and high bit rates need less",
            choices: &[],
        },
    ],
};

impl Check for Clk19 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The crystals, resonators and oscillators whose stated error is above what the part they clock asks for: its
    /// datasheet's limit, or that of the USB or CAN an MCU uses. What a crystal leaves unstated is not counted, and
    /// one without any stated error is left out. A PHY's clock is `ETH-9`'s, a radio's `RF-6`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        inaccurate(cx, &META, Owner::Other)
    }
}

inventory::submit!(Registered(&Clk19));

#[cfg(test)]
mod tests {
    #[test]
    fn clocks_of_usb_and_can() {
        // Y1 is a 0.5 % resonator under USB, Y3 a resonator of 0.5 % and 0.3 % under CAN. Right or not judged: Y2 (a
        // quartz crystal), Y4 (0.5 % is enough for CAN), Y5 (no USB or CAN in use), Y6 (states no error)
        let found = crate::testing::fingerprints(&super::Clk19, "clk-19_crystal_tolerance");
        assert_eq!(
            found,
            ["CLK-19:part U1|part Y1", "CLK-19:part U3|part Y3"],
            "{found:?}"
        );
    }
}
