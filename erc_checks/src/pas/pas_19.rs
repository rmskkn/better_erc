//! `PAS-19` Small chip resistor that takes the strikes on an outside line ahead of its protection

use super::pasrobust_codes::named;
use crate::conn::conn_1::external;
use crate::conn::protect::{NO_OHMS, guarded, joined};
use crate::meta::*;
use crate::text::and_list;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::package::CaseSize;
use erc_analysis::passive_role::{Assignment, PassiveRole};
use erc_analysis::passive_tech::Stated;
use erc_model::passive::{PassiveParam, Technology};
use erc_model::{NetId, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pas19;

static META: CheckMeta = CheckMeta {
    id: "PAS-19",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Conduction,
        Need::PassiveTech,
        Need::PassiveRoles,
    ],
    overlaps: &[],
    params: &[Param {
        name: "min_length",
        default: 1.6,
        unit: "mm",
        doc: "the body length from which a chip resistor takes the strikes on a line: 1.6 mm is case 0603",
        choices: &[],
    }],
};

/// The word of `pulse` for a resistor built for surges
const ANTI_SURGE: &str = "anti_surge";
/// The word of `pulse` for a resistor of a general-purpose series
const STANDARD: &str = "standard";

/// A capacitor to ground at the connector from which it takes a strike: the 150 pF of the IEC 61000-4-2 generator at
/// 8 kV leave 120 V on it
const TAKES_STRIKE: f64 = 10e-9;

/// The weak resistors of one connector: the order codes that are, and the pins they stand in series with
#[derive(Default)]
struct Weak<'c> {
    codes: BTreeMap<PartId, Vec<&'c Stated>>,
    pins: BTreeSet<PinId>,
    nets: BTreeSet<NetId>,
}

impl Check for Pas19 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each resistor in series with a pin of a connector that a cable, card or plug from outside goes into, where the
    /// protection of the line is on the board side of the resistor and nothing on the connector side takes the strike:
    /// one of an order code that is a chip below `min_length` of thin film, or of thick film of a general-purpose
    /// series. One finding for a connector.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut by: BTreeMap<PartId, Weak> = BTreeMap::new();
        for (resistor, role) in cx.passive_roles().with_role(PassiveRole::ConnectorSeries) {
            let Some(line) = ahead_of_protection(cx, &role.value) else {
                continue;
            };
            let codes = weak(cx, resistor);
            if codes.is_empty() {
                continue;
            }
            for pin in &role.value.serves {
                let connector = b.pin(*pin).part;
                if !external(cx, connector) {
                    continue;
                }
                let found = by.entry(connector).or_default();
                found.codes.insert(resistor, codes.clone());
                found.pins.insert(*pin);
                found.nets.insert(line);
            }
        }
        by.iter()
            .map(|(connector, found)| finding(cx, *connector, found))
            .collect()
    }
}

/// The net at the connector end of a resistor whose other end only is guarded
fn ahead_of_protection(cx: &Ctx, role: &Assignment) -> Option<NetId> {
    let b = cx.board();
    let ends = [role.pins.0, role.pins.1].map(|p| connected(cx, p));
    let outer = role.serves.iter().find_map(|p| b.pin(*p).net)?;
    let [Some(first), Some(second)] = ends else {
        return None;
    };
    let line = joined(cx, outer, NO_OHMS);
    let inner = match (line.contains_key(&first), line.contains_key(&second)) {
        (true, false) => second,
        (false, true) => first,
        _ => return None,
    };
    let is_guarded = |from: NetId| {
        joined(cx, from, NO_OHMS)
            .into_keys()
            .any(|net| guarded(cx, net))
    };
    let takes_strike = || line.keys().any(|net| held_by_capacitor(cx, *net));
    (!cx.power().is_power_net(outer) && !is_guarded(outer) && is_guarded(inner) && !takes_strike())
        .then_some(outer)
}

/// Whether the capacitors from a net to ground swallow the charge of a strike
fn held_by_capacitor(cx: &Ctx, net: NetId) -> bool {
    let farads: f64 = cx
        .conduction()
        .edges_at(net)
        .filter(|e| cx.power().is_ground(e.far(net)))
        .filter_map(|e| match e.element {
            Element::Capacitor(farads) => farads,
            _ => None,
        })
        .sum();
    farads >= TAKES_STRIKE
}

/// The order codes of a resistor that are weak against a strike, each with the statement of its technology
fn weak<'c>(cx: &'c Ctx, part: PartId) -> Vec<&'c Stated> {
    let Some(tech) = cx.passive_tech().get(part) else {
        return Vec::new();
    };
    let least = cx.param(&META, "min_length");
    let made_of = tech.each(PassiveParam::Technology);
    let cases = tech.each(PassiveParam::Case);
    let pulses = tech.each(PassiveParam::Pulse);
    made_of
        .into_iter()
        .zip(cases)
        .zip(pulses)
        .filter_map(|((made_of, case), pulse)| {
            let made_of = made_of?;
            // A cylinder (MELF) has another code and is no case of this list
            let case = CaseSize::parse(case?.value().word()?)?;
            let pulse = pulse.and_then(|p| p.value().word());
            let is_weak = match made_of.technology()? {
                Technology::ThinFilm => pulse != Some(ANTI_SURGE),
                Technology::ThickFilm => pulse == Some(STANDARD),
                _ => false,
            };
            (is_weak && case.length_mm() < least).then_some(made_of)
        })
        .collect()
}

fn finding(cx: &Ctx, connector: PartId, found: &Weak) -> Finding {
    let b = cx.board();
    let who: Vec<String> = found
        .codes
        .iter()
        .map(|(part, codes)| named(cx, *part, codes))
        .collect();
    let (is, a, takes) = if who.len() == 1 {
        ("is", "a small chip resistor", "it takes")
    } else {
        ("are", "small chip resistors", "they take")
    };
    let mut f = cx
        .finding(&META)
        .parts(found.codes.keys().copied())
        .related_parts([connector])
        .related_pins(found.pins.iter().copied())
        .related_nets(found.nets.iter().copied())
        .message(format!(
            "{} {is} {a} between {} and the protection of the line: {takes} every discharge into the connector, and the value drifts or the film opens",
            and_list(&who),
            b.part(connector).designator,
        ));
    for (part, codes) in &found.codes {
        let name = &b.part(*part).designator;
        for made_of in codes {
            f = f
                .fact(
                    format!("{name} technology"),
                    made_of.value(),
                    made_of.fact.source.clone(),
                )
                .input(format!("{name}.technology"), made_of.value());
        }
    }
    f.fix("the ESD diode on the connector side of the resistor; else an anti-surge thick film resistor, a MELF resistor or a larger case")
        .build()
}

inventory::submit!(Registered(&Pas19));

#[cfg(test)]
mod tests {
    #[test]
    fn small_resistors_ahead_of_the_clamp() {
        // R1 (thick film) and R2 (thin film) of J1, one finding, and R10 with 1 nF at the connector. Right: R3 (the clamp on the connector side), R4 (case
        // 1206), R5 (anti-surge), R6 (no order code), R7 (a header), R8 (no protection behind it), R9
        // (100 nF at the connector)
        let found = crate::testing::fingerprints(&super::Pas19, "pas-19_resistor_ahead_of_clamp");
        assert_eq!(
            found,
            ["PAS-19:part R10", "PAS-19:part R1|part R2"],
            "{found:?}"
        );
    }
}
