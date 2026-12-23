//! The roles of inductors, chokes and ferrite beads

use super::PassiveRole;
use super::circuit::{Circuit, is_capacitor};
use super::ledger::{Basis, Ledger};
use crate::conduction::{Edge, Element};
use crate::pins::PinUse;
use erc_model::NetId;
use std::collections::BTreeSet;

pub(super) fn assign(ledger: &mut Ledger) {
    let c = ledger.circuit;
    for edge in &c.conduction.edges {
        if matches!(edge.element, Element::Inductor | Element::Ferrite) && c.is_passive(edge) {
            winding(ledger, edge);
        }
    }
}

fn winding(ledger: &mut Ledger, edge: &Edge) {
    let c = ledger.circuit;
    let ends = [edge.a, edge.b];
    let names = format!("between {} and {}", c.name(edge.a), c.name(edge.b));
    if ends.iter().any(|n| c.switches(*n)) {
        let pins = ends
            .iter()
            .flat_map(|n| c.used(*n, &[PinUse::SwitchNode]))
            .collect();
        ledger.add(
            edge,
            PassiveRole::PowerInductor,
            pins,
            Basis::Stated,
            format!("at a switching node, {names}"),
        );
        return;
    }
    if has_windings_apart(c, edge) {
        let why = format!("one winding of several, {names}");
        ledger.add(
            edge,
            PassiveRole::CommonModeChoke,
            Vec::new(),
            Basis::Stated,
            why,
        );
        return;
    }
    let grounds = ends.iter().filter(|n| c.power.is_ground(**n)).count();
    let rails = ends.iter().filter(|n| c.power.is_rail(**n)).count();
    if grounds + rails == 2 {
        let role = match grounds {
            2 => PassiveRole::GroundLink,
            0 => PassiveRole::RailFilter,
            _ => return,
        };
        ledger.add(edge, role, Vec::new(), Basis::Stated, names);
        return;
    }
    let signals: Vec<NetId> = ends.into_iter().filter(|n| !c.is_power(*n)).collect();
    if let Some(net) = signals.iter().find(|n| !c.gates(**n).is_empty()) {
        ledger.at_pins(edge, PassiveRole::GateResistor, *net, c.gates(*net));
        return;
    }
    match signals.as_slice() {
        [net] if rails == 1 => from_rail(ledger, edge, *net),
        [a, b] => {
            // Beads and chokes in a line: a filter where the line leaves the board, else part of one with a capacitor
            let connectors: Vec<_> = [*a, *b].iter().flat_map(|n| c.connectors(*n)).collect();
            let capacitor = [*a, *b].iter().any(|n| grounded_capacitor(c, *n));
            if !connectors.is_empty() {
                ledger.add(
                    edge,
                    PassiveRole::EmiFilter,
                    connectors,
                    Basis::Pattern,
                    names,
                );
            } else if capacitor {
                ledger.add(
                    edge,
                    PassiveRole::FilterCorner,
                    Vec::new(),
                    Basis::Pattern,
                    names,
                );
            } else {
                ledger.add(edge, PassiveRole::Series, Vec::new(), Basis::Pattern, names);
            }
        }
        _ => {}
    }
}

/// From a rail to a net that is none: a filter in front of a pin when a capacitor to ground holds the net, a bias
/// choke when a capacitor couples a signal out of it
fn from_rail(ledger: &mut Ledger, edge: &Edge, net: NetId) {
    let c = ledger.circuit;
    let couples = c
        .edges(net)
        .any(|e| is_capacitor(e) && !c.is_power(e.far(net)));
    let role = if grounded_capacitor(c, net) {
        PassiveRole::RailFilter
    } else if couples {
        PassiveRole::BiasTee
    } else {
        return;
    };
    let why = format!("from a rail to {}", c.name(net));
    ledger.add(edge, role, c.chips(net), Basis::Pattern, why);
}

/// Whether a capacitor to ground is on a net
pub(super) fn grounded_capacitor(c: Circuit, net: NetId) -> bool {
    c.edges(net)
        .any(|e| is_capacitor(e) && c.power.is_ground(e.far(net)))
}

/// A part of two or more windings that share no net
fn has_windings_apart(c: Circuit, edge: &Edge) -> bool {
    let windings: Vec<&Edge> = c
        .conduction
        .edges
        .iter()
        .filter(|e| e.part == edge.part && e.element == Element::Inductor)
        .collect();
    let nets: BTreeSet<NetId> = windings.iter().flat_map(|e| [e.a, e.b]).collect();
    windings.len() > 1 && nets.len() == 2 * windings.len()
}
