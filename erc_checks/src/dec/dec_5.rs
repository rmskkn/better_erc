//! `DEC-5` Datasheet-specified filter or bypass capacitors missing or at a different value than the datasheet gives

use crate::meta::*;
use crate::required::{Accepted, Found, Owner, cases, find, least, supplied};
use crate::{Ctx, Finding};
use erc_model::part_data::RequiredTo;

pub struct Dec5;

static META: CheckMeta = CheckMeta {
    id: "DEC-5",
    category: "DEC",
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
        name: "value_share_min",
        default: 0.5,
        unit: "",
        doc: "the smallest capacitance accepted, as a share of the datasheet's typical value",
        choices: &[],
    }],
};

impl Check for Dec5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each pin the part data asks a capacitor at that no other check owns ([`Owner`]): none there, too little for
    /// the typical value or the minimum, or more than the maximum. A pin supplied from outside is part of that rail:
    /// it needs only the minimum, and a rail without any capacitor is `DEC-1`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let share = cx.param(&META, "value_share_min");
        cases(cx, Owner::Filter)
            .iter()
            .filter_map(|case| {
                let outside = supplied(cx, case);
                let found = find(cx, case);
                // A charge pump that is not used has its capacitor pin tied to the other end
                let unused = matches!(case.required.to, RequiredTo::Pin(_))
                    && matches!(found, Found::Tied(_));
                if unused || outside && matches!(found, Found::Missing { .. }) {
                    return None;
                }
                let figure = case.required.value.as_ref();
                let accepted = figure.map_or_else(Accepted::default, |f| Accepted {
                    min: least(f, share, outside),
                    max: f.max,
                });
                case.judge(
                    cx,
                    &META,
                    &found,
                    accepted,
                    "the capacitor the datasheet gives for this pin, next to it",
                )
            })
            .collect()
    }
}

inventory::submit!(Registered(&Dec5));

#[cfg(test)]
mod tests {
    #[test]
    fn filter_capacitors() {
        // U2 has none at CAP, U3 10 nF, U6 100 nF at VDDCR, U8's charge pump capacitor goes to ground instead of BAT,
        // U10 100 µF at VOUT. Right: U1, U4 (CAP tied to a 1.8 V DVDD), U5, U7 and U9
        let found = crate::testing::fingerprints(&super::Dec5, "dec-5_filter_capacitors");
        assert_eq!(
            found,
            [
                "DEC-5:part C12|pin U10.6",
                "DEC-5:part C2|pin U3.18",
                "DEC-5:part C6|pin U6.6",
                "DEC-5:part C9|pin U8.46",
                "DEC-5:pin U2.18",
            ],
            "{found:?}"
        );
    }
}
