//! `PAS-16` Cable-fed or hot-plugged power input with only low-ESR ceramics

use crate::meta::*;
use crate::pin::pin_14::{self, Rings, Weakest};
use crate::pin::power_input::{PowerInput, power_inputs};
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::supply::caps_to_ground;
use erc_analysis::value::format_si;
use erc_model::passive::{PassiveParam, Technology};
use erc_model::{PartId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Pas16;

static META: CheckMeta = CheckMeta {
    id: "PAS-16",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
        Need::PassiveTech,
    ],
    overlaps: &["PIN-14"],
    params: &[],
};

impl Check for Pas16 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each power input that rings when it is plugged in and whose bulk capacitors are ceramic too, with a part
    /// behind it that does not stand the peak
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        power_inputs(cx)
            .iter()
            .filter_map(|input| {
                let rings = pin_14::rings(cx, input)?;
                let volts = cx.power_tree().volts_max(input.port.net)?;
                let caps = ceramic_bulk(cx, input)?;
                let peak = volts * overshoot(cx);
                let weakest = pin_14::weakest(cx, input).filter(|w| w.limit.value < peak)?;
                Some(finding(cx, input, &rings, &caps, volts, &weakest))
            })
            .collect()
    }
}

/// The setting it shares with `PIN-14`
fn overshoot(cx: &Ctx) -> f64 {
    cx.param(&pin_14::META, "overshoot")
}

/// The capacitors of an input when every one is known to be a ceramic, one of them is so large that `PIN-14` counts
/// it as bulk, and nothing else damps or limits the input
fn ceramic_bulk(cx: &Ctx, input: &PowerInput) -> Option<BTreeSet<PartId>> {
    if pin_14::guarded(cx, input) || input.reached.keys().any(|n| pin_14::snubbed(cx, *n)) {
        return None;
    }
    let caps: BTreeSet<PartId> = input
        .reached
        .keys()
        .flat_map(|n| caps_to_ground(cx.view(), cx.classes(), cx.power(), *n))
        .collect();
    let ceramic = |p: PartId| {
        cx.passive_tech()
            .get(p)
            .is_some_and(|t| t.technology() == Some(Technology::Mlcc))
    };
    let bulk_min = cx.param(&pin_14::META, "bulk_min");
    let bulk = |p: PartId| cx.values().get(p).value.is_some_and(|c| c >= bulk_min);
    (caps.iter().all(|p| ceramic(*p)) && caps.iter().any(|p| bulk(*p))).then_some(caps)
}

fn finding(
    cx: &Ctx,
    input: &PowerInput,
    rings: &Rings,
    caps: &BTreeSet<PartId>,
    volts: f64,
    weakest: &Weakest,
) -> Finding {
    let b = cx.board();
    let port = &input.port;
    let show = |v: f64| format_si(v, Unit::Volt);
    let limit = &weakest.limit;
    let load = pin_list(cx, &[weakest.pin]);
    let (name, value, source) = &rings.fact;
    let mut f = cx
        .finding(&META)
        .pins(port.pins.iter().copied())
        .net(port.net)
        .related_parts(caps.iter().copied())
        .related_pins([weakest.pin])
        .message(format!(
            "the supply at {} ({}) {}, and its bulk capacitance is ceramic, {}: without series resistance it does not damp the cable, and the input can ring up to {}, above the {} that {load} stands",
            pin_list(cx, &port.pins),
            b.net(port.net).name,
            rings.how,
            designators(cx, caps.iter().copied()),
            show(volts * overshoot(cx)),
            show(limit.value),
        ))
        .fact(*name, value, source.clone())
        .fact(
            format!("{load} absolute maximum"),
            show(limit.value),
            limit.source.clone(),
        )
        .fact(
            "overshoot",
            overshoot(cx),
            cx.param_source(&pin_14::META, "overshoot"),
        )
        .input("supply.volts", volts)
        .input("overshoot", overshoot(cx))
        .input("abs_max", limit.value);
    for cap in caps {
        if let Some(kind) = technology_source(cx, *cap) {
            f = f.fact(
                format!("{} technology", b.part(*cap).designator),
                Technology::Mlcc.describe(),
                kind,
            );
        }
    }
    if let Some(voltage) = cx.power_tree().voltage(port.net) {
        f = f.fact(
            format!("{} voltage", b.net(port.net).name),
            show(volts),
            voltage.source.clone(),
        );
    }
    f.fix("an electrolytic or polymer capacitor of several times the ceramic capacitance across the input, a small resistor in series with a capacitor, or a TVS (PIN-5)")
        .build()
}

/// What says that a capacitor is ceramic
fn technology_source(cx: &Ctx, cap: PartId) -> Option<Provenance> {
    let stated = cx.passive_tech().get(cap)?.best(PassiveParam::Technology)?;
    Some(stated.fact.source.clone())
}

inventory::submit!(Registered(&Pas16));

#[cfg(test)]
mod tests {
    #[test]
    fn ceramic_bulk_at_the_input() {
        // J1 is plugged in live, J2 comes over 3 m of cable, both with 100 µF of ceramic. Right: J3 (small ceramics
        // alone, PIN-14's), J4 (an electrolytic), J5 (nothing says what the 100 µF capacitor is), J6 (1 Ω in series
        // with a capacitor), J7 (never plugged in live), J8 (5 V: the peak stays within the rating)
        let found = crate::testing::fingerprints(&super::Pas16, "pas-16_ceramic_bulk");
        assert_eq!(
            found,
            ["PAS-16:net +12V_A|pin J1.1", "PAS-16:net +12V_B|pin J2.1"],
            "{found:?}"
        );
    }
}
