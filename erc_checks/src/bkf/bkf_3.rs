//! `BKF-3` A pass-transistor translator whose body diodes feed the high side's rail while it is off

use super::bkf_1::OFF_CURRENT_MAX;
use super::bkf_clamps::diode_current;
use super::bkf_lines::holds_high;
use crate::i2c::offbus_devices::off_while;
use crate::lvl::level_links::{Network, rail};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::Drive;
use erc_analysis::power_states::OffWhile;
use erc_analysis::value::format_si;
use erc_model::{Fact, NetId, PinId, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Bkf3;

static META: CheckMeta = CheckMeta {
    id: "BKF-3",
    category: "BKF",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PowerStates,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[OFF_CURRENT_MAX],
};

/// The way from a rail that is on through one transistor's body diode into a rail that is off
struct Way {
    diode: Edge,
    gate: NetId,
    /// The output that holds the low side high; `None` for its pull-ups
    holder: Option<PinId>,
    volts: f64,
    /// The resistance on both sides of the diode
    ohms: f64,
    why: Fact<OffWhile>,
}

impl Way {
    fn amps(&self) -> f64 {
        diode_current(self.volts, self.ohms)
    }
}

impl Check for Bkf3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The transistors between two signal lines with the gate on a rail (translators), whose body diode points from a
    /// line that is high to one with a pull-up to a rail that is off: one finding for each pair of rails
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let limit = cx.param(&META, OFF_CURRENT_MAX.name);
        let mut pairs: BTreeMap<(NetId, NetId), Vec<Way>> = BTreeMap::new();
        for diode in &cx.conduction().edges {
            if diode.element != Element::BodyDiode {
                continue;
            }
            let Some(way) = way(cx, diode).filter(|way| way.amps() > limit) else {
                continue;
            };
            pairs
                .entry((way.why.value.on, way.why.value.off))
                .or_default()
                .push(way);
        }
        pairs
            .into_iter()
            .filter_map(|((on, off), ways)| finding(cx, on, off, &ways))
            .collect()
    }
}

/// The way through a body diode; `None` for a transistor that is no translator, and when the rail behind it is on
/// with the one in front
fn way(cx: &Ctx, diode: &Edge) -> Option<Way> {
    let power = cx.power();
    if power.is_power_net(diode.a) || power.is_power_net(diode.b) {
        return None;
    }
    let gate = translator_gate(cx, diode)?;
    let low = Network::around(cx, diode.a)?;
    let high = Network::around(cx, diode.b)?;
    // Joined by a resistor besides the transistor: no translator
    if low.nets.contains(&diode.b) {
        return None;
    }
    let High { on, holder, driven } = high_level(cx, &low)?;
    let (off, why) = high.pull_up_rails(cx).into_iter().find_map(|off| {
        let why = off_while(cx, off, on)?;
        Some((off, why))
    })?;
    let volts_of = |net: NetId| cx.power_tree().volts(net);
    let (volts, before) = low.level_with(cx, driven, diode.a, &volts_of)?;
    let off_volts = |net: NetId| {
        if net == off { Some(0.0) } else { volts_of(net) }
    };
    let (rest, behind) = high.level_with(cx, None, diode.b, &off_volts)?;
    Some(Way {
        diode: *diode,
        gate,
        holder,
        volts: volts - rest,
        ohms: before + behind,
        why,
    })
}

/// The gate net of the transistor of a body diode, when a rail holds it: directly or by a resistor
fn translator_gate(cx: &Ctx, diode: &Edge) -> Option<NetId> {
    let gate = cx.conduction().edges_at(diode.a).find_map(|edge| {
        let ends = [edge.a, edge.b];
        match edge.element {
            Element::Transistor { control }
                if edge.part == diode.part
                    && ends.contains(&diode.a)
                    && ends.contains(&diode.b) =>
            {
                control
            }
            _ => None,
        }
    })?;
    let power = cx.power();
    let held = if power.is_power_net(gate) {
        power.is_rail(gate)
    } else {
        !Network::around(cx, gate)?.pull_up_rails(cx).is_empty()
    };
    held.then_some(gate)
}

