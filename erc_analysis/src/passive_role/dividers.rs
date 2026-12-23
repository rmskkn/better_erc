//! The resistors of voltage dividers, by what reads the tap

use super::PassiveRole;
use super::circuit::Circuit;
use super::ledger::{Basis, Ledger};
use crate::divider::{Divider, dividers};
use crate::pins::PinUse;
use crate::pull::SERIES_FRACTION_MAX;
use erc_model::{NetId, PinId};
use std::collections::BTreeSet;

/// The pins that take a divided voltage whatever the class of their part
const READERS: [PinUse; 2] = [PinUse::Feedback, PinUse::Reference];

pub(super) fn assign(ledger: &mut Ledger) {
    let c = ledger.circuit;
    let mut found = dividers(c.view, c.classes, c.values, c.power);
    let known: BTreeSet<NetId> = found.iter().map(|d| d.tap).collect();
    // A shunt reference is no IC by its class, but its reference pin reads a divider all the same
    let others = (0..c.view.board.nets.len())
        .map(NetId::from_index)
        .filter(|n| !c.is_power(*n) && !known.contains(n) && !c.used(*n, &READERS).is_empty())
        .filter_map(|n| Divider::at(c.view, c.classes, c.values, c.power, n));
    found.extend(others);
    for divider in found {
        let elements: Vec<_> = divider
            .parts()
            .into_iter()
            .filter_map(|p| ledger.resistor(p))
            .collect();
        // The gain resistors of an op-amp look like a divider of its output
        if elements
            .iter()
            .any(|e| ledger.has(e, PassiveRole::Gain) || ledger.has(e, PassiveRole::Hysteresis))
            || is_series_and_pull(c, &divider)
        {
            continue;
        }
        let (role, serves, basis) = reader(c, &divider);
        let labels: Vec<String> = serves.iter().map(|p| c.pin_label(*p)).collect();
        let why = format!(
            "divides {} at {} for {}",
            c.name(divider.top.end),
            c.name(divider.tap),
            labels.join(", ")
        );
        for edge in elements {
            ledger.add(edge, role, serves.clone(), basis, why.clone());
        }
    }
}

/// A series resistor in front of a much larger pull-down: the level passes nearly whole
fn is_series_and_pull(c: Circuit, divider: &Divider) -> bool {
    !c.power.is_rail(divider.top.end)
        && divider.top.ohms() <= SERIES_FRACTION_MAX * divider.bottom.ohms()
}

/// The role of a divider by the pins on its tap, or behind a resistor from it
fn reader(c: Circuit, divider: &Divider) -> (PassiveRole, Vec<PinId>, Basis) {
    let nets = std::iter::once(divider.tap).chain(divider.branches.iter().map(|l| l.end));
    let pins: BTreeSet<PinId> = nets
        .flat_map(|n| c.chips(n).into_iter().chain(c.used(n, &READERS)))
        .collect();
    let with = |wanted: &dyn Fn(PinId) -> bool| -> Vec<PinId> {
        pins.iter().copied().filter(|p| wanted(*p)).collect()
    };
    let feedback = with(&|p| c.pins.what(p) == Some(PinUse::Feedback));
    if !feedback.is_empty() {
        return (PassiveRole::FeedbackDivider, feedback, Basis::Pins);
    }
    let reference = with(&|p| c.pins.what(p) == Some(PinUse::Reference));
    if !reference.is_empty() {
        return (PassiveRole::RefDivider, reference, Basis::Pins);
    }
    let adc = with(&|p| c.adc(p));
    if !adc.is_empty() {
        let stated = adc
            .iter()
            .any(|p| c.pins.what(*p) == Some(PinUse::AnalogInput));
        let basis = if stated { Basis::Pins } else { Basis::Pattern };
        return (PassiveRole::AdcDivider, adc, basis);
    }
    (
        PassiveRole::Divider,
        pins.into_iter().collect(),
        Basis::Stated,
    )
}
