//! `DEC-3` STM32 VCAP pins need 2.2 µF ceramic caps

use crate::meta::*;
use crate::required::{Accepted, Case, Owner, cases, find, joined, least, supplied};
use crate::{Ctx, Finding};
use erc_analysis::pins::named_pins;
use erc_model::NetId;

pub struct Dec3;

static META: CheckMeta = CheckMeta {
    id: "DEC-3",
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
        default: 0.8,
        unit: "",
        doc: "the smallest capacitance accepted at a VCAP pin, as a share of the datasheet's typical value",
        choices: &[],
    }],
};

const FIX: &str =
    "the datasheet's capacitor from each VCAP pin to ground, an X5R or X7R ceramic next to the pin";

impl Check for Dec3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each net with VCAP pins of an MCU: wired to its VDD, without a capacitor to ground, or with less than the
    /// typical value. A net that another regulator supplies needs only the datasheet's minimum.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let share = cx.param(&META, "value_share_min");
        cases(cx, Owner::CoreSupply)
            .iter()
            .filter_map(|case| {
                if let Some(net) = on_vdd(cx, case) {
                    let name = &cx.board().net(net).name;
                    return Some(
                        case.finding(cx, &META)
                            .net(net)
                            .message(format!(
                                "{} is wired to {name}, the MCU's VDD: VCAP is the output of its core regulator",
                                case.pin_text(cx)
                            ))
                            .fix(FIX)
                            .build(),
                    );
                }
                let min = case
                    .required
                    .value
                    .as_ref()
                    .and_then(|figure| least(figure, share, supplied(cx, case)));
                let accepted = Accepted { min, max: None };
                case.judge(cx, &META, &find(cx, case), accepted, FIX)
            })
            .collect()
    }
}

/// The net of a VDD pin of the MCU that the case's pins are on, a 0 Ω resistor between them or not
fn on_vdd(cx: &Ctx, case: &Case) -> Option<NetId> {
    let wired = joined(cx, case.nets.iter().copied(), false);
    named_pins(cx.view(), case.part, &["VDD".to_owned()])
        .into_iter()
        .filter_map(|p| cx.board().pin(p).net)
        .find(|net| wired.contains(net))
}

inventory::submit!(Registered(&Dec3));

#[cfg(test)]
mod tests {
    #[test]
    fn vcap_capacitors() {
        // U2 has 100 nF at one of its two pins, U3 nothing at one, U4's are on VDD, U8's too through 0 Ω, U7 has
        // 100 nF at VCAP_2. Right: U1, and U5 with 100 nF at each pin, as U6 supplies its core, U9 the same through
        // 0 Ω
        let found = crate::testing::fingerprints(&super::Dec3, "dec-3_stm32_vcap");
        assert_eq!(
            found,
            [
                "DEC-3:net +3V3|pin U4.48|pin U4.73",
                "DEC-3:net +3V3|pin U8.48|pin U8.73",
                "DEC-3:part C4|pin U2.73",
                "DEC-3:part C9|pin U7.73",
                "DEC-3:pin U3.73",
            ],
            "{found:?}"
        );
    }
}