/// What makes the low side of a translator high
struct High {
    on: NetId,
    /// The output that does; `None` for pull-ups
    holder: Option<PinId>,
    /// The net that output holds, and its voltage
    driven: Option<(NetId, f64)>,
}

/// What makes the low side high: an output that drives both ways, else the pull-ups, else a pin that may drive
fn high_level(cx: &Ctx, low: &Network) -> Option<High> {
    let b = cx.board();
    let by_pin = |sure: bool| {
        low.nets
            .iter()
            .flat_map(|net| net_pins(b, *net))
            .find_map(|pin| {
                let drive = holds_high(cx, pin)?;
                if sure && drive == Drive::Bidirectional {
                    return None;
                }
                let supply = rail(cx, pin)?;
                Some(High {
                    on: supply.net,
                    holder: Some(pin),
                    driven: Some((b.pin(pin).net?, supply.volts)),
                })
            })
    };
    by_pin(true)
        .or_else(|| {
            let on = low.pull_up_rails(cx).into_iter().next()?;
            Some(High {
                on,
                holder: None,
                driven: None,
            })
        })
        .or_else(|| by_pin(false))
}

fn finding(cx: &Ctx, on: NetId, off: NetId, ways: &[Way]) -> Option<Finding> {
    let b = cx.board();
    let worst = ways.iter().max_by(|x, y| x.amps().total_cmp(&y.amps()))?;
    let (from, to) = (&b.net(on).name, &b.net(off).name);
    let parts: BTreeSet<_> = ways.iter().map(|way| way.diode.part).collect();
    let why = &worst.why.value;
    let mut f = cx
        .finding(&META)
        .nets([on, off])
        .related_parts(parts.iter().copied())
        .related_parts(why.parts(b))
        .related_pins(why.pins())
        .message(format!(
            "{to} is off when {}: the body diodes of the translator {} then pass the high level of the {from} side on, and its pull-ups feed {to} with up to {} a line",
            why.reason(b),
            designators(cx, parts.iter().copied()),
            format_si(worst.amps(), Unit::Ampere),
        ))
        .fact(format!("{to} off"), why.reason(b), worst.why.source.clone());
    for way in ways {
        f = f
            .related_nets([way.diode.a, way.diode.b, way.gate])
            .related_pins(way.holder)
            .input(format!("{}.volts", b.pin_name(way.diode.pins.0)), way.volts)
            .input(format!("{}.ohms", b.pin_name(way.diode.pins.0)), way.ohms);
    }
    if let Some(volts) = cx.power_tree().voltage(on) {
        f = f.fact(
            format!("{from} voltage"),
            format_si(volts.value.0.nominal, Unit::Volt),
            volts.source.clone(),
        );
    }
    Some(
        f.fact(
            OFF_CURRENT_MAX.name,
            format_si(cx.param(&META, OFF_CURRENT_MAX.name), Unit::Ampere),
            cx.param_source(&META, OFF_CURRENT_MAX.name),
        )
        .fix("the high side's rail on whenever the low side is, or a translator with Ioff on both ports")
        .build(),
    )
}

inventory::submit!(Registered(&Bkf3));

#[cfg(test)]
mod tests {
    #[test]
    fn translators_into_a_rail_that_is_off() {
        // Q1 and Q2 between pull-ups to the rail that stays on and one that is switched. Right: Q3 (100 kΩ on both
        // sides), Q4 (its high side stays on too), Q5 (the low side is the one switched off)
        let found = crate::testing::fingerprints(&super::Bkf3, "bkf-3_translator_body_diodes");
        assert_eq!(found, ["BKF-3:net +3V3|net +3V3_A"], "{found:?}");
    }
}
