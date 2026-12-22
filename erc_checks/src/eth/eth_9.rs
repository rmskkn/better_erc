//! `ETH-9` PHY crystal tolerance above ±50 ppm

use crate::clk::clk_accuracy::{Owner, inaccurate};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Eth9;

/// The setting with the largest clock error of a PHY
pub(crate) const LIMIT: &str = "clock_tolerance";

pub(crate) static META: CheckMeta = CheckMeta {
    id: "ETH-9",
    category: "ETH",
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
    params: &[Param {
        name: LIMIT,
        default: 50e-6,
        unit: "",
        doc: "largest clock error of an Ethernet PHY whose part data gives none, as a fraction: 0.00005 is 50 ppm (TI SNLA079 section 10.1)",
        choices: &[],
    }],
};

impl Check for Eth9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The crystals and oscillators on the clock pins of an Ethernet PHY or switch (a part with an MDIO pin that is
    /// no MCU) whose stated tolerance, drift and ageing add up to more than the PHY takes. What a crystal leaves
    /// unstated is not counted, and one without any stated error is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        inaccurate(cx, &META, Owner::Phy)
    }
}

inventory::submit!(Registered(&Eth9));

#[cfg(test)]
mod tests {
    #[test]
    fn phy_clocks() {
        // Y1 has ±50 ppm of tolerance, as much drift and ±5 ppm of ageing in the part data; X1 is a ±100 ppm
        // oscillator behind R1. Right or not judged: Y2 (±20 ppm twice), X2 (±50 ppm), Y3 (states no error)
        let found = crate::testing::fingerprints(&super::Eth9, "eth-9_phy_crystal_tolerance");
        assert_eq!(
            found,
            ["ETH-9:part U1|part Y1", "ETH-9:part U3|part X1"],
            "{found:?}"
        );
    }
}
