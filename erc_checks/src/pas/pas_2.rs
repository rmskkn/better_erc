//! `PAS-2` Capacitor leakage on a current-set or reference pin shifts the output beyond its budget

use super::pas_leak::{Leaking, Node, capacitors, nodes};
use crate::losses::{about, assumed};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::pins::{PinUse, named_pins};
use erc_model::part_data::Selection;
use erc_model::passive::PassiveParam;
use erc_model::{PartId, Provenance, Unit};

pub struct Pas2;

static META: CheckMeta = CheckMeta {
    id: "PAS-2",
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
    overlaps: &[],
    params: &[Param {
        name: "passive_share",
        default: 0.25,
        unit: "",
        doc: "the share of the error of the pin's own current that a capacitor's leakage may add",
        choices: &[],
    }],
};

/// The leakage a pin allows
struct Budget {
    amps: f64,
    /// Where it comes from, for the end of the message
    name: &'static str,
    source: Provenance,
}

impl Check for Pas2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The pins that set a voltage with a current of their own: what the capacitors there may leak at the pin's voltage
    /// and the hottest ambient, against a share of the error of that current. A kind of capacitor that the datasheet
    /// itself names for the pin passes.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        nodes(cx)
            .iter()
            .filter(|node| node.ramp_end.is_none() && !is_ramp(cx, node) && !node.is_driven(cx))
            .filter_map(|node| judge(cx, node))
            .collect()
    }
}

fn is_ramp(cx: &Ctx, node: &Node) -> bool {
    node.pins
        .iter()
        .any(|p| cx.pins().what(*p) == Some(PinUse::SoftStart))
}

/// The selections of the parts' datasheets for the capacitor at the node
fn selections<'c>(cx: &'c Ctx<'_>, node: &Node) -> Vec<&'c Selection> {
    node.currents
        .keys()
        .filter_map(|part| Some((*part, cx.part_data().get(*part)?)))
        .flat_map(|(part, entry)| {
            entry.data.required.iter().filter(move |r| {
                named_pins(cx.view(), part, &r.pins)
                    .iter()
                    .any(|p| node.pins.contains(p))
            })
        })
        .flat_map(|required| &required.select)
        .collect()
}

/// Whether the datasheet names the technology of this capacitor for the pin
fn is_asked_for(cx: &Ctx, selections: &[&Selection], part: PartId) -> bool {
    let Some(passive) = cx.passive_tech().get(part) else {
        return false;
    };
    let each = passive.each(PassiveParam::Technology);
    selections
        .iter()
        .filter(|s| s.param == PassiveParam::Technology)
        .any(|s| {
            each.iter()
                .all(|stated| stated.is_some_and(|t| s.met_by(t.value(), None) == Some(true)))
        })
}

fn budget(cx: &Ctx, node: &Node, selections: &[&Selection], amps: f64) -> Option<Budget> {
    let stated = selections
        .iter()
        .filter(|s| s.param == PassiveParam::Leakage)
        .find_map(|s| Some((s.max?, s)));
    if let Some((amps, selection)) = stated {
        return Some(Budget {
            amps,
            name: "the datasheet allows",
            source: Provenance::Datasheet {
                doc: selection.doc.clone(),
            },
        });
    }
    let error = node
        .currents
        .values()
        .filter_map(|f| Some((f.max? - f.min?) / (f.max? + f.min?)))
        .reduce(f64::min)?;
    Some(Budget {
        amps: amps * error * cx.param(&META, "passive_share"),
        name: "is left beside the error of that current",
        source: assumed(cx, &META, "passive_share"),
    })
}

fn judge(cx: &Ctx, node: &Node) -> Option<Finding> {
    let amps = node.amps()?;
    let volts = node
        .ohms_to_ground(cx)
        .map(|ohms| ohms * amps)
        .or_else(|| node.nets.iter().find_map(|n| cx.power_tree().volts(*n)))?;
    let selections = selections(cx, node);
    let mut fitted = capacitors(cx, &node.nets);
    fitted.retain(|part, _| !is_asked_for(cx, &selections, *part));
    let leaking = Leaking::of(cx, &fitted, volts)?;
    let budget = budget(cx, node, &selections, amps)?;
    if leaking.amps <= budget.amps {
        return None;
    }
    let f = leaking.finding(cx, &META).pins(node.pins.iter().copied());
    Some(
        node.with_currents(cx, f)
            .message(format!(
                "{}: {:.1} % of the {} that set the voltage there, so it falls by as much. No more than {} {}",
                leaking.text(cx, &pin_list(cx, &node.pins)),
                leaking.amps / amps * 100.0,
                about(amps, Unit::Ampere),
                about(budget.amps, Unit::Ampere),
                budget.name,
            ))
            .fact("allowed leakage", about(budget.amps, Unit::Ampere), budget.source)
            .input("allowed leakage", about(budget.amps, Unit::Ampere))
            .fix("a ceramic (class 1 where the value allows, else X7R) or a film capacitor; where the board vibrates, a film capacitor or a tantalum one whose specified leakage fits")
            .build(),
    )
}

inventory::submit!(Registered(&Pas2));

#[cfg(test)]
mod tests {
    #[test]
    fn set_pins() {
        // At 85 °C: a polymer tantalum on an LT3045 (U1), a manganese dioxide one on an LT3080 (U3). Right: an X7R on
        // an LT3045 (U2), an X7R on an LT3080 (U4), and a SET pin that a connector drives (U5)
        let found = crate::testing::fingerprints(&super::Pas2, "pas-2_set_pin_leakage");
        assert_eq!(
            found,
            ["PAS-2:part C1|pin U1.7", "PAS-2:part C3|pin U3.4"],
            "{found:?}"
        );
    }
}
