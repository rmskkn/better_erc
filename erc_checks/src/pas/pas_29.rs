//! `PAS-29` NTC inrush limiter without a bypass

use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::passive_role::PassiveRole;
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::class::ThermistorKind;
use erc_model::{NetId, PartClass, PartId, Unit};
use std::collections::BTreeSet;

pub struct Pas29;

static META: CheckMeta = CheckMeta {
    id: "PAS-29",
    category: "PAS",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::PassiveRoles,
        Need::PinRoles,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Pas29 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each NTC thermistor in series between two rails with nothing that can bridge it: no transistor, relay, switch or
    /// IC with a pin on both of its nets
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for (part, fact) in cx.passive_roles().with_role(PassiveRole::InrushLimiter) {
            let ntc = PartClass::Thermistor {
                kind: Some(ThermistorKind::Ntc),
            };
            let (one, two) = fact.value.pins;
            let (Some(from), Some(to)) = (b.pin(one).net, b.pin(two).net) else {
                continue;
            };
            if cx.classes().get(part) != ntc || is_bridged(cx, part, from, to) {
                continue;
            }
            let ohms = cx.values().get(part).value;
            let value =
                ohms.map_or_else(String::new, |v| format!(" ({})", format_si(v, Unit::Ohm)));
            out.push(
                cx.finding(&META)
                    .part(part)
                    .related_nets([from, to])
                    .message(format!(
                        "{}{value} limits the inrush current from {} to {} and nothing bridges it afterwards: it stays hot while the supply runs, and still hot it does not limit the next inrush when the supply comes back soon",
                        b.part(part).designator,
                        b.net(from).name,
                        b.net(to).name,
                    ))
                    .fact("role", PassiveRole::InrushLimiter.name(), fact.source.clone())
                    .input("bypass", "none")
                    .fix("a relay contact or a transistor across it that closes once the supply is up, or an active inrush limiter")
                    .build(),
            );
        }
        out
    }
}

/// Whether a fitted part that can carry the supply current past the limiter has pins on both nets
fn is_bridged(cx: &Ctx, limiter: PartId, from: NetId, to: NetId) -> bool {
    let b = cx.board();
    let on = |net: NetId| -> BTreeSet<PartId> {
        net_pins(b, net)
            .map(|p| b.pin(p).part)
            .filter(|p| *p != limiter && cx.fitted(*p) && !is_passive(cx.classes().get(*p)))
            .filter(|p| !cx.classes().get(*p).is_ic() || !only_measures(cx, *p, net))
            .collect()
    };
    on(from).intersection(&on(to)).next().is_some()
}

/// A part that carries no supply current past the limiter: a connector only brings both nets out, and a TVS, an LED or
/// another diode conducts at best a diode drop later
fn is_passive(class: PartClass) -> bool {
    class.is_resistor()
        || class.is_capacitor()
        || class.is_connector()
        || matches!(
            class,
            PartClass::Thermistor { .. }
                | PartClass::TestPoint
                | PartClass::Diode { .. }
                | PartClass::Opamp
                | PartClass::Comparator
        )
}

/// Whether an IC only measures the net: a current monitor over the limiter
fn only_measures(cx: &Ctx, ic: PartId, net: NetId) -> bool {
    net_pins(cx.board(), net)
        .filter(|p| cx.board().pin(*p).part == ic)
        .all(|p| matches!(cx.pins().what(p), Some(PinUse::Sense | PinUse::AnalogInput)))
}

inventory::submit!(Registered(&Pas29));

#[cfg(test)]
mod tests {
    #[test]
    fn a_limiter_that_stays_in_the_path() {
        // TH1 between +48V and VBUS_F, TH4 with a TVS, TH5 with a current monitor and TH6 with an LED across it. Right:
        // TH2 with a relay contact across it, TH3 with a MOSFET across it
        let found = crate::testing::fingerprints(&super::Pas29, "pas-29_inrush_bypass");
        let expected = [
            "PAS-29:part TH1",
            "PAS-29:part TH4",
            "PAS-29:part TH5",
            "PAS-29:part TH6",
        ];
        assert_eq!(found, expected, "{found:?}");
    }
}
