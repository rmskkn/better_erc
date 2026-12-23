//! `PAS-13` Switching regulator output capacitor technology not what its compensation assumes

use super::paspower_circuit::{OutputCaps, joined, switches};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::power_tree::Converter;
use erc_analysis::value::format_si;
use erc_model::part_data::Selection;
use erc_model::passive::{PassiveParam, Technology};
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pas13;

static META: CheckMeta = CheckMeta {
    id: "PAS-13",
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
    overlaps: &["RAIL-8"],
    params: &[Param {
        name: "max_series",
        default: 10.0,
        unit: "Ω",
        doc: "the largest resistor between the output and a capacitor that still belongs to the output",
        choices: &[],
    }],
};

impl Check for Pas13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each switching converter whose part data says what its output capacitors have to be: a finding when none of
    /// them is of that kind
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power_tree()
            .converters
            .iter()
            .filter(|c| switches(c))
            .filter_map(|c| {
                let output = c.output?;
                let caps = output_caps(cx, c, output)?;
                let data = &cx.part_data().get(c.part)?.data;
                data.output_select
                    .iter()
                    .filter(|s| s.param == PassiveParam::Technology)
                    .find_map(|s| {
                        let refused = refused(cx, &caps, s)?;
                        Some(finding(cx, c, output, s, &refused))
                    })
            })
            .collect()
    }
}

/// The capacitors at the output. `None` without one, with one behind a resistor, which gives a ceramic the series
/// resistance of an electrolytic, and with a second inductor in the output, which hides those behind it.
fn output_caps(cx: &Ctx, c: &Converter, output: NetId) -> Option<BTreeSet<PartId>> {
    let max_series = cx.param(&META, "max_series");
    let caps = OutputCaps::of(cx, output, max_series)?;
    let another_stage = joined(cx, output, max_series, true).iter().any(|net| {
        cx.conduction()
            .edges_at(*net)
            .any(|e| e.element == Element::Inductor && Some(e.far(*net)) != c.switch_node)
    });
    if !caps.damped.is_empty() || another_stage {
        return None;
    }
    let caps: BTreeSet<PartId> = caps.all().collect();
    (!caps.is_empty()).then_some(caps)
}

/// The capacitors by the technology that the selection refuses; `None` when one of them meets it, or the
/// technology of one is not known
fn refused(
    cx: &Ctx,
    caps: &BTreeSet<PartId>,
    selection: &Selection,
) -> Option<BTreeMap<PartId, Refused>> {
    caps.iter()
        .map(|cap| {
            let each = cx.passive_tech().get(*cap)?.each(PassiveParam::Technology);
            let mut found = None;
            for stated in each {
                let stated = stated?;
                if !selection.met_by(stated.value(), None)? {
                    found = found.or(Some(Refused {
                        technology: stated.technology()?,
                        source: stated.fact.source.clone(),
                    }));
                }
            }
            Some((*cap, found?))
        })
        .collect()
}

/// What a capacitor is instead
struct Refused {
    technology: Technology,
    source: Provenance,
}

fn finding(
    cx: &Ctx,
    c: &Converter,
    output: NetId,
    selection: &Selection,
    refused: &BTreeMap<PartId, Refused>,
) -> Finding {
    let b = cx.board();
    let who = &b.part(c.part).designator;
    let kinds: BTreeSet<&str> = refused.values().map(|r| r.technology.describe()).collect();
    let kinds: Vec<&str> = kinds.into_iter().collect();
    let mut f = cx
        .finding(&META)
        .part(c.part)
        .net(output)
        .related_parts(refused.keys().copied())
        .message(format!(
            "the loop of {who} is made for {} capacitors at its output, and {} has only {} ones ({})",
            selection.wanted(),
            b.net(output).name,
            and_list(&kinds),
            designators(cx, refused.keys().copied()),
        ))
        .fact(
            format!("{who} output capacitor"),
            &selection.says,
            Provenance::Datasheet {
                doc: selection.doc.clone(),
            },
        );
    for (cap, refused) in refused {
        let name = &b.part(*cap).designator;
        let farads = cx.values().get(*cap).value;
        f = f
            .fact(
                name.as_str(),
                match farads {
                    Some(farads) => format!(
                        "{}, {}",
                        format_si(farads, Unit::Farad),
                        refused.technology.describe()
                    ),
                    None => refused.technology.describe().to_owned(),
                },
                refused.source.clone(),
            )
            .input(name.as_str(), refused.technology.name());
    }
    f.fix("an output capacitor of the kind the datasheet asks for (ceramic ones may stay beside it), or a compensation worked out for the fitted ones")
        .build()
}

inventory::submit!(Registered(&Pas13));

#[cfg(test)]
mod tests {
    #[test]
    fn output_capacitor_kinds() {
        // U1 needs an electrolytic or tantalum capacitor and has two ceramic ones. Right: U2 (an electrolytic beside
        // a ceramic), U3 (a tantalum), U4 (a ceramic behind 0.1 Ω), U5 (nothing says what the capacitor is), U6 (no
        // kind in the part data)
        let found = crate::testing::fingerprints(&super::Pas13, "pas-13_output_capacitors");
        assert_eq!(found, ["PAS-13:net +5V_A|part U1"], "{found:?}");
    }
}
