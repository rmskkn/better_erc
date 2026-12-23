//! `PAS-8` Piezoelectric ceramic on a low-noise, high-impedance node in a product that vibrates

use super::pas_1::wrong_dielectrics;
use super::pasdiel::{Unfit, capacitors, finding, listed, signal_ends, unfit, words};
use crate::meta::*;
use crate::project_file::intent::Environment;
use crate::required::selections;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::passive_role::{Assignment, PassiveRole};
use erc_model::passive::PassiveParam;
use erc_model::{PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pas8;

static META: CheckMeta = CheckMeta {
    id: "PAS-8",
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
        Need::PassiveRoles,
        Need::PassiveTech,
        Need::Project("intent.environment"),
    ],
    overlaps: &[],
    params: &[],
};

/// What a datasheet says of the capacitor at a pin of a part that is shaken
struct Statement {
    says: String,
    source: Provenance,
}

/// The capacitors at the quiet pins of one part
#[derive(Default)]
struct Node {
    capacitors: BTreeSet<PartId>,
    pins: BTreeSet<PinId>,
    datasheet: Option<Statement>,
}

impl Check for Pas8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// On a board that vibrates, the class 2 and 3 ceramics at the quiet pins of a regulator or a reference, one
    /// finding for each part they serve. What `PAS-1` reports for its dielectric already is left to it.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let stated = wrong_dielectrics(cx);
        nodes(cx)
            .values()
            .filter_map(|node| {
                let unfit: Vec<Unfit> = node
                    .capacitors
                    .iter()
                    .filter(|part| !stated.contains(part))
                    .filter_map(|part| unfit(cx, *part, |b| b.is_ferroelectric()))
                    .collect();
                (!unfit.is_empty()).then(|| report(cx, node, &unfit))
            })
            .collect()
    }
}

fn report(cx: &Ctx, node: &Node, unfit: &[Unfit]) -> Finding {
    let pins: Vec<PinId> = node.pins.iter().copied().collect();
    let is = if unfit.len() == 1 { "is" } else { "are" };
    let mut f = finding(cx, &META, unfit)
        .related_pins(pins.iter().copied())
        .message(format!(
            "{} {is} at {}, a quiet node of high impedance, on a board that vibrates: such a ceramic is piezoelectric and turns vibration into noise there",
            listed(cx, unfit),
            pin_list(cx, &pins),
        ))
        .fix("a film capacitor, C0G (NP0) where the value allows it, or a tantalum capacitor whose leakage the pin tolerates");
    if let Some(statement) = &node.datasheet {
        f = f.fact("datasheet", &statement.says, statement.source.clone());
    }
    f.build()
}

/// The quiet nodes of a board that vibrates, by the part they belong to; none on another board
fn nodes(cx: &Ctx) -> BTreeMap<PartId, Node> {
    let mut nodes: BTreeMap<PartId, Node> = BTreeMap::new();
    if !cx.config().intent.is_in(Environment::Vibration) {
        return nodes;
    }
    for edge in capacitors(cx) {
        let own_net = !signal_ends(cx, edge).is_empty();
        let assignments = cx.passive_roles().get(edge.part).iter().map(|f| &f.value);
        for a in assignments.filter(|a| a.pins == edge.pins && is_quiet(cx, a, own_net)) {
            if let Some(part) = a.part {
                let node = nodes.entry(part).or_default();
                node.capacitors.insert(edge.part);
                node.pins.extend(&a.serves);
            }
        }
    }
    for (case, parts) in selections(cx) {
        let stated = case.required.select.iter().find(|s| {
            s.param == PassiveParam::Dielectric
                && s.intent.as_deref() == Some(Environment::Vibration.name())
        });
        let (Some(selection), Some(entry)) = (stated, cx.part_data().get(case.part)) else {
            continue;
        };
        let node = nodes.entry(case.part).or_default();
        node.capacitors.extend(parts);
        node.pins.extend(&case.pins);
        node.datasheet = Some(Statement {
            says: format!("{} ({})", selection.says, selection.doc),
            source: Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            },
        });
    }
    nodes
}

/// Whether a capacitor sits where microvolts matter and nothing holds the node: at a noise reduction or bypass pin, at
/// the set pin of a regulator with a current source, or at a reference pin on a net of its own
fn is_quiet(cx: &Ctx, a: &Assignment, own_net: bool) -> bool {
    match a.role {
        PassiveRole::NoiseFilter => true,
        PassiveRole::RefDecoupling => own_net,
        PassiveRole::SetBypass => a.serves.iter().any(|p| {
            let pin = cx.board().pin(*p);
            cx.classes().get(pin.part).is_regulator() && words(&pin.name).iter().any(|w| w == "SET")
        }),
        _ => false,
    }
}

/// The capacitors at quiet nodes of a board that vibrates, whatever they are made of
pub(super) fn quiet_parts(cx: &Ctx) -> BTreeSet<PartId> {
    nodes(cx).into_values().flat_map(|n| n.capacitors).collect()
}

inventory::submit!(Registered(&Pas8));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints_with, with_project};

    #[test]
    fn quiet_nodes() {
        // C1: X7R at the SET pin of a low noise regulator; C3: X7R at a noise reduction pin. Right: C2 and C4 (C0G)
        let case = "pas-8_vibration";
        let mut opts = with_project(case);
        let found = fingerprints_with(&super::Pas8, case, &opts);
        assert_eq!(found, ["PAS-8:part C1", "PAS-8:part C3"], "{found:?}");
        // A board that stays still
        opts.config.intent.environment = Some(std::collections::BTreeSet::new());
        let found = fingerprints_with(&super::Pas8, case, &opts);
        assert!(found.is_empty(), "{found:?}");
    }
}
