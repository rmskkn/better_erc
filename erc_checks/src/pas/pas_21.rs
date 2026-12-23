//! `PAS-21` Capacitor across the mains or an isolation barrier that is not safety rated

use super::pasrobust_codes::{failing, named};
use crate::gnd::isolation::{Isolation, is_circuit_ground};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::passive_tech::{Stated, TechSource};
use erc_model::passive::PassiveParam;
use erc_model::{Net, NetId, PartId};
use std::collections::BTreeMap;

pub struct Pas21;

static META: CheckMeta = CheckMeta {
    id: "PAS-21",
    category: "PAS",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::PassiveTech,
    ],
    overlaps: &["GND-6"],
    params: &[Param {
        name: "min_barrier_voltage",
        default: 1000.0,
        unit: "V",
        doc: "a capacitor between two isolated grounds that states less than this is GND-5's: it does not belong there at all",
        choices: &[],
    }],
};

/// Where a capacitor needs a safety class
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    /// Between two mains lines: class X, and a Y capacitor is better still
    AcrossMains,
    /// From a mains line to earth or the chassis: class Y
    MainsToEarth,
    /// Between the grounds of two isolated sides: class Y
    Barrier,
}

/// The capacitors in one place between two nets, each with the order codes that are not of its class
type Unrated<'c> = BTreeMap<(Place, NetId, NetId), BTreeMap<PartId, Vec<&'c Stated>>>;

impl Check for Pas21 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each capacitor between two mains lines, from a mains line to earth or the chassis, and between the grounds of
    /// two isolated sides, with an order code of a series that its maker does not certify, or of class X where a Y
    /// capacitor belongs. One finding for a pair of nets. An order code of which no class is known says nothing.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let isolation = Isolation::of(cx);
        let mut unrated: Unrated = BTreeMap::new();
        for edge in &cx.conduction().edges {
            if !matches!(edge.element, Element::Capacitor(_))
                || !cx.classes().get(edge.part).is_capacitor()
            {
                continue;
            }
            let Some(place) = place(cx, &isolation, edge) else {
                continue;
            };
            let codes = failing(cx, edge.part, PassiveParam::SafetyClass, |class| {
                class.word().is_some_and(|w| !fits(place, w))
            });
            if !codes.is_empty() {
                let nets = (edge.a.min(edge.b), edge.a.max(edge.b));
                unrated
                    .entry((place, nets.0, nets.1))
                    .or_default()
                    .insert(edge.part, codes);
            }
        }
        unrated
            .into_iter()
            .map(|((place, a, b), parts)| finding(cx, &isolation, place, [a, b], &parts))
            .collect()
    }
}

/// Whether a capacitor of an IEC 60384-14 class may be in a place
fn fits(place: Place, class: &str) -> bool {
    class.starts_with('Y') || place == Place::AcrossMains && class.starts_with('X')
}

fn place(cx: &Ctx, isolation: &Isolation, edge: &Edge) -> Option<Place> {
    let ends = [edge.a, edge.b];
    let mains = ends.map(|n| is_mains(cx.board().net(n)));
    if mains == [true, true] {
        return Some(Place::AcrossMains);
    }
    let grounds = ends.map(|n| cx.power().is_ground(n));
    let circuit = ends.map(|n| is_circuit_ground(cx, n));
    let earth = |i: usize| grounds[i] && !circuit[i];
    if mains[0] && earth(1) || mains[1] && earth(0) {
        return Some(Place::MainsToEarth);
    }
    let sides = ends.map(|n| isolation.domain(n));
    let [Some(a), Some(b)] = sides else {
        return None;
    };
    (circuit == [true, true] && isolation.apart(a, b) && !left_to_gnd_5(cx, edge.part))
        .then_some(Place::Barrier)
}

/// Whether the Value or the Voltage field states a voltage so low that `GND-5` reports the capacitor
fn left_to_gnd_5(cx: &Ctx, part: PartId) -> bool {
    let least = cx.param(&META, "min_barrier_voltage");
    cx.passive_tech().get(part).is_some_and(|tech| {
        tech.all(PassiveParam::RatedVoltage)
            .filter(|s| matches!(s.from, TechSource::Field | TechSource::Value))
            .any(|s| s.value().number().is_some_and(|v| v < least))
    })
}

