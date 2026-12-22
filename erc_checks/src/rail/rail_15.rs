//! `RAIL-15` Enable pin tied or driven above its maximum, or below its high threshold

use super::enable_net::{ControlNet, Level, converter_pins, driver_supply};
use super::{designators, pin_list};
use crate::finding::FindingBuilder;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::pins::{Pin, PinUse};
use erc_analysis::value::format_si;
use erc_model::part_data::PullSide;
use erc_model::{Fact, NetId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Rail15;

static META: CheckMeta = CheckMeta {
    id: "RAIL-15",
    category: "RAIL",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PinThresholds,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// Differences below this share of a limit come from the arithmetic
const ROUNDING: f64 = 1e-6;

/// What is wrong with a level
#[derive(Clone, Copy, PartialEq, Eq)]
enum Wrong {
    AboveMaximum,
    BelowThreshold,
}

impl Check for Rail15 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The enable pins of converters and load switches, by the highest voltage that reaches the pin itself: above the
    /// pin's maximum, or above 0 V and still below its high threshold
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        converter_pins(cx, PinUse::is_enable)
            .into_iter()
            .filter_map(|pin| judged(cx, pin))
            .collect()
    }
}

fn judged(cx: &Ctx, pin: PinId) -> Option<Finding> {
    let data = cx.pins().get(pin)?;
    let net = ControlNet::of(cx, pin)?;
    let level = net.highest(cx)?;
    let supply = data
        .supply
        .as_ref()
        .and_then(|s| cx.power_tree().voltage(s.value))
        .map(|f| f.value.0);
    // The limit and the level both with every rail at its maximum: a pin on its own supply stays within it
    if let Some(limit) = data.abs_max.as_ref().or(data.operating_max.as_ref())
        && let Some(volts) = limit.value.volts(supply.map(|s| s.max))
        && level.volts > volts * (1.0 + ROUNDING)
    {
        let limit = limit.clone().map(|_| volts);
        return Some(finding(cx, pin, &net, level, &limit, Wrong::AboveMaximum));
    }
    let vih = data.vih.as_ref()?;
    let volts = vih.value.volts(supply.map(|s| s.min))?;
    let never_high = level.volts > 0.0 && level.volts < volts * (1.0 - ROUNDING);
    (never_high && on_when_high(data) && !pulled_up_inside(data)).then(|| {
        let limit = vih.clone().map(|_| volts);
        finding(cx, pin, &net, level, &limit, Wrong::BelowThreshold)
    })
}

fn on_when_high(pin: &Pin) -> bool {
    pin.what.as_ref().and_then(|w| w.value.runs_high()) == Some(true)
}

fn pulled_up_inside(pin: &Pin) -> bool {
    pin.pull
        .as_ref()
        .is_some_and(|p| p.value.side == PullSide::Up)
}

fn finding(
    cx: &Ctx,
    pin: PinId,
    net: &ControlNet,
    level: Level,
    limit: &Fact<f64>,
    wrong: Wrong,
) -> Finding {
    let shown = format_si(level.volts, Unit::Volt);
    let limit_shown = format_si(limit.value, Unit::Volt);
    let part = cx.board().pin(pin).part;
    let who = format!(
        "{} of {}",
        pin_list(cx, &[pin]),
        cx.view().value_text(part).unwrap_or("a regulator")
    );
    let from = origin(cx, net);
    let (message, name, fix) = match wrong {
        Wrong::AboveMaximum => (
            format!("{who} gets {shown} from {from}, above its maximum of {limit_shown}"),
            "maximum",
            "a divider that keeps the pin within its maximum, or an enable from logic of the right level",
        ),
        Wrong::BelowThreshold => (
            format!(
                "{who} gets at most {shown} from {from}, below its high threshold of {limit_shown}: the part may never start"
            ),
            "high threshold",
            "an enable from a higher rail, or a divider that gives more than the threshold",
        ),
    };
    let limit_text = match &limit.note {
        Some(doc) => format!("{limit_shown} ({doc})"),
        None => limit_shown,
    };
    let mut f = cx
        .finding(&META)
        .pin(pin)
        .related_parts(net.parts.iter().copied())
        .related_pins(net.drivers.iter().copied())
        .message(message)
        .fact(name, limit_text, limit.source.clone())
        .input("level", level.volts)
        .input(name, limit.value);
    for rail in sources(cx, net) {
        f = rail_fact(cx, f.related_nets([rail]), rail);
    }
    // Behind a resistor the pin's own current matters: a clamp inside the part would hold it lower
    if wrong == Wrong::AboveMaximum && level.ohms > 0.0 {
        f = f.fact(
            "pin current",
            "none",
            Provenance::Assumed {
                rule: "the pin has no internal clamp and draws no current through its resistor"
                    .into(),
            },
        );
    }
    f.fix(fix).build()
}

/// The rails the level comes from, those of the driving pins included
fn sources(cx: &Ctx, net: &ControlNet) -> BTreeSet<NetId> {
    net.ends
        .iter()
        .copied()
        .filter(|n| !cx.power().is_ground(*n))
        .chain(net.drivers.iter().filter_map(|p| driver_supply(cx, *p)))
        .collect()
}

/// `+24V through R1 and R2`, `U3.4 (PA6), supplied by +3V3`
fn origin(cx: &Ctx, net: &ControlNet) -> String {
    let rails: Vec<&str> = sources(cx, net)
        .into_iter()
        .map(|n| cx.board().net(n).name.as_str())
        .collect();
    let rails = and_list(&rails);
    let mut text = if net.drivers.is_empty() {
        rails
    } else {
        format!("{}, supplied by {rails}", pin_list(cx, &net.drivers))
    };
    if !net.parts.is_empty() {
        text = format!(
            "{text} through {}",
            designators(cx, net.parts.iter().copied())
        );
    }
    text
}

fn rail_fact<'c, 'a>(cx: &Ctx, f: FindingBuilder<'c, 'a>, rail: NetId) -> FindingBuilder<'c, 'a> {
    let Some(voltage) = cx.power_tree().voltage(rail) else {
        return f;
    };
    f.fact(
        format!("{} voltage", cx.board().net(rail).name),
        format_si(voltage.value.0.max, Unit::Volt),
        voltage.source.clone(),
    )
}

inventory::submit!(Registered(&Rail15));

#[cfg(test)]
mod tests {
    #[test]
    fn enable_levels() {
        // U1: 5 V on a pin rated for its 3.3 V supply; U11: the same from an MCU at 5 V; U2: 24 V on a 6 V pin; U3:
        // 24 V through R1 on a 6.5 V pin; U4: the divider R2, R3 gives 0.45 V; U5: 0.8 V against 0.9 V. Right: U6
        // (its own supply), U7 (a divider to 4.8 V), U8 (a 65 V pin behind R6), U9 (off, tied to ground), U10 (from
        // a connector)
        let found = crate::testing::fingerprints(&super::Rail15, "rail-15_enable_levels");
        assert_eq!(
            found,
            [
                "RAIL-15:pin U1.3",
                "RAIL-15:pin U11.3",
                "RAIL-15:pin U2.3",
                "RAIL-15:pin U3.3",
                "RAIL-15:pin U4.3",
                "RAIL-15:pin U5.3"
            ],
            "{found:?}"
        );
    }
}
