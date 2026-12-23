//! `PAS-27` Resistor array whose elements sit at very different potentials or mix power and precision

use super::pasres_grade::Sourced;
use super::pasres_volts::volts;
use crate::losses::{about, assumed};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::passive_role::PassiveRole;
use erc_analysis::passive_tech::Passive;
use erc_analysis::value::format_si;
use erc_model::passive::PassiveParam;
use erc_model::{Board, NetId, PartId, PinId, Provenance, Unit, natural_cmp};
use std::collections::BTreeMap;

pub struct Pas27;

static META: CheckMeta = CheckMeta {
    id: "PAS-27",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::Conduction,
        Need::PassiveRoles,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "element_voltage",
            default: 50.0,
            unit: "V",
            doc: "the highest voltage between two elements of an array for which no source states one",
            choices: &[],
        },
        Param {
            name: "power_share",
            default: 25.0,
            unit: "%",
            doc: "the share of its rated power from which an element heats its neighbours",
            choices: &[],
        },
    ],
};

/// A net of an element and its voltage
type Level = (NetId, Sourced);

/// Two neighbouring elements with too high a voltage between them
struct Apart {
    /// Of the one element and of the other
    levels: [Level; 2],
    volts: f64,
    allowed: Sourced,
}

/// An element that gets warm in the same package as one that sets an accuracy
struct Warm {
    hot: [PinId; 2],
    precise: [PinId; 2],
    role: PassiveRole,
    role_source: Provenance,
    watts: f64,
    rated: Sourced,
}

impl Check for Pas27 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each array of separate resistors: the highest known voltage between the ends of two elements that lie side by
    /// side against the array's rating, and an element between nets of known voltage that takes more than `power_share` of its
    /// rated power while another one is part of a divider or gain network that sets an accuracy
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut arrays: BTreeMap<PartId, Vec<Edge>> = BTreeMap::new();
        for edge in &cx.conduction().edges {
            if matches!(edge.element, Element::Resistor(_)) {
                arrays.entry(edge.part).or_default().push(*edge);
            }
        }
        arrays
            .iter_mut()
            .filter(|(_, elements)| elements.len() > 1)
            .filter_map(|(part, elements)| {
                in_package_order(cx, elements);
                let apart = apart(cx, *part, elements);
                let warm = warm(cx, *part, elements);
                (apart.is_some() || warm.is_some())
                    .then(|| finding(cx, *part, apart.as_ref(), warm.as_ref()))
            })
            .collect()
    }
}

/// Sorts the elements by the lowest pin number of each, the order they sit in the package
fn in_package_order(cx: &Ctx, elements: &mut [Edge]) {
    let b = cx.board();
    elements.sort_by(|x, y| natural_cmp(first_pin(b, x), first_pin(b, y)));
}

/// The lower pin number of an element
fn first_pin<'b>(b: &'b Board, e: &Edge) -> &'b str {
    &b.pin(ends(b, e)[0].0).number
}

/// The pins of an element with their nets, the lower pin number first
fn ends(b: &Board, e: &Edge) -> [(PinId, NetId); 2] {
    let (one, two) = ((e.pins.0, e.a), (e.pins.1, e.b));
    if natural_cmp(&b.pin(one.0).number, &b.pin(two.0).number).is_le() {
        [one, two]
    } else {
        [two, one]
    }
}

/// The nets of two neighbouring elements that lie side by side. With the pins of an element across the package (1 and
/// 8, 2 and 7) these are the ends on the same side, with its pins in a row (1 and 2, 3 and 4) the last pin of the one
/// and the first of the other.
fn side_by_side(b: &Board, one: &Edge, two: &Edge) -> Vec<(NetId, NetId)> {
    let ([a1, a2], [b1, b2]) = (ends(b, one), ends(b, two));
    if natural_cmp(&b.pin(a2.0).number, &b.pin(b1.0).number).is_le() {
        vec![(a2.1, b1.1)]
    } else {
        vec![(a1.1, b1.1), (a2.1, b2.1)]
    }
}

/// The pair of neighbours with the highest voltage between them, when it is above the rating
fn apart(cx: &Ctx, part: PartId, elements: &[Edge]) -> Option<Apart> {
    let allowed = cx
        .passive_tech()
        .get(part)
        .and_then(|p| lowest(p, PassiveParam::ElementVoltage))
        .unwrap_or_else(|| {
            (
                cx.param(&META, "element_voltage"),
                assumed(cx, &META, "element_voltage"),
            )
        });
    let level = |net: NetId| -> Option<Level> { Some((net, volts(cx, net)?)) };
    let mut worst: Option<Apart> = None;
    for pair in elements.windows(2) {
        for (one, two) in side_by_side(cx.board(), &pair[0], &pair[1]) {
            let Some((one, two)) = level(one).zip(level(two)) else {
                continue;
            };
            let volts = (one.1.0 - two.1.0).abs();
            if volts > allowed.0 && worst.as_ref().is_none_or(|w| volts > w.volts) {
                worst = Some(Apart {
                    levels: [one, two],
                    volts,
                    allowed: allowed.clone(),
                });
            }
        }
    }
    worst
}

