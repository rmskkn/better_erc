//! A resistor and a capacitor in series with nothing else between them: a snubber, loop compensation, a PLL's
//! loop filter, damping across a rail or a termination for AC

use super::PassiveRole;
use super::amplifiers::inverting_loops;
use super::circuit::{Circuit, is_capacitor, is_resistor, ohms};
use super::ledger::{Basis, Ledger};
use super::resistors::LINE_OHMS;
use crate::conduction::Edge;
use crate::pins::PinUse;
use erc_model::{NetId, PartClass, PinId};

/// The names of a PLL's loop-filter pin
pub(super) const LOOP_FILTER_PINS: [&str; 7] = [
    "LF",
    "LPF",
    "PLLFILT",
    "PLLFLTR",
    "LOOPFILTER",
    "CPOUT",
    "VTUNE",
];

/// A resistor and a capacitor in series
struct Series<'a> {
    resistor: &'a Edge,
    capacitor: &'a Edge,
    /// The net at the resistor's far end, then the one at the capacitor's
    ends: [NetId; 2],
}

pub(super) fn assign(ledger: &mut Ledger) {
    let c = ledger.circuit;
    let loops: Vec<(PinId, [NetId; 2])> = inverting_loops(c)
        .into_iter()
        .filter_map(|(unit, input, output)| Some((unit.inn?, [input, output])))
        .collect();
    let nets = (0..c.view.board.nets.len()).map(NetId::from_index);
    for series in nets.filter_map(|n| series_at(c, n)) {
        let Some((role, serves, basis)) = role_of(c, &series, &loops) else {
            continue;
        };
        let why = format!(
            "a resistor and a capacitor in series from {} to {}",
            c.name(series.ends[0]),
            c.name(series.ends[1])
        );
        for edge in [series.resistor, series.capacitor] {
            ledger.add(edge, role, serves.clone(), basis, why.clone());
        }
    }
}

/// The resistor and the capacitor that meet on `net`, when nothing but a test point is there beside them
fn series_at(c: Circuit<'_>, net: NetId) -> Option<Series<'_>> {
    if c.is_power(net) {
        return None;
    }
    let pins = c
        .pins_on(net)
        .filter(|p| c.class_at(*p) != PartClass::TestPoint)
        .count();
    if pins != 2 || c.edges(net).count() != 2 {
        return None;
    }
    let resistor = c.edges(net).find(|e| is_resistor(e))?;
    let capacitor = c.edges(net).find(|e| is_capacitor(e))?;
    let ends = [resistor.far(net), capacitor.far(net)];
    (ends[0] != ends[1] && ohms(resistor) != Some(0.0)).then_some(Series {
        resistor,
        capacitor,
        ends,
    })
}

fn role_of(
    c: Circuit,
    series: &Series,
    loops: &[(PinId, [NetId; 2])],
) -> Option<(PassiveRole, Vec<PinId>, Basis)> {
    let ends = series.ends;
    let used =
        |uses: &[PinUse]| -> Vec<PinId> { ends.iter().flat_map(|n| c.used(*n, uses)).collect() };
    let power = ends.iter().filter(|n| c.is_power(**n)).count();
    if ends.iter().any(|n| c.switches(*n)) {
        let pins = used(&[PinUse::SwitchNode]);
        let basis = if pins.is_empty() {
            Basis::Stated
        } else {
            Basis::Pins
        };
        return Some((PassiveRole::Snubber, pins, basis));
    }
    let compensation = used(&[PinUse::Compensation]);
    if !compensation.is_empty() {
        return Some((PassiveRole::Compensation, compensation, Basis::Pins));
    }
    let filter: Vec<PinId> = ends
        .iter()
        .flat_map(|n| c.named(*n, &LOOP_FILTER_PINS))
        .collect();
    if !filter.is_empty() {
        return Some((PassiveRole::LoopFilter, filter, Basis::Pattern));
    }
    let around = |(_, l): &&(PinId, [NetId; 2])| ends.contains(&l[0]) && ends.contains(&l[1]);
    if let Some((pin, _)) = loops.iter().find(around) {
        return Some((PassiveRole::Compensation, vec![*pin], Basis::Stated));
    }
    if power == 2 {
        let grounds = ends.iter().all(|n| c.power.is_ground(*n));
        let role = if grounds {
            PassiveRole::GroundLink
        } else {
            PassiveRole::Damping
        };
        return Some((role, Vec::new(), Basis::Stated));
    }
    let drains = used(&[PinUse::Drain, PinUse::Collector]);
    if !drains.is_empty() {
        return Some((PassiveRole::Snubber, drains, Basis::Pattern));
    }
    let line = ohms(series.resistor).is_some_and(|r| LINE_OHMS.contains(&r));
    let signal = ends.iter().find(|n| !c.is_power(**n))?;
    let chips = c.chips(*signal);
    (power == 1 && line && !chips.is_empty()).then_some((
        PassiveRole::BusTermination,
        chips,
        Basis::Pattern,
    ))
}