/// Whether a net has the class `Mains`, alone or with others
fn is_mains(net: &Net) -> bool {
    let classes = net.class.get();
    classes.is_some_and(|c| c.split(',').any(|c| c.trim().eq_ignore_ascii_case("mains")))
}

fn finding(
    cx: &Ctx,
    isolation: &Isolation,
    place: Place,
    nets: [NetId; 2],
    parts: &BTreeMap<PartId, Vec<&Stated>>,
) -> Finding {
    let b = cx.board();
    let who: Vec<String> = parts
        .iter()
        .map(|(part, codes)| named(cx, *part, codes))
        .collect();
    let who = and_list(&who);
    let one = parts.len() == 1;
    let (is, fails) = if one {
        ("is", "it fails")
    } else {
        ("are", "one fails")
    };
    let [first, second] = nets.map(|n| b.net(n).name.as_str());
    let mut f = cx
        .finding(&META)
        .parts(parts.keys().copied())
        .related_nets(nets);
    let message = match place {
        Place::AcrossMains => format!(
            "{who} {is} across the mains, from {first} to {second}, and not of class X: a surge can break an ordinary capacitor down, and a short across the mains burns"
        ),
        Place::MainsToEarth => format!(
            "{who} {is} between {first} and {second}, mains and what can be touched, and not of class Y: when {fails} short, mains is on what can be touched"
        ),
        Place::Barrier => {
            let sides = nets.map(|n| isolation.domain(n));
            let barriers = match sides {
                [Some(a), Some(b)] => isolation.between(a, b),
                _ => Vec::new(),
            };
            let of = if barriers.is_empty() {
                String::new()
            } else {
                format!(" of {}", designators(cx, barriers.iter().copied()))
            };
            f = f.related_parts(barriers);
            let known =
                cx.config().intent.isolation_voltage.is_some() || b.nets.iter().any(is_mains);
            let mut message = format!(
                "{who} {is} across the barrier{of}, from {first} to {second}, and not of class Y: when {fails} short, the barrier is gone"
            );
            if !known {
                // A barrier against noise or ground loops alone needs no safety capacitor
                f = f.severity(Severity::Warning);
                message.push_str("; nothing states the voltage that the barrier must hold");
            }
            message
        }
    };
    for (part, codes) in parts {
        let name = &b.part(*part).designator;
        for stated in codes {
            f = f
                .fact(
                    format!("{name} safety class"),
                    stated.value(),
                    stated.fact.source.clone(),
                )
                .input(format!("{name}.safety_class"), stated.value());
        }
    }
    f.message(message)
        .fix(match place {
            Place::AcrossMains => {
                "a capacitor of class X2, or X1 where the standard of the product asks for it"
            }
            Place::MainsToEarth | Place::Barrier => {
                "a capacitor of class Y2, or Y1 for reinforced isolation, in a footprint with the creepage distance of its class"
            }
        })
        .build()
}

inventory::submit!(Registered(&Pas21));

#[cfg(test)]
mod tests {
    use super::Pas21;
    use crate::testing::{fingerprints, report_with, with_project};
    use crate::{RunOptions, Severity};

    const SCHEMATIC: &str = "pas-21_unrated_safety_capacitors";

    #[test]
    fn capacitors_without_a_safety_class() {
        // C1 across the mains, C3 from the mains to earth with a class X order code beside a right one, C5 and C6
        // across the barrier of U1. Right: C2 (class X2), C4 (class Y2), C7 (class Y2), C8 (no order code), C9 (on
        // one side), C10 (50 V stated: GND-5's)
        let found = fingerprints(&Pas21, SCHEMATIC);
        assert_eq!(
            found,
            ["PAS-21:part C1", "PAS-21:part C3", "PAS-21:part C5|part C6"],
            "{found:?}"
        );
    }

    #[test]
    fn a_barrier_of_no_stated_voltage() {
        // Without mains on the board and without a stated voltage the barrier may be there against noise alone
        const NO_MAINS: &str = "pas-21_barrier_without_mains";
        let severities = |opts: &RunOptions| -> Vec<Severity> {
            let report = report_with(&Pas21, NO_MAINS, opts);
            report.findings.iter().map(|f| f.severity).collect()
        };
        assert_eq!(severities(&RunOptions::default()), [Severity::Warning]);
        let mut opts = with_project(NO_MAINS);
        opts.config.intent.isolation_voltage = Some(1500.0);
        assert_eq!(severities(&opts), [Severity::Error]);
    }
}
