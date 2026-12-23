//! `PAS-41` Precision passives where the circuit does not need them

use super::pasres_grade::{Budget, ambient, budget, grade_required, grades, percent};
use super::pasres_net::{Network, Purpose, networks};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::calc::drift;
use erc_analysis::passive_role::{Assignment, PassiveRole};
use erc_analysis::passive_tech::PassiveKind;
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::{Fact, PartId, PinId, Subject, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pas41;

static META: CheckMeta = CheckMeta {
    id: "PAS-41",
    category: "PAS",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PassiveRoles,
        Need::PassiveTech,
    ],
    overlaps: &["BOM-19"],
    params: &[
        Param {
            name: "precision_tolerance",
            default: 0.1,
            unit: "%",
            doc: "a resistor of this tolerance or a tighter one is a precision part",
            choices: &[],
        },
        Param {
            name: "general_tolerance",
            default: 1.0,
            unit: "%",
            doc: "the tolerance of a general-grade resistor",
            choices: &[],
        },
        Param {
            name: "general_tcr",
            default: 100.0,
            unit: "ppm/K",
            doc: "the temperature coefficient of a general-grade resistor",
            choices: &[],
        },
        Param {
            name: "passive_share",
            default: 25.0,
            unit: "%",
            doc: "the share of its own error that the resistors around a part may add",
            choices: &[],
        },
        Param {
            name: "temperature_swing",
            default: 30.0,
            unit: "K",
            doc: "how far the board goes from 25 °C when the project states no ambient temperatures",
            choices: &[],
        },
    ],
};

/// Precision resistors in one place that does not need them
struct Wasted {
    parts: Vec<PartId>,
    /// The part they serve, and its pins
    reader: Option<PartId>,
    pins: Vec<PinId>,
    why: Why,
}

enum Why {
    /// The accuracy of the value changes nothing there
    Idle(PassiveRole),
    /// General-grade resistors stay within what the served part's own error leaves them
    Loose {
        purpose: Purpose,
        /// What general-grade resistors would add, a fraction
        general: f64,
        budget: Budget,
        /// The other resistors of the network
        others: Vec<PartId>,
    },
}

impl Check for Pas41 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Precision resistors in series with an LED or a gate and as pulls of digital pins, and those in a feedback divider
    /// or at a setting pin where general-grade ones would still stay within `passive_share` of the served part's own
    /// error. An order code that a circuit elsewhere on the board uses is left out: one line less in the BOM is a
    /// reason to use it twice.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let precise: BTreeSet<PartId> = cx
            .passive_tech()
            .iter()
            .filter(|(part, p)| p.kind == PassiveKind::Resistor && is_precise(cx, *part))
            .map(|(part, _)| part)
            .collect();
        if precise.is_empty() {
            return Vec::new();
        }
        let mut wasted = idle(cx, &precise);
        wasted.extend(networks(cx).iter().filter_map(|n| loose(cx, n, &precise)));
        let here: BTreeSet<PartId> = wasted.iter().flat_map(|w| w.parts.clone()).collect();
        let elsewhere: BTreeSet<String> = precise
            .difference(&here)
            .flat_map(|p| codes(cx, *p))
            .collect();
        for w in &mut wasted {
            w.parts
                .retain(|p| !codes(cx, *p).iter().any(|c| elsewhere.contains(c)));
        }
        wasted.retain(|w| !w.parts.is_empty());
        wasted.iter().map(|w| finding(cx, w)).collect()
    }
}

/// Whether every order code of a resistor is a precision part
fn is_precise(cx: &Ctx, part: PartId) -> bool {
    let limit = cx.param(&META, "precision_tolerance");
    let grades = grades(cx, part, None);
    !grades.is_empty()
        && grades
            .iter()
            .all(|g| g.tolerance.as_ref().is_some_and(|(pct, _)| *pct <= limit))
}

/// What a buyer knows a resistor by: its order codes, else its value
fn codes(cx: &Ctx, part: PartId) -> Vec<String> {
    let mpns: Vec<String> = cx
        .passive_tech()
        .get(part)
        .into_iter()
        .flat_map(|p| &p.mpns)
        .filter_map(|field| cx.view().field(part, field))
        .map(str::to_uppercase)
        .collect();
    if !mpns.is_empty() {
        return mpns;
    }
    let ohms = cx.values().get(part).value;
    ohms.map(|v| format_si(v, Unit::Ohm)).into_iter().collect()
}

/// The precision resistors in places where the exact value does not matter, those of one order code and place together
fn idle(cx: &Ctx, precise: &BTreeSet<PartId>) -> Vec<Wasted> {
    let mut groups: BTreeMap<(PassiveRole, Vec<String>), Vec<PartId>> = BTreeMap::new();
    let mut pins: BTreeMap<PartId, Vec<PinId>> = BTreeMap::new();
    for part in precise {
        let roles = cx.passive_roles().get(*part);
        let Some(first) = roles.first() else {
            continue;
        };
        if roles.iter().all(|f| is_idle(cx, f)) {
            let key = (first.value.role, codes(cx, *part));
            groups.entry(key).or_default().push(*part);
            pins.insert(*part, first.value.serves.clone());
        }
    }
    groups
        .into_iter()
        .map(|((role, _), parts)| Wasted {
            pins: parts
                .iter()
                .filter_map(|p| pins.get(p))
                .flatten()
                .copied()
                .collect(),
            parts,
            reader: None,
            why: Why::Idle(role),
        })
        .collect()
}

