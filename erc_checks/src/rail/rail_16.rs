//! `RAIL-16` Soft-start, compensation or timing pins without the parts the datasheet requires

use crate::meta::*;
use crate::required::{Accepted, Owner, cases, find};
use crate::{Ctx, Finding};

pub struct Rail16;

static META: CheckMeta = CheckMeta {
    id: "RAIL-16",
    category: "RAIL",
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

impl Check for Rail16 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each soft-start, compensation or timing pin the part data asks a capacitor or resistor at: none there, or a
    /// value outside the datasheet's limits. A typical value is a design choice at these pins and is not compared.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cases(cx, Owner::Timing)
            .iter()
            .filter_map(|case| {
                let figure = case.required.value.as_ref();
                let accepted = figure.map_or_else(Accepted::default, |f| Accepted {
                    min: f.min,
                    max: f.max,
                });
                case.judge(
                    cx,
                    &META,
                    &find(cx, case),
                    accepted,
                    "the part from the datasheet's typical application, with the value its design procedure gives",
                )
            })
            .collect()
    }
}

inventory::submit!(Registered(&Rail16));

#[cfg(test)]
mod tests {
    #[test]
    fn soft_start_and_timing_parts() {
        // U2 has nothing on SS, U3's SS is grounded, U6 has nothing on RT, U7's 100 kΩ is above the range. Right: U1,
        // U4 (its capacitor behind 1 kΩ) and U5
        let found = crate::testing::fingerprints(&super::Rail16, "rail-16_soft_start_and_timing");
        assert_eq!(
            found,
            [
                "RAIL-16:net GND|pin U3.7",
                "RAIL-16:part R7|pin U7.6",
                "RAIL-16:pin U2.7",
                "RAIL-16:pin U6.6",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn soft_start_capacitor_above_the_maximum() {
        // The datasheet of all three allows less than 1.5 nF: C2 has 2.2 nF, C3 and C4 have 2 nF together. Right: C1
        let found = crate::testing::fingerprints(&super::Rail16, "rail-16_soft_start_maximum");
        assert_eq!(
            found,
            [
                "RAIL-16:part C2|pin U2.7",
                "RAIL-16:part C3|part C4|pin U3.7",
            ],
            "{found:?}"
        );
    }
}
