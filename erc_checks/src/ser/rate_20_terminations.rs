//! The terminations of the CAN and RS-485 buses of a board with their resistors, for `RATE-20`.

use super::bus_termination::{Bus, Ohms, Way, buses, is_connector, unread, ways};
use super::bus_transceiver::{can_lines, can_transceivers, rs485_lines, rs485_transceivers};
use crate::Ctx;
use erc_model::{PartClass, PartId};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BusKind {
    Can,
    Rs485,
}

/// A termination between the two lines of a bus
pub(crate) struct Termination {
    pub kind: BusKind,
    pub transceivers: Vec<PartId>,
    /// The connectors that carry both lines
    pub connectors: Vec<PartId>,
    pub resistors: BTreeSet<PartId>,
    /// From line to line
    pub ohms: f64,
}

/// The terminations of the buses on a connector: ways from line to line of `min` to `max` ohms, also those that a
/// relay, a switch or a jumper opens. A way over a connector or an IC of unknown function may be another circuit.
pub(crate) fn terminations(cx: &Ctx, min: f64, max: f64, series_max: f64) -> Vec<Termination> {
    let ohms = Ohms {
        min,
        max,
        series_max,
    };
    let can = buses(cx, can_transceivers(cx), can_lines, ohms);
    let rs485 = buses(cx, rs485_transceivers(cx), rs485_lines, ohms);
    let can = can.iter().map(|bus| (BusKind::Can, bus));
    let rs485 = rs485.iter().map(|bus| (BusKind::Rs485, bus));
    can.chain(rs485)
        .filter(|(_, bus)| !bus.connectors.is_empty())
        .flat_map(|(kind, bus)| of_bus(cx, kind, bus, ohms))
        .collect()
}

fn of_bus(cx: &Ctx, kind: BusKind, bus: &Bus, ohms: Ohms) -> Vec<Termination> {
    let mut out: Vec<Termination> = Vec::new();
    for way in ways(cx, &bus.lines, ohms) {
        if way.ohms < ohms.min || unread(cx, &way.parts) || unclear(cx, &way) {
            continue;
        }
        let resistors: BTreeSet<PartId> = way
            .parts
            .iter()
            .copied()
            .filter(|p| cx.classes().get(*p).is_resistor())
            .collect();
        if !out.iter().any(|t| t.resistors == resistors) {
            out.push(Termination {
                kind,
                transceivers: bus.transceivers.clone(),
                connectors: bus.connectors.clone(),
                resistors,
                ohms: way.ohms,
            });
        }
    }
    out
}

fn unclear(cx: &Ctx, way: &Way) -> bool {
    way.parts.iter().any(|p| {
        is_connector(cx, *p)
            || matches!(
                cx.classes().get(*p),
                PartClass::Ic | PartClass::Unknown | PartClass::Capacitor { .. }
            )
    })
}