/// Whether a role takes no accuracy: in series with an LED or a gate, or a pull whose pins all read a digital level
fn is_idle(cx: &Ctx, fact: &Fact<Assignment>) -> bool {
    match fact.value.role {
        PassiveRole::LedResistor | PassiveRole::GateResistor => true,
        PassiveRole::Pull => {
            !fact.value.serves.is_empty()
                && fact.value.serves.iter().all(|pin| {
                    matches!(
                        cx.pins().what(*pin),
                        Some(
                            PinUse::OutputEnable { .. }
                                | PinUse::Reset { .. }
                                | PinUse::ChipSelect { .. }
                                | PinUse::WriteProtect { .. }
                                | PinUse::Hold { .. }
                                | PinUse::PowerGood
                                | PinUse::Interrupt
                                | PinUse::Address
                                | PinUse::Direction
                                | PinUse::Data
                        )
                    )
                })
        }
        _ => false,
    }
}

/// The precision resistors of a network that general-grade ones could replace
fn loose(cx: &Ctx, network: &Network, precise: &BTreeSet<PartId>) -> Option<Wasted> {
    let (parts, others): (Vec<PartId>, Vec<PartId>) = network
        .resistors
        .iter()
        .copied()
        .partition(|p| precise.contains(p));
    if parts.is_empty() || grade_required(cx, network) {
        return None;
    }
    let budget = budget(cx, network, cx.param(&META, "passive_share") / 100.0)?;
    let kelvin = drift::swing(ambient(cx, &META, "temperature_swing").0);
    let one = cx.param(&META, "general_tolerance") / 100.0
        + drift::drift(cx.param(&META, "general_tcr"), kelvin, 0.0);
    let general: f64 = network
        .resistors
        .iter()
        .map(|p| network.effect(*p) * one)
        .sum();
    (general <= budget.allowed).then(|| Wasted {
        parts,
        reader: Some(network.reader),
        pins: network.pins.clone(),
        why: Why::Loose {
            purpose: network.role,
            general,
            budget,
            others,
        },
    })
}

fn finding(cx: &Ctx, wasted: &Wasted) -> Finding {
    let b = cx.board();
    let one = wasted.parts.len() == 1;
    let names = designators(cx, wasted.parts.iter().copied());
    let grade = wasted
        .parts
        .first()
        .and_then(|p| grades(cx, *p, None).into_iter().next())
        .map(|g| g.describe())
        .unwrap_or_default();
    let is = if one { "is" } else { "are" };
    let mut f = cx
        .finding(&META)
        .parts(wasted.parts.iter().copied())
        .related_parts(wasted.reader)
        .related_pins(wasted.pins.iter().copied());
    for part in &wasted.parts {
        let first = grades(cx, *part, None).into_iter().next();
        if let Some((pct, source)) = first.and_then(|g| g.tolerance) {
            let name = format!("{} tolerance", b.part(*part).designator);
            f = f.fact(&name, format!("±{pct} %"), source).input(name, pct);
        }
    }
    f = match &wasted.why {
        Why::Idle(role) => {
            let place = match role {
                PassiveRole::LedResistor => "in series with an LED".to_owned(),
                PassiveRole::GateResistor => "in series with a gate or base".to_owned(),
                _ => format!("on {}", pin_list(cx, &wasted.pins)),
            };
            f.message(format!(
                "{names} ({grade}) {is} {place}, where the exact value does not matter: a precision part costs more and has fewer second sources"
            ))
        }
        Why::Loose {
            purpose,
            general,
            budget,
            others,
        } => {
            let reader = wasted
                .reader
                .map(|r| b.part(r).designator.as_str())
                .unwrap_or_default();
            if let [other] = others.as_slice() {
                f = f.covers([Subject::Part(cx.board_id, *other)]);
            }
            let (name, value, source) = budget.fact();
            f.related_parts(others.iter().copied())
                .message(format!(
                    "{names} ({grade}) {is} in the {} of {reader}, whose own {} is only within ±{} %: general-grade resistors would add at most {} %, less than the {} % that leaves them",
                    purpose.name(false),
                    budget.what,
                    percent(budget.own),
                    percent(*general),
                    percent(budget.allowed),
                ))
                .input(&name, &value)
                .fact(name, value, source)
                .fact(
                    "passive_share",
                    format!("{} %", cx.param(&META, "passive_share")),
                    cx.param_source(&META, "passive_share"),
                )
        }
    };
    f.fix(format!(
        "a general-grade part (±{} %), or a note on the sheet that says what needs the precision",
        cx.param(&META, "general_tolerance")
    ))
    .build()
}

inventory::submit!(Registered(&Pas41));

#[cfg(test)]
mod tests {
    #[test]
    fn precision_that_nothing_uses() {
        // At 0.1 %: R1 in series with an LED, R2 at a reset pin, R3 and R4 around a feedback pin within ±4 % and with an
        // output voltage close to it. Right: R5 and R6 with a higher output voltage, R7 of the same order code as
        // R5, R8 in series with an LED at 1 %
        let found = crate::testing::fingerprints(&super::Pas41, "pas-41_wasted_precision");
        assert_eq!(
            found,
            ["PAS-41:part R1", "PAS-41:part R2", "PAS-41:part R3|part R4"],
            "{found:?}"
        );
    }
}
