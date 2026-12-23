//! `PAS-5` Resistors above about 1 MΩ in a precision divider or bias network

use super::pasres_net::{Purpose, networks};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::passive_role::PassiveRole;
use erc_analysis::value::format_si;
use erc_model::{PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pas5;

static META: CheckMeta = CheckMeta {
    id: "PAS-5",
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
        Need::PassiveRoles,
    ],
    overlaps: &["ANA-5", "IO-17"],
    params: &[Param {
        name: "ohms_max",
        default: 1e6,
        unit: "Ω",
        doc: "the largest resistor of a network whose accuracy counts",
        choices: &[],
    }],
};

/// Resistors that set the voltage at some pins
struct Suspect {
    /// `feedback divider`
    what: &'static str,
    resistors: BTreeSet<PartId>,
    /// What says that they do, when that is assumed
    assumed: Option<Provenance>,
}

impl Check for Pas5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The feedback, reference and ADC input dividers, the gain networks an ADC reads and the dividers in front of an
    /// op-amp: a finding for each with a resistor above the limit, except where the part's own datasheet gives one so
    /// large, and at a reference pin that `ANA-5` judges
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut found: BTreeMap<Vec<PinId>, Suspect> = BTreeMap::new();
        for network in networks(cx) {
            let own = match network.role {
                Purpose::Shunt | Purpose::Setting => continue,
                Purpose::Feedback => recommended(cx, network.reader),
                Purpose::Reference => has_reference_limit(cx, network.reader),
                Purpose::AdcInput | Purpose::Gain => false,
            };
            if !own {
                found.entry(network.pins).or_insert(Suspect {
                    what: network.role.name(false),
                    resistors: network.resistors.into_iter().collect(),
                    assumed: network.assumed,
                });
            }
        }
        for (part, fact) in cx.passive_roles().with_role(PassiveRole::Divider) {
            let pins = &fact.value.serves;
            let op_amp = |p: &PinId| cx.classes().get(cx.board().pin(*p).part) == PartClass::Opamp;
            if pins.is_empty() || !pins.iter().all(op_amp) {
                continue;
            }
            found
                .entry(pins.clone())
                .or_insert_with(|| Suspect {
                    what: "divider",
                    resistors: BTreeSet::new(),
                    assumed: fact.source.is_estimate().then(|| fact.source.clone()),
                })
                .resistors
                .insert(part);
        }
        found
            .iter()
            .filter_map(|(pins, suspect)| judge(cx, pins, suspect))
            .collect()
    }
}

/// Whether the regulator's datasheet recommends feedback resistors above the limit itself
fn recommended(cx: &Ctx, part: PartId) -> bool {
    let limit = cx.param(&META, "ohms_max");
    cx.part_data().get(part).is_some_and(|entry| {
        ["feedback_top", "feedback_bottom"]
            .iter()
            .filter_map(|key| entry.data.figures.get(*key))
            .any(|f| {
                [f.min, f.typ, f.max]
                    .into_iter()
                    .flatten()
                    .any(|r| r > limit)
            })
    })
}

/// Whether the part data has what `ANA-5` judges the source of a reference pin by
fn has_reference_limit(cx: &Ctx, part: PartId) -> bool {
    cx.part_data().get(part).is_some_and(|entry| {
        ["ref_source_ohms", "ref_ohms"]
            .iter()
            .any(|key| entry.data.figures.contains_key(*key))
    })
}

fn judge(cx: &Ctx, pins: &[PinId], suspect: &Suspect) -> Option<Finding> {
    let limit = cx.param(&META, "ohms_max");
    let b = cx.board();
    let large: Vec<(PartId, f64)> = suspect
        .resistors
        .iter()
        .filter_map(|r| Some((*r, cx.values().get(*r).value?)))
        .filter(|(_, ohms)| *ohms > limit)
        .collect();
    let most = large.iter().map(|(_, ohms)| *ohms).reduce(f64::max)?;
    let parts = || large.iter().map(|(part, _)| *part);
    let mut f = cx
        .finding(&META)
        .parts(parts())
        .pins(pins.iter().copied())
        .message(format!(
            "{} in the {} at {} {} {}: moisture and flux residue on the board and the input current of the pin shift the voltage there",
            designators(cx, parts()),
            suspect.what,
            pin_list(cx, pins),
            if large.len() == 1 { "is" } else { "are up to" },
            format_si(most, Unit::Ohm),
        ));
    for (part, ohms) in &large {
        let who = &b.part(*part).designator;
        f = f.input(format!("{who}.ohms"), ohms);
        if let Some(source) = &cx.values().get(*part).source {
            f = f.fact(who.as_str(), format_si(*ohms, Unit::Ohm), source.clone());
        }
    }
    if let Some(source) = &suspect.assumed {
        f = f.fact("role", suspect.what, source.clone());
    }
    Some(
        f.fix("smaller resistors, switched off between readings where their current was the reason; else a buffer, a guard ring and a coated board")
            .build(),
    )
}

inventory::submit!(Registered(&Pas5));

#[cfg(test)]
mod tests {
    #[test]
    fn megohm_dividers() {
        // 10 MΩ over 1 MΩ into an op-amp (U1) and 2.2 MΩ in a feedback divider (U2). Right: 1 MΩ over 100 kΩ into an
        // op-amp (U3), and a 10 MΩ pull-down at a gate (Q1)
        let found = crate::testing::fingerprints(&super::Pas5, "pas-5_megohm_dividers");
        assert_eq!(
            found,
            ["PAS-5:part R1|pin U1.3", "PAS-5:part R3|pin U2.5"],
            "{found:?}"
        );
    }
}
