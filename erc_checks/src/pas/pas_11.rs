//! `PAS-11` Class 3 dielectric (Y5V, Z5U) where capacitance matters

use super::pas_1::wrong_dielectrics;
use super::pas_6::setting_parts;
use super::pas_7::signal_parts;
use super::pas_8::quiet_parts;
use super::pas_10::forgetting_parts;
use super::pas_12::snubber_parts;
use super::pasdiel::{Unfit, finding, listed, unfit};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::passive_role::{Assignment, PassiveRole};
use erc_analysis::passive_tech::PassiveKind;
use erc_analysis::pins::named_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::{Figure, RequiredKind};
use erc_model::passive::DielectricClass;
use erc_model::{PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pas11;

static META: CheckMeta = CheckMeta {
    id: "PAS-11",
    category: "PAS",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::PassiveRoles,
        Need::PassiveTech,
    ],
    overlaps: &["RATE-16"],
    params: &[],
};

impl Check for Pas11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The class 3 ceramics that are more than bulk capacitance, one finding for each value and dielectric. A place that
    /// `PAS-1`, `PAS-6`, `PAS-7`, `PAS-8`, `PAS-10`, `PAS-12` or `CLK-2` judges is left to that check.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut elsewhere: BTreeSet<PartId> = setting_parts(cx);
        elsewhere.extend(signal_parts(cx));
        elsewhere.extend(quiet_parts(cx));
        elsewhere.extend(forgetting_parts(cx));
        elsewhere.extend(snubber_parts(cx));
        elsewhere.extend(wrong_dielectrics(cx));
        let mut kinds: BTreeMap<(String, String), Vec<Unfit>> = BTreeMap::new();
        let capacitors = cx
            .passive_tech()
            .iter()
            .filter(|(_, p)| p.kind == PassiveKind::Capacitor)
            .map(|(part, _)| part);
        for part in capacitors.filter(|p| !elsewhere.contains(p) && counts(cx, *p)) {
            let class3 = unfit(cx, part, |b| b.class() == Some(DielectricClass::Class3));
            if let Some(class3) = class3 {
                let value = cx.values().get(part).text.clone();
                kinds
                    .entry((value, class3.what.clone()))
                    .or_default()
                    .push(class3);
            }
        }
        kinds.values().map(|unfit| report(cx, unfit)).collect()
    }
}

/// Whether anything relies on the capacitance: a role besides that of bulk capacitance
fn counts(cx: &Ctx, part: PartId) -> bool {
    let roles = cx.passive_roles().get(part);
    let role = |r: PassiveRole| roles.iter().any(|f| f.value.role == r);
    !role(PassiveRole::CrystalLoad)
        && roles.iter().any(|f| {
            !matches!(
                f.value.role,
                PassiveRole::Bulk | PassiveRole::InputBulk | PassiveRole::GroundLink
            )
        })
}

fn report(cx: &Ctx, unfit: &[Unfit]) -> Finding {
    let b = cx.board();
    let least = unfit.iter().find_map(|u| {
        cx.passive_roles()
            .get(u.part)
            .iter()
            .find_map(|f| Some((u.part, minimum(cx, &f.value)?)))
    });
    let loses = if unfit.len() == 1 { "loses" } else { "lose" };
    let general = format!(
        "{} {loses} more than half of the capacitance over temperature, and more with voltage and age",
        listed(cx, unfit)
    );
    let f = finding(cx, &META, unfit).fix(
        "an X5R or X7R ceramic, of a higher rated voltage or a larger case if the value needs it",
    );
    let Some((capacitor, (chip, figure, farads))) = least else {
        return f.message(general).build();
    };
    let chip_name = &b.part(chip).designator;
    let farads = format_si(farads, Unit::Farad);
    let Some(entry) = cx.part_data().get(chip) else {
        return f.message(general).build();
    };
    f.message(format!(
        "{general}; {chip_name} needs at least {farads} where {} is",
        b.part(capacitor).designator
    ))
    .related_parts([chip])
    .fact(
        format!("{chip_name} least capacitance"),
        format!("{farads} ({})", figure.doc),
        Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        },
    )
    .input("least", farads)
    .severity(Severity::Warning)
    .build()
}

/// The least capacitance the datasheet of the part a capacitor serves asks for in that place, F
fn minimum<'c>(cx: &'c Ctx, a: &Assignment) -> Option<(PartId, &'c Figure, f64)> {
    let chip = a.part?;
    let data = &cx.part_data().get(chip)?.data;
    let keys: &[&str] = match a.role {
        PassiveRole::OutputCap => &["output_cap", "output_cap_effective"],
        PassiveRole::InputCap => &["input_cap_effective"],
        _ => &[],
    };
    let of_converter = keys.iter().find_map(|key| {
        let figure = data.figures.get(*key)?;
        Some((figure, figure.min?))
    });
    let at_pin = || {
        data.required
            .iter()
            .filter(|r| r.kind == RequiredKind::Capacitor && !r.optional)
            .filter(|r| {
                named_pins(cx.view(), chip, &r.pins)
                    .iter()
                    .any(|p| a.serves.contains(p))
            })
            .find_map(|r| {
                let figure = r.value.as_ref()?;
                Some((figure, figure.min?))
            })
    };
    let (figure, farads) = of_converter.or_else(at_pin)?;
    Some((chip, figure, farads))
}

inventory::submit!(Registered(&Pas11));

#[cfg(test)]
mod tests {
    use crate::Severity;
    use crate::testing::{report_with, with_project};

    #[test]
    fn class_3() {
        // C1: the output of a regulator that needs 1 µF; C3 and C4: decoupling. Right: C2 (X7R), C5 (bulk)
        let case = "pas-11_class_3_capacitors";
        let mut found: Vec<_> = report_with(&super::Pas11, case, &with_project(case))
            .findings
            .iter()
            .map(|f| (f.fingerprint_names().to_owned(), f.severity))
            .collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            found,
            [
                ("PAS-11:part C1".to_owned(), Severity::Warning),
                ("PAS-11:part C3|part C4".to_owned(), Severity::Suggestion)
            ]
        );
    }
}
