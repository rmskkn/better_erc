//! `RAIL-10` Switching regulator bootstrap capacitor missing or far from the datasheet value

use crate::meta::*;
use crate::required::{Accepted, Owner, cases, find};
use crate::{Ctx, Finding};

pub struct Rail10;

static META: CheckMeta = CheckMeta {
    id: "RAIL-10",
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
    params: &[Param {
        name: "value_factor_max",
        default: 3.0,
        unit: "",
        doc: "how many times smaller or larger than the datasheet's typical value the bootstrap capacitor may be, where the datasheet gives no range",
        choices: &[],
    }],
};

impl Check for Rail10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each bootstrap pin whose capacitor to the switching node the part data describes: no capacitor there, also
    /// through a series resistor, or one out of the datasheet's range
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let factor = cx.param(&META, "value_factor_max");
        cases(cx, Owner::Bootstrap)
            .iter()
            .filter_map(|case| {
                let figure = case.required.value.as_ref();
                let accepted = figure.map_or_else(Accepted::default, |f| Accepted {
                    min: f.min.or(f.typ.map(|typ| typ / factor)),
                    max: f.max.or(f.typ.map(|typ| typ * factor)),
                });
                case.judge(
                    cx,
                    &META,
                    &find(cx, case),
                    accepted,
                    "a ceramic capacitor of the datasheet's value between the bootstrap pin and the switching node, close to both pins",
                )
            })
            .collect()
    }
}

inventory::submit!(Registered(&Rail10));

#[cfg(test)]
mod tests {
    #[test]
    fn bootstrap_capacitors() {
        // U2 has none, U3's goes to ground, U4's 1 nF is far from 100 nF, U7's 10 nF is below the range. Right: U1,
        // U5 (through 10 Ω) and U6 (470 nF of 0.1 to 1 µF)
        let found = crate::testing::fingerprints(&super::Rail10, "rail-10_bootstrap_capacitors");
        assert_eq!(
            found,
            [
                "RAIL-10:part C3|pin U3.1",
                "RAIL-10:part C4|pin U4.1",
                "RAIL-10:part C7|pin U7.1",
                "RAIL-10:pin U2.1",
            ],
            "{found:?}"
        );
    }
}
