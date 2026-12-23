//! `PAS-12` Class 2 ceramic or polyester film in a high-dV/dt or high-AC-current position

use super::pasdiel::{Body, Unfit, capacitors, finding, listed, network, signal_ends, unfit};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::passive_role::PassiveRole;
use erc_model::passive::Technology;
use erc_model::{NetId, PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pas12;

static META: CheckMeta = CheckMeta {
    id: "PAS-12",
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
        Need::PassiveTech,
    ],
    overlaps: &["RATE-25"],
    params: &[Param {
        name: "swing",
        default: 30.0,
        unit: "V",
        doc: "the swing of a switched node from which the losses of its snubber capacitor matter; they grow with its square",
        choices: &[],
    }],
};

/// A rail and its highest voltage
#[derive(Clone)]
pub(crate) struct Swing {
    pub rail: NetId,
    pub volts: f64,
    pub source: Provenance,
}

impl Check for Pas12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The snubber capacitors at nodes that switch a high voltage, when one of their order codes is a class 2 or 3
    /// ceramic or polyester film: one finding for each network
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let least = cx.param(&META, "swing");
        let mut circuits: BTreeMap<NetId, (Swing, Vec<Unfit>)> = BTreeMap::new();
        for edge in snubbers(cx) {
            let Some(net) = signal_ends(cx, edge).first().copied() else {
                continue;
            };
            let Some(swing) = swing(cx, edge).filter(|s| s.volts >= least) else {
                continue;
            };
            let Some(unfit) = unfit(cx, edge.part, is_lossy) else {
                continue;
            };
            let (_, found) = circuits
                .entry(network(cx, net))
                .or_insert_with(|| (swing, Vec::new()));
            if found.iter().all(|u| u.part != unfit.part) {
                found.push(unfit);
            }
        }
        circuits
            .values()
            .map(|(swing, unfit)| report(cx, swing, unfit))
            .collect()
    }
}

fn report(cx: &Ctx, swing: &Swing, unfit: &[Unfit]) -> Finding {
    let rail = &cx.board().net(swing.rail).name;
    let (is, a) = if unfit.len() == 1 {
        ("is", "a snubber capacitor")
    } else {
        ("are", "snubber capacitors")
    };
    finding(cx, &META, unfit)
        .related_nets([swing.rail])
        .message(format!(
            "{} {is} {a} at a node that switches the {:.0} V of {rail} or more: the losses of such a dielectric heat it, and its capacitance falls with the voltage",
            listed(cx, unfit),
            swing.volts,
        ))
        .fact(
            format!("{rail} voltage"),
            format!("{:.1} V", swing.volts),
            swing.source.clone(),
        )
        .input("swing", swing.volts)
        .fix("a C0G (NP0) ceramic of the voltage rating, or a polypropylene film capacitor")
        .build()
}

/// Class 2 and 3 ceramics and polyester film: their losses are many times those of C0G and polypropylene
fn is_lossy(body: &Body) -> bool {
    body.is_ferroelectric() || body.technology == Some(Technology::FilmPet)
}

/// The capacitors that damp a switching node
pub(crate) fn snubbers<'c>(cx: &'c Ctx) -> impl Iterator<Item = &'c Edge> {
    capacitors(cx).filter(move |edge| {
        cx.passive_roles()
            .get(edge.part)
            .iter()
            .any(|f| f.value.role == PassiveRole::Snubber && f.value.pins == edge.pins)
    })
}

/// The parts of the snubbers
pub(super) fn snubber_parts(cx: &Ctx) -> BTreeSet<PartId> {
    snubbers(cx).map(|e| e.part).collect()
}

/// The highest rail that the node of a snubber switches: of the converter whose node it is, on the other side of the
/// snubber, or behind an inductor. A transformer adds to it, so it is the least the node swings.
pub(crate) fn swing(cx: &Ctx, edge: &Edge) -> Option<Swing> {
    let graph = cx.conduction();
    let mut ends = BTreeSet::from([edge.a, edge.b]);
    for net in signal_ends(cx, edge) {
        for resistor in graph.edges_at(net) {
            if matches!(resistor.element, Element::Resistor(_)) {
                ends.insert(resistor.far(net));
            }
        }
    }
    let mut rails = ends.clone();
    for net in ends.iter().filter(|n| !cx.power().is_power_net(**n)) {
        for converter in &cx.power_tree().converters {
            if converter.switch_node == Some(*net) {
                rails.extend(&converter.inputs);
                rails.extend(converter.output);
            }
        }
        for inductor in graph.edges_at(*net) {
            if inductor.element == Element::Inductor {
                rails.insert(inductor.far(*net));
            }
        }
    }
    rails
        .into_iter()
        .filter(|n| !cx.power().is_ground(*n))
        .filter_map(|rail| {
            let voltage = cx.power_tree().voltage(rail)?;
            Some(Swing {
                rail,
                volts: voltage.value.0.max,
                source: voltage.source.clone(),
            })
        })
        .max_by(|a, b| a.volts.total_cmp(&b.volts))
}

inventory::submit!(Registered(&Pas12));

#[cfg(test)]
mod tests {
    #[test]
    fn snubbers() {
        // C1: X7R at 48 V; C4: its second order code is X7R. Right: C2 (C0G), C3 (12 V)
        let found = crate::testing::fingerprints(&super::Pas12, "pas-12_snubbers");
        assert_eq!(found, ["PAS-12:part C1", "PAS-12:part C4"], "{found:?}");
    }
}
