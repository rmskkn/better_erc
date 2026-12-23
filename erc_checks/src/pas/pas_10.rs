//! `PAS-10` Dielectric absorption where a capacitor must forget its past voltage

use super::pasdiel::{Body, capacitors, finding, listed, signal_ends, unfit};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::passive_role::{Assignment, PassiveRole};
use erc_model::passive::Technology;
use erc_model::{NetId, PartId};
use std::collections::BTreeSet;

pub struct Pas10;

static META: CheckMeta = CheckMeta {
    id: "PAS-10",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::PassiveRoles,
        Need::PassiveTech,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Pas10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The hold capacitor of a sampled voltage, a peak detector's capacitor and that of an integrator with a switch
    /// across it, when one of its order codes is of a kind that keeps part of its charge
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        forgetting(cx)
            .into_iter()
            .filter_map(|(edge, assignment)| judge(cx, edge, assignment))
            .collect()
    }
}

fn judge(cx: &Ctx, edge: &Edge, assignment: &Assignment) -> Option<Finding> {
    let unfit = [unfit(cx, edge.part, remembers)?];
    let pins = &assignment.serves;
    let does = match assignment.role {
        PassiveRole::Hold => "holds the sample for",
        PassiveRole::PeakDetector => "holds the peak for",
        _ => "is the capacitor of the integrator that a switch resets, at",
    };
    Some(
        finding(cx, &META, &unfit)
            .related_pins(pins.iter().copied())
            .message(format!(
                "{} {does} {}: such a dielectric gives back part of its last charge after it was discharged",
                listed(cx, &unfit),
                pin_list(cx, pins),
            ))
            .input("role", assignment.role.name())
            .fix("a polypropylene film capacitor, or C0G (NP0) for a small value")
            .build(),
    )
}

/// Whether a capacitor of this kind keeps a charge that matters: ceramics of class 2 and 3, tantalum and aluminium
/// capacitors, polyester film
fn remembers(body: &Body) -> bool {
    body.is_ferroelectric()
        || body
            .technology
            .is_some_and(|t| t.is_polarized() || t == Technology::FilmPet)
}

/// The capacitors that have to forget their last voltage, whatever they are made of. A capacitor that keeps a supply
/// up serves no pin and is none of them.
fn forgetting<'c>(cx: &'c Ctx) -> Vec<(&'c Edge, &'c Assignment)> {
    capacitors(cx)
        .filter_map(|edge| {
            let assignment = cx
                .passive_roles()
                .get(edge.part)
                .iter()
                .map(|f| &f.value)
                .filter(|a| a.pins == edge.pins && !a.serves.is_empty())
                .find(|a| match a.role {
                    PassiveRole::Hold | PassiveRole::PeakDetector => true,
                    PassiveRole::Integrator => is_reset(cx, edge),
                    _ => false,
                })?;
            Some((edge, assignment))
        })
        .collect()
}

/// The parts of [`forgetting`]
pub(super) fn forgetting_parts(cx: &Ctx) -> BTreeSet<PartId> {
    forgetting(cx).iter().map(|(edge, _)| edge.part).collect()
}

/// Whether a switch discharges the capacitor: between its two nets, by itself or with a resistor in series
fn is_reset(cx: &Ctx, edge: &Edge) -> bool {
    let graph = cx.conduction();
    let switches = |from: NetId, to: NetId| {
        graph.edges_at(from).any(|e| {
            e.far(from) == to
                && matches!(
                    e.element,
                    Element::Transistor { .. } | Element::Switch | Element::PassGate
                )
        })
    };
    if signal_ends(cx, edge).len() != 2 {
        return false;
    }
    if switches(edge.a, edge.b) {
        return true;
    }
    [(edge.a, edge.b), (edge.b, edge.a)]
        .into_iter()
        .any(|(near, other)| {
            graph.edges_at(near).any(|e| {
                let middle = e.far(near);
                matches!(e.element, Element::Resistor(_))
                    && middle != other
                    && !cx.power().is_power_net(middle)
                    && switches(middle, other)
            })
        })
}

inventory::submit!(Registered(&Pas10));

#[cfg(test)]
mod tests {
    #[test]
    fn hold_capacitors() {
        // C1: a peak detector; C3: a sample; C4: an integrator that Q3 resets. Right: C2 (C0G), C5 (nothing resets it)
        let found = crate::testing::fingerprints(&super::Pas10, "pas-10_hold_capacitors");
        assert_eq!(
            found,
            ["PAS-10:part C1", "PAS-10:part C3", "PAS-10:part C4"],
            "{found:?}"
        );
    }

    #[test]
    fn a_filter_that_a_transistor_pulls_down() {
        // Q2 to ground: it discharges C3 and samples nothing
        let text =
            include_str!("../../../test_schematics/sources/pas-10_hold_capacitors.kicad_sch")
                .replace("(label \"IN3\"", "(label \"GND\"");
        let found = crate::testing::fingerprints_of(&super::Pas10, &text);
        assert_eq!(found, ["PAS-10:part C1", "PAS-10:part C4"], "{found:?}");
    }
}
