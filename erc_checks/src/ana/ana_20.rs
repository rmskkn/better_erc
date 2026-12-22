//! `ANA-20` Analog input above what the pin stands while its analog path is on

use super::adc_levels::{Seen, seen};
use crate::lvl::level_links::Limit;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::part_data::Level;
use erc_model::{Provenance, Unit};

pub struct Ana20;

static META: CheckMeta = CheckMeta {
    id: "ANA-20",
    category: "ANA",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PartDb,
        Need::Conduction,
    ],
    overlaps: &["LVL-10", "ANA-13"],
    params: &[
        Param {
            name: "own_clamp_current",
            default: 1e-3,
            unit: "A",
            doc: "the current from the resistors on the net that an input's own clamp diode may take",
            choices: &[],
        },
        Param {
            name: "clamp_resistor",
            default: 100.0,
            unit: "ohm",
            doc: "the least resistance in front of a clamp diode on the board",
            choices: &[],
        },
    ],
};

impl Check for Ana20 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The analog inputs with a rating in the part data that the highest voltage on their net goes above, with no
    /// clamp diode that takes the excess
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        seen(cx)
            .iter()
            .filter_map(|input| {
                let limit = overdriven(cx, input)?;
                let f = input.describe(cx, cx.finding(&META), "analog input maximum", &limit);
                Some(
                    f.message(format!(
                        "{}, above the {} that the pin stands as an analog input",
                        input.text(cx),
                        format_si(limit.volts, Unit::Volt)
                    ))
                    .fix("a divider into the ADC's range, or a series resistor and a clamp diode to its supply")
                    .build(),
                )
            })
            .collect()
    }
}

/// The rating the voltage goes above, when neither the input's own clamp nor a diode on the board takes the excess.
/// `ANA-13` leaves these inputs out.
pub(super) fn overdriven(cx: &Ctx, input: &Seen) -> Option<Limit> {
    let (limit, own_clamp) = rating(cx, input)?;
    let excess = input.volts - limit.volts;
    let harmless = (own_clamp && excess <= cx.param(&META, "own_clamp_current") * input.ohms)
        || input.clamped(cx, limit.volts, cx.param(&META, "clamp_resistor"));
    (excess > 0.0 && !harmless).then_some(limit)
}

/// What the inputs stand: the MCU's figure for its ADC pins, else the lowest absolute maximum of the pins. With it,
/// whether the inputs have a clamp diode to their supply, which a limit relative to the supply tells.
fn rating(cx: &Ctx, input: &Seen) -> Option<(Limit, bool)> {
    if let Some(entry) = cx.part_data().get(input.part)
        && let Some(volts) = entry.data.figures.get("adc_in_max").and_then(|f| f.max)
    {
        let limit = Limit {
            volts,
            source: Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            },
        };
        return Some((limit, false));
    }
    // A port's own maximum is that of its digital input, which can be the higher one
    if cx.classes().get(input.part).is_programmable() {
        return None;
    }
    input
        .pins
        .iter()
        .filter_map(|pin| {
            let pin = cx.pins().get(*pin)?;
            let abs_max = pin.abs_max.as_ref()?;
            let supply = pin
                .supply
                .as_ref()
                .and_then(|net| cx.power_tree().volts_max(net.value));
            let limit = Limit {
                volts: abs_max.value.volts(supply)?,
                source: abs_max.source.clone(),
            };
            Some((limit, matches!(abs_max.value, Level::AboveSupply(_))))
        })
        .min_by(|(a, _), (b, _)| a.volts.total_cmp(&b.volts))
}

inventory::submit!(Registered(&Ana20));

#[cfg(test)]
mod tests {
    #[test]
    fn analog_inputs_above_their_rating() {
        // U1 stands 4 V: 6 V through 500 Ω and through 5 kΩ, the op-amp U2 (its input unknown) and the +5V rail
        // itself go above it. Right: 2 V from +12V, 470 Ω and a clamp diode behind U3, U4 on 3.3 V, U5 following
        // 2.5 V, and 3.84 V, which is over the ADC's range only
        let found = crate::testing::fingerprints(&super::Ana20, "ana-20_analog_input_rating");
        assert_eq!(
            found,
            [
                "ANA-20:net +5V|part U1",
                "ANA-20:net /AMP_OUT|part U1|part U2",
                "ANA-20:net /STIFF|part U1",
                "ANA-20:net /UNSCALED|part U1"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn the_range_check_leaves_these_out() {
        let found = crate::testing::fingerprints(
            &super::super::ana_13::Ana13,
            "ana-20_analog_input_rating",
        );
        assert_eq!(found, ["ANA-13:net /OVER_RANGE|part U1"], "{found:?}");
    }
}
