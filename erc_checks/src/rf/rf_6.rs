//! `RF-6` Radio crystal or TCXO tolerance looser than the radio requires

use crate::clk::clk_accuracy::{Owner, inaccurate};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Rf6;

static META: CheckMeta = CheckMeta {
    id: "RF-6",
    category: "RF",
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
    overlaps: &["CLK-19"],
    params: &[],
};

impl Check for Rf6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The crystals and oscillators of a part with an antenna pin whose stated error is above the limit in the
    /// radio's part data. A limit for the crystal at 25 °C is held against its tolerance alone, a limit for the
    /// total against all it states. A radio without such data is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        inaccurate(cx, &META, Owner::Radio)
    }
}

inventory::submit!(Registered(&Rf6));

#[cfg(test)]
mod tests {
    #[test]
    fn radio_crystals() {
        // Y1 is ±20 ppm at 25 °C where ±10 ppm is asked, Y3 ±60 ppm in total where ±40 ppm is. Right or not judged:
        // Y2 (±10 ppm), Y4 (±25 ppm in total), Y5 (a radio without data)
        let found = crate::testing::fingerprints(&super::Rf6, "rf-6_radio_crystal_tolerance");
        assert_eq!(
            found,
            ["RF-6:part U1|part Y1", "RF-6:part U3|part Y3"],
            "{found:?}"
        );
    }
}
