//! `RAIL-7` Feedback divider impedance outside the datasheet range

use super::rail_switching::{datasheet, typical};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::divider::{Divider, Leg};
use erc_analysis::pins::PinUse;
use erc_analysis::power_tree::Converter;
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{NetId, PinId, Unit};
use std::collections::BTreeSet;

pub struct Rail7;

static META: CheckMeta = CheckMeta {
    id: "RAIL-7",
    category: "RAIL",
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
    params: &[Param {
        name: "bias_factor_min",
        default: 100.0,
        unit: "",
        doc: "how many times the feedback pin's current the current through its divider is at least",
        choices: &[],
    }],
};

/// Two resistances closer than this, relative, are the same
const SAME_REL: f64 = 1e-6;

const FIX: &str = "the resistors the datasheet recommends, in the same ratio";

impl Check for Rail7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each regulator with a divider at its feedback pin: the current through the divider against the pin's own, then
    /// each side against the range the datasheet recommends
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power_tree()
            .converters
            .iter()
            .filter_map(|c| {
                let set = Setting::of(cx, c)?;
                set.starved(cx).or_else(|| set.outside(cx))
            })
            .collect()
    }
}

/// A regulator's feedback pin with its divider
struct Setting<'c> {
    regulator: &'c Converter,
    pin: PinId,
    divider: Divider,
    /// Whether the reference stands across the divider's upper side: the regulator's own ground is the negative
    /// output it makes
    inverting: bool,
}

impl<'c> Setting<'c> {
    fn of(cx: &Ctx, regulator: &'c Converter) -> Option<Setting<'c>> {
        let pin = regulator.feedback?;
        let b = cx.board();
        let divider = Divider::at(
            cx.view(),
            cx.classes(),
            cx.values(),
            cx.power(),
            b.pin(pin).net?,
        )?;
        let grounds: BTreeSet<NetId> = cx
            .pins()
            .of_part(cx.view(), regulator.part, |u| u == PinUse::Ground)
            .filter_map(|p| b.pin(p).net)
            .collect();
        let on_ground = !grounds.is_empty() && grounds.iter().all(|n| cx.power().is_ground(*n));
        let inverting = grounds.len() == 1 && grounds.contains(&divider.top.end);
        (on_ground || inverting).then_some(Setting {
            regulator,
            pin,
            divider,
            inverting,
        })
    }

    /// The side the reference stands across, and the one to the output
    fn sides(&self) -> (&Leg, &Leg) {
        if self.inverting {
            (&self.divider.top, &self.divider.bottom)
        } else {
            (&self.divider.bottom, &self.divider.top)
        }
    }

    fn figure<'a>(&self, cx: &'a Ctx, key: &str) -> Option<&'a Figure> {
        cx.part_data()
            .get(self.regulator.part)?
            .data
            .figures
            .get(key)
    }

    /// The divider whose current is not far above the current of the feedback pin
    fn starved(&self, cx: &Ctx) -> Option<Finding> {
        let b = cx.board();
        let (bias, reference) = (self.figure(cx, "feedback_bias")?, self.figure(cx, "vfb")?);
        let own = bias.max.or(bias.typ)?;
        let volts = typical(reference)?;
        let (lower, upper) = self.sides();
        let through = volts / lower.ohms();
        let factor = cx.param(&META, "bias_factor_min");
        if through >= own * factor * (1.0 - SAME_REL) {
            return None;
        }
        let who = &b.part(self.regulator.part).designator;
        let amps = |i: f64| format_si(i, Unit::Ampere);
        Some(
            cx.finding(&META)
                .pin(self.pin)
                .parts(self.divider.parts())
                .related_parts([self.regulator.part])
                .message(format!(
                    "the feedback divider of {who} carries {}, {:.0} times the {} its pin {} takes: at least {factor} times keeps the output voltage from moving",
                    amps(through),
                    through / own,
                    amps(own),
                    b.pin(self.pin).name,
                ))
                .fact(format!("{who} feedback current"), amps(own), datasheet(bias))
                .fact(
                    format!("{who} reference"),
                    format_si(volts, Unit::Volt),
                    datasheet(reference),
                )
                .fact(
                    "least divider current",
                    amps(own * factor),
                    cx.param_source(&META, "bias_factor_min"),
                )
                .input("lower", lower.ohms())
                .input("upper", upper.ohms())
                .input("bias", own)
                .input("reference", volts)
                .input("factor", factor)
                .fix(FIX)
                .build(),
        )
    }

    /// The side of the divider out of the range the datasheet recommends for it
    fn outside(&self, cx: &Ctx) -> Option<Finding> {
        let (lower, upper) = self.sides();
        self.side_outside(cx, lower, "feedback_bottom", "its ground")
            .or_else(|| self.side_outside(cx, upper, "feedback_top", "the output"))
    }

    fn side_outside(&self, cx: &Ctx, side: &Leg, key: &str, to: &str) -> Option<Finding> {
        let b = cx.board();
        let range = self.figure(cx, key)?;
        let ohms = side.ohms();
        let text = |r: f64| format_si(r, Unit::Ohm);
        let (limit, relation, limit_name) = match (range.min, range.max) {
            (Some(min), _) if ohms < min * (1.0 - SAME_REL) => (min, "below", "lowest"),
            (_, Some(max)) if ohms > max * (1.0 + SAME_REL) => (max, "above", "highest"),
            _ => return None,
        };
        let who = &b.part(self.regulator.part).designator;
        let parts = || side.resistors().map(|r| r.part);
        Some(
            cx.finding(&META)
                .pin(self.pin)
                .parts(parts())
                .related_parts([self.regulator.part])
                .message(format!(
                    "{} between the feedback pin {} of {who} and {to} is {}, {relation} the {} its datasheet recommends",
                    designators(cx, parts()),
                    b.pin(self.pin).name,
                    text(ohms),
                    text(limit),
                ))
                .fact(
                    format!("{limit_name} resistance to {to}"),
                    text(limit),
                    datasheet(range),
                )
                .input(key, ohms)
                .input(format!("{key}.limit"), limit)
                .fix(FIX)
                .build(),
        )
    }
}

inventory::submit!(Registered(&Rail7));

#[cfg(test)]
mod tests {
    #[test]
    fn feedback_dividers() {
        // U1: 0.6 V over 1 MΩ is 6 times the feedback current; U2: 2 kΩ to ground, below 10 kΩ; U3: 4.99 kΩ to the
        // output, below 10 kΩ. Right: U4 (10 kΩ), U5 (49.9 kΩ), U6 (100 kΩ over 24.9 kΩ) and U7, whose feedback
        // current and range the part data does not give
        let found = crate::testing::fingerprints(&super::Rail7, "rail-7_feedback_dividers");
        assert_eq!(
            found,
            [
                "RAIL-7:part R1|part R2|pin U1.4",
                "RAIL-7:part R4|pin U2.4",
                "RAIL-7:part R5|pin U3.4",
            ],
            "{found:?}"
        );
    }
}
