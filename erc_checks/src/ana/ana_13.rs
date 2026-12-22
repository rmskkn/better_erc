//! `ANA-13` ADC input range exceeded without scaling

use super::adc_levels::{Seen, seen};
use super::ana_20::overdriven;
use crate::lvl::level_links::Limit;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::pins::named_pins;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, PinId, Unit};

/// The pins an MCU's ADC takes its full scale from, the first with a known voltage. Without a voltage on its own
/// reference pin an internal reference drives it, which is no higher than the analog supply.
const FULL_SCALE_PINS: [&str; 6] = ["VREF+", "VREFP", "ADC_AVDD", "VDDA", "AVDD", "AVCC"];

pub struct Ana13;

static META: CheckMeta = CheckMeta {
    id: "ANA-13",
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
        Need::PinFunctions,
        Need::Conduction,
    ],
    overlaps: &["LVL-10"],
    params: &[
        Param {
            name: "margin",
            default: 0.05,
            unit: "",
            doc: "how far the highest voltage may be above the full scale, as a fraction of it",
            choices: &[],
        },
        Param {
            name: "clamp_resistor",
            default: 100.0,
            unit: "ohm",
            doc: "the least resistance in front of a diode that clips the signal on purpose",
            choices: &[],
        },
    ],
};

impl Check for Ana13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The ADC inputs of MCUs whose net rises above the ADC's reference. An input above its rating too is
    /// `ANA-20`'s, and so is an op-amp that only an overload takes to its supply.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        seen(cx)
            .iter()
            .filter(|input| cx.classes().get(input.part).is_programmable())
            .filter(|input| !input.amp.as_ref().is_some_and(|amp| amp.to_supply))
            .filter_map(|input| finding(cx, input))
            .collect()
    }
}

fn finding(cx: &Ctx, input: &Seen) -> Option<Finding> {
    let b = cx.board();
    let (pin, net, full) = full_scale(cx, input.part)?;
    let highest = full.volts * (1.0 + cx.param(&META, "margin"));
    if input.volts <= highest
        || overdriven(cx, input).is_some()
        || input.clamped(cx, highest, cx.param(&META, "clamp_resistor"))
    {
        return None;
    }
    Some(
        input
            .describe(cx, cx.finding(&META), "ADC full scale", &full)
            .related_pins([pin])
            .related_nets([net])
            .message(format!(
                "{}, above the ADC's full scale of {} ({} on {})",
                input.text(cx),
                format_si(full.volts, Unit::Volt),
                b.pin_name(pin),
                b.net(net).name
            ))
            .fix("a divider that brings the highest voltage under the reference, or a higher reference")
            .build(),
    )
}

/// The voltage that an MCU's ADC reads as full scale, with the pin and the net it comes from
fn full_scale(cx: &Ctx, part: PartId) -> Option<(PinId, NetId, Limit)> {
    FULL_SCALE_PINS.iter().find_map(|name| {
        named_pins(cx.view(), part, &[(*name).to_owned()])
            .into_iter()
            .find_map(|pin| {
                let net = cx.board().pin(pin).net?;
                let voltage = cx.power_tree().voltage(net)?;
                let limit = Limit {
                    volts: voltage.value.0.max,
                    source: voltage.source.clone(),
                };
                Some((pin, net, limit))
            })
    })
}

inventory::submit!(Registered(&Ana13));

#[cfg(test)]
mod tests {
    #[test]
    fn levels_above_the_reference() {
        // Full scale 3.3 V: 6 V from +12V, 5 V from a line of 0 to 10 V, and 3.84 V behind the follower U2. Right:
        // 2.5 V from the line, 1.65 V from +3V3, and 3.44 V inside the margin. The MCU has no rating in the part
        // data, which would give the first two to ANA-20
        let found = crate::testing::fingerprints(&super::Ana13, "ana-13_adc_full_scale");
        assert_eq!(
            found,
            [
                "ANA-13:net /FOLLOWED|part U1|part U2",
                "ANA-13:net /HALF_LINE|part U1",
                "ANA-13:net /UNSCALED|part U1"
            ],
            "{found:?}"
        );
    }
}
