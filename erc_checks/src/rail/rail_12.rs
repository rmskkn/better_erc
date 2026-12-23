//! `RAIL-12` Conversion ratio vs switching frequency

use super::rail_input::{USB_PARAMS, low_end};
use super::rail_switching::{Frequency, Ratio, datasheet};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_analysis::value::format_si;
use erc_model::Unit;

pub struct Rail12;

static META: CheckMeta = CheckMeta {
    id: "RAIL-12",
    category: "RAIL",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: USB_PARAMS,
};

/// Two values closer than this, relative, are the same
const SAME_REL: f64 = 1e-6;

impl Check for Rail12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The buck converters with the limits in the part data: the on-time at the highest input against the shortest
    /// one, and the output against what the highest duty cycle leaves of the lowest input
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power_tree()
            .converters
            .iter()
            .filter(|c| c.kind == ConverterKind::Buck)
            .flat_map(|c| [short_pulse(cx, c), full_duty(cx, c)])
            .flatten()
            .collect()
    }
}

/// The finding on a converter whose switch would have to be on for less than its minimum on-time
fn short_pulse(cx: &Ctx, c: &Converter) -> Option<Finding> {
    let limit = cx
        .part_data()
        .get(c.part)?
        .data
        .figures
        .get("on_time_min")?;
    let shortest = limit.max.or(limit.typ)?;
    let ratio = Ratio::of(cx, c)?;
    let frequency = Frequency::of(cx, c.part)?;
    let on_time = ratio.duty_min() / frequency.hertz;
    if on_time >= shortest * (1.0 - SAME_REL) {
        return None;
    }
    let b = cx.board();
    let who = &b.part(c.part).designator;
    let volts = |v: f64| format_si(v, Unit::Volt);
    let f = cx
        .finding(&META)
        .part(c.part)
        .nets([ratio.input, ratio.output])
        .message(format!(
            "{who} makes {} from {} at up to {}: at {} its switch is on for {}, less than its shortest on-time of {}",
            volts(ratio.volts),
            b.net(ratio.input).name,
            volts(ratio.input_max),
            format_si(frequency.hertz, Unit::Hertz),
            nanoseconds(on_time),
            nanoseconds(shortest),
        ));
    let f = ratio.state_input_max(cx, f);
    let f = ratio.state_output(cx, f);
    Some(
        frequency
            .state(cx, c.part, f)
            .fact(
                format!("{who} shortest on-time"),
                nanoseconds(shortest),
                datasheet(limit),
            )
            .input("on_time_min", shortest)
            .fix("a lower switching frequency, a lower input voltage, two stages, or a converter with a shorter minimum on-time")
            .build(),
    )
}

/// The finding on a converter whose lowest input leaves less than its output at the highest duty cycle
fn full_duty(cx: &Ctx, c: &Converter) -> Option<Finding> {
    let limit = cx.part_data().get(c.part)?.data.figures.get("duty_max")?;
    let highest = limit.max?;
    let (input, output) = (c.power_input?, c.output?);
    let made = cx.power_tree().voltage(output)?;
    let volts = made.value.0.nominal;
    if volts <= 0.0 {
        return None;
    }
    let low = low_end(cx, &META, input)?;
    let reached = low.volts * highest;
    if reached >= volts * (1.0 - SAME_REL) {
        return None;
    }
    let b = cx.board();
    let who = &b.part(c.part).designator;
    let text = |v: f64| format_si(v, Unit::Volt);
    let percent = format!("{:.0} %", highest * 100.0);
    let f = cx
        .finding(&META)
        .part(c.part)
        .nets([input, output])
        .message(format!(
            "{who} makes {} from {}: at its highest duty cycle of {percent} the output is at most {}",
            text(volts),
            low.describe(cx),
            text(reached),
        ));
    Some(
        low.state(cx, f)
            .fact(
                format!("{} voltage", b.net(output).name),
                text(volts),
                made.source.clone(),
            )
            .fact(
                format!("{who} highest duty cycle"),
                percent,
                datasheet(limit),
            )
            .input("output", volts)
            .input("duty_max", highest)
            .fix("a higher input voltage, a converter that reaches 100 % duty cycle, or a buck-boost")
            .build(),
    )
}

fn nanoseconds(seconds: f64) -> String {
    format!("{:.0} ns", seconds * 1e9)
}

inventory::submit!(Registered(&Rail12));

#[cfg(test)]
mod tests {
    #[test]
    fn on_time_and_duty_cycle() {
        // U1: 3.3 V from up to 40 V at 2 MHz; U2: 1.2 V from 24 V at 2.2 MHz; U3: 5 V from down to 5.1 V with 95 %.
        // Right: U4 as U1 from at most 20 V, U5 as U2 at 400 kHz, U6 reaches 100 %, and U7 has no limits in the
        // part data
        let found = crate::testing::fingerprints(&super::Rail12, "rail-12_on_time_and_duty");
        assert_eq!(
            found,
            [
                "RAIL-12:net +1V2_B|net +24V|part U2",
                "RAIL-12:net +3V3_A|net VIN_A|part U1",
                "RAIL-12:net +5V_C|net VIN_C|part U3",
            ],
            "{found:?}"
        );
    }

    /// U2 on a Micro-B port. Right: U1 on a Type-C port, enough for 4.2 V at 90 % duty cycle
    #[test]
    fn usb_minimum_by_the_connector() {
        let found = crate::testing::fingerprints(&super::Rail12, "rail-12_usb_ports");
        assert_eq!(
            found,
            ["RAIL-12:net +4V2_B|net /VBUS_B|part U2"],
            "{found:?}"
        );
    }
}