/// The lowest number of a parameter among the order codes; `None` when one code states none
fn lowest(passive: &Passive, param: PassiveParam) -> Option<Sourced> {
    passive
        .each(param)
        .into_iter()
        .map(|s| {
            let s = s?;
            Some((s.value().number()?, s.fact.source.clone()))
        })
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The hottest element above its share of the rating beside one that sets an accuracy
fn warm(cx: &Ctx, part: PartId, elements: &[Edge]) -> Option<Warm> {
    let rated = lowest(cx.passive_tech().get(part)?, PassiveParam::Power)?;
    let limit = rated.0 * cx.param(&META, "power_share") / 100.0;
    let (hot, watts) = elements
        .iter()
        .filter_map(|e| {
            let Element::Resistor(Some(ohms)) = e.element else {
                return None;
            };
            let across = volts(cx, e.a)?.0 - volts(cx, e.b)?.0;
            (ohms > 0.0).then(|| (e, across * across / ohms))
        })
        .filter(|(_, watts)| *watts > limit)
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    let precise = |e: &Edge| {
        cx.passive_roles().get(part).iter().find_map(|f| {
            let role = f.value.role;
            let sets = matches!(
                role,
                PassiveRole::FeedbackDivider
                    | PassiveRole::RefDivider
                    | PassiveRole::AdcDivider
                    | PassiveRole::Gain
            );
            let (one, two) = f.value.pins;
            let same = [(one, two), (two, one)].contains(&e.pins);
            (sets && same).then(|| (role, f.source.clone()))
        })
    };
    let (other, (role, role_source)) = elements
        .iter()
        .filter(|e| e.pins != hot.pins)
        .find_map(|e| Some((e, precise(e)?)))?;
    Some(Warm {
        hot: [hot.pins.0, hot.pins.1],
        precise: [other.pins.0, other.pins.1],
        role,
        role_source,
        watts,
        rated,
    })
}

fn finding(cx: &Ctx, part: PartId, apart: Option<&Apart>, warm: Option<&Warm>) -> Finding {
    let b = cx.board();
    let mut faults = Vec::new();
    let mut f = cx.finding(&META).part(part);
    if let Some(a) = apart {
        let [one, two] = &a.levels;
        let guess = if a.allowed.1.is_estimate() {
            "taken as "
        } else {
            ""
        };
        faults.push(format!(
            "two neighbouring elements have {} between {} and {}, above the {guess}{} that the insulation between them takes",
            about(a.volts, Unit::Volt),
            b.net(one.0).name,
            b.net(two.0).name,
            format_si(a.allowed.0, Unit::Volt),
        ));
        for (net, (volts, source)) in &a.levels {
            f = f.related_nets([*net]).fact(
                format!("{} voltage", b.net(*net).name),
                format_si(*volts, Unit::Volt),
                source.clone(),
            );
        }
        f = f
            .fact(
                "voltage between elements",
                format!("at most {}", format_si(a.allowed.0, Unit::Volt)),
                a.allowed.1.clone(),
            )
            .input("volts", a.volts)
            .input("element_voltage", a.allowed.0);
    }
    if let Some(w) = warm {
        faults.push(format!(
            "the element at {} turns {} of its {} into heat beside the {} at {}, whose value moves with the temperature",
            pin_list(cx, &w.hot),
            about(w.watts, Unit::Watt),
            format_si(w.rated.0, Unit::Watt),
            w.role.name(),
            pin_list(cx, &w.precise),
        ));
        f = f
            .related_pins(w.hot.into_iter().chain(w.precise))
            .fact(
                "rated power of an element",
                format_si(w.rated.0, Unit::Watt),
                w.rated.1.clone(),
            )
            .fact(
                format!("use of {}", pin_list(cx, &w.precise)),
                w.role.name(),
                w.role_source.clone(),
            )
            .input("watts", w.watts)
            .input("rated power", w.rated.0);
    }
    f.message(format!(
        "in the resistor array {}, {}",
        b.part(part).designator,
        faults.join("; ")
    ))
    .fix("a resistor of its own for the element at the high voltage or with the power")
    .build()
}

inventory::submit!(Registered(&Pas27));

#[cfg(test)]
mod tests {
    #[test]
    fn elements_that_should_not_be_neighbours() {
        // RN1 has a pull-up to +3V3 beside the top resistor of a divider from +60V, RN2 a bleeder of 25 mW beside a
        // feedback divider, RN6 two bleeders turned against each other, RN8 the ground end of a bleeder beside +60V_B
        // with the pins of each element in a row. Right: RN3 with pull-ups to +3V3 and +5V, RN4 with a feedback divider
        // and a pull-up, RN5 with four like bleeders, RN7 with the ends at 60 V beside each other
        let found = crate::testing::fingerprints(&super::Pas27, "pas-27_array_neighbours");
        assert_eq!(
            found,
            [
                "PAS-27:part RN1",
                "PAS-27:part RN2",
                "PAS-27:part RN6",
                "PAS-27:part RN8"
            ],
            "{found:?}"
        );
    }
}
