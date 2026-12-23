//! The passives around op-amps and comparators: gain, feedback, integrator and hysteresis

use super::PassiveRole;
use super::circuit::{Circuit, is_capacitor, is_resistor};
use super::ledger::{Basis, Ledger};
use crate::analog::{AmpUnit, amp_units};
use crate::conduction::Edge;
use erc_model::{NetId, PartClass, PinId};

/// The nets of an amplifier's inverting input and output, for each channel that has both apart
pub(super) fn inverting_loops(c: Circuit) -> Vec<(AmpUnit, NetId, NetId)> {
    let board = c.view.board;
    let net = |pin: Option<PinId>| pin.and_then(|p| board.pin(p).net);
    c.view
        .fitted_components()
        .filter(|p| c.classes.get(*p) == PartClass::Opamp)
        .flat_map(|p| amp_units(board, p))
        .filter_map(|unit| {
            let (input, output) = (net(unit.inn)?, net(unit.out)?);
            (input != output && !c.is_power(input)).then_some((unit, input, output))
        })
        .collect()
}

pub(super) fn assign(ledger: &mut Ledger) {
    let c = ledger.circuit;
    for (unit, input, output) in inverting_loops(c) {
        op_amp(ledger, &unit, input, output);
    }
    let board = c.view.board;
    let comparators = c
        .view
        .fitted_components()
        .filter(|p| c.classes.get(*p) == PartClass::Comparator)
        .flat_map(|p| amp_units(board, p));
    for unit in comparators {
        let (Some(pin), Some(out)) = (unit.inp, unit.out) else {
            continue;
        };
        let (Some(input), Some(output)) = (board.pin(pin).net, board.pin(out).net) else {
            continue;
        };
        for edge in c.edges(input) {
            if input != output && is_resistor(edge) && edge.far(input) == output {
                let why = format!("from the output of {} to its input", unit.label(board));
                ledger.add(edge, PassiveRole::Hysteresis, vec![pin], Basis::Stated, why);
            }
        }
    }
}

fn op_amp(ledger: &mut Ledger, unit: &AmpUnit, input: NetId, output: NetId) {
    let c = ledger.circuit;
    let label = unit.label(c.view.board);
    let serves: Vec<PinId> = unit.inn.into_iter().collect();
    let resistors: Vec<&Edge> = c.edges(input).filter(|e| is_resistor(e)).collect();
    let feedback = resistors.iter().any(|e| e.far(input) == output);
    // A lone feedback resistor sets no gain: a follower
    if feedback && resistors.len() > 1 {
        for edge in &resistors {
            let why = format!("at the inverting input of {label}");
            ledger.add(edge, PassiveRole::Gain, serves.clone(), Basis::Stated, why);
        }
    }
    for edge in c.edges(input) {
        if is_capacitor(edge) && edge.far(input) == output {
            let role = if feedback {
                PassiveRole::FeedbackCap
            } else {
                PassiveRole::Integrator
            };
            let why = format!("from the output of {label} to its inverting input");
            ledger.add(edge, role, serves.clone(), Basis::Stated, why);
        }
    }
}
