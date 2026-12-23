//! `PAS-1` Passive on a pin does not meet the selection its datasheet states, where no more specific check covers the
//! parameter

use crate::meta::*;
use crate::required::{Case, selections};
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::calc::leakage::worst;
use erc_analysis::passive_tech::Stated;
use erc_analysis::pins::PinUse;
use erc_model::part_data::Selection;
use erc_model::passive::{ParamKind, PassiveParam};
use erc_model::{PartId, Provenance};
use std::collections::BTreeSet;

pub struct Pas1;

static META: CheckMeta = CheckMeta {
    id: "PAS-1",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
        Need::PassiveTech,
    ],
    overlaps: &["DEC-5", "RAIL-8"],
    params: &[],
};

/// A passive that does not meet a selection
struct Miss<'c> {
    part: PartId,
    selection: &'c Selection,
    /// What it is instead (`Y5V`, `0.5 Ω`)
    has: String,
    /// The field of the order code, where the part has several
    mpn: Option<String>,
    source: Provenance,
}

impl Check for Pas1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The pins whose datasheet says what kind of part they take: a finding where every part fitted there is known to
    /// be of another kind. One of the right kind beside others is enough.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        selections(cx)
            .iter()
            .filter_map(|(case, parts)| {
                let misses = misses(cx, case, parts);
                (!misses.is_empty()).then(|| finding(cx, case, &misses))
            })
            .collect()
    }
}

/// The capacitors whose dielectric this check reports, which `PAS-11` leaves to it
pub(super) fn wrong_dielectrics(cx: &Ctx) -> BTreeSet<PartId> {
    selections(cx)
        .iter()
        .flat_map(|(case, parts)| misses(cx, case, parts))
        .filter(|miss| miss.selection.param == PassiveParam::Dielectric)
        .map(|miss| miss.part)
        .collect()
}

/// How the parts at a pin fail its selections, for each selection that none of them meets
fn misses<'c>(cx: &Ctx, case: &Case<'c>, parts: &[PartId]) -> Vec<Miss<'c>> {
    case.required
        .select
        .iter()
        .filter(|s| !judged_elsewhere(cx, case, s, parts))
        .filter_map(|s| {
            parts
                .iter()
                .map(|part| miss(cx, *part, s))
                .collect::<Option<Vec<Miss>>>()
        })
        .flatten()
        .collect()
}

/// Whether another check judges this parameter: leakage (`PAS-2`, `PAS-3`), a temperature coefficient (`PAS-22`), the
/// series resistance at a regulator's output (`RAIL-8`), what only a vibrating or audible board asks for (`PAS-8`)
fn judged_elsewhere(cx: &Ctx, case: &Case, selection: &Selection, parts: &[PartId]) -> bool {
    match selection.param {
        _ if selection.intent.is_some() => true,
        PassiveParam::Leakage | PassiveParam::Tcr => true,
        PassiveParam::Esr => {
            cx.classes().get(case.part).is_regulator()
                && case
                    .pins
                    .iter()
                    .any(|p| cx.pins().what(*p) == Some(PinUse::PowerOutput))
        }
        // The technology at a pin with a small current is asked for because of the leakage
        PassiveParam::Technology => {
            let small_current = super::pas_leak::nodes(cx)
                .iter()
                .any(|node| case.pins.iter().any(|p| node.pins.contains(p)));
            let leakage_known = |part: &PartId| {
                cx.passive_tech()
                    .get(*part)
                    .is_some_and(|passive| worst(passive, None, 1.0, 25.0).is_some())
            };
            small_current && parts.iter().any(leakage_known)
        }
        _ => false,
    }
}

/// How a part fails the selection, with the first of its order codes that does; `None` when all meet it or nothing
/// tells
fn miss<'c>(cx: &Ctx, part: PartId, selection: &'c Selection) -> Option<Miss<'c>> {
    let passive = cx.passive_tech().get(part)?;
    let nominal = passive.number(passive.kind.main_value());
    let stated = passive
        .each(selection.param)
        .into_iter()
        .flatten()
        .find(|s| selection.met_by(s.value(), nominal) == Some(false))?;
    Some(Miss {
        part,
        selection,
        has: shown(stated),
        mpn: stated.mpn.clone().filter(|_| passive.mpns.len() > 1),
        source: stated.fact.source.clone(),
    })
}

/// `Y5V`, `aluminium electrolytic`, `0.5 Ω`
fn shown(stated: &Stated) -> String {
    if let Some(technology) = stated.technology() {
        return technology.describe().to_owned();
    }
    match stated.param.kind() {
        ParamKind::Number(unit) if !unit.is_empty() => format!("{} {unit}", stated.value()),
        _ => stated.value().to_string(),
    }
}

fn finding(cx: &Ctx, case: &Case, misses: &[Miss]) -> Finding {
    let b = cx.board();
    let pin = case.pin_text(cx);
    let mut f = case.finding(cx, &META);
    let mut said: Vec<String> = Vec::new();
    for miss in misses {
        let who = &b.part(miss.part).designator;
        let code = miss
            .mpn
            .as_ref()
            .map_or_else(String::new, |mpn| format!(" ({mpn})"));
        let param = miss.selection.param.name().replace('_', " ");
        f = f
            .part(miss.part)
            .fact(
                format!("{who} {param}{code}"),
                &miss.has,
                miss.source.clone(),
            )
            .input(format!("{who}.{param}"), &miss.has);
        let asked = format!(
            "{param} {}; the datasheet says \"{}\" ({})",
            miss.selection.wanted(),
            miss.selection.says,
            miss.selection.doc
        );
        if !said.contains(&asked) {
            said.push(asked);
        }
    }
    let first = &misses[0];
    let have: Vec<&str> = {
        let mut have: Vec<&str> = misses.iter().map(|m| m.has.as_str()).collect();
        have.dedup();
        have
    };
    let f = f.message(format!(
        "{} at {pin}: {}, where the pin takes {}",
        designators(cx, misses.iter().map(|m| m.part)),
        have.join(", "),
        said.join("; "),
    ));
    let only_recommended = misses.iter().all(|m| m.selection.prefer);
    let f = if only_recommended {
        f.severity(Severity::Suggestion)
    } else {
        f
    };
    f.fix(format!(
        "a part with {} {}, or a waiver that says why the datasheet's condition does not hold here",
        first.selection.param.name().replace('_', " "),
        first.selection.wanted()
    ))
    .build()
}

inventory::submit!(Registered(&Pas1));

#[cfg(test)]
mod tests {
    #[test]
    fn kinds_the_datasheets_ask_for() {
        // U1's output has a Y5V capacitor alone, U4's bootstrap capacitor is Y5V, and the second order code of C7 at
        // U6 is Y5V. Right: X7R at U2, an X7R beside a Y5V one at U3, and U5's capacitor says nothing of its kind
        let found = crate::testing::fingerprints(&super::Pas1, "pas-1_datasheet_kind");
        assert_eq!(
            found,
            [
                "PAS-1:part C1|pin U1.1",
                "PAS-1:part C5|pin U4.1",
                "PAS-1:part C7|pin U6.1",
            ],
            "{found:?}"
        );
    }
}
