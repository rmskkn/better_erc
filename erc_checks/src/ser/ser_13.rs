//! `SER-13` CAN termination wrong for the node's place

use super::bus_termination::{Bus, Ohms, Place, Termination, buses, missing, stated};
use super::bus_transceiver::{can_lines, can_transceivers};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::{PartId, Unit};
use std::collections::BTreeSet;

pub struct Ser13;

static META: CheckMeta = CheckMeta {
    id: "SER-13",
    category: "SER",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::Project("connectors.bus_end"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "min_termination",
            default: 100.0,
            unit: "ohm",
            doc: "the least resistance between CANH and CANL that counts as a termination",
            choices: &[],
        },
        Param {
            name: "max_termination",
            default: 130.0,
            unit: "ohm",
            doc: "the largest resistance between CANH and CANL that counts as a termination",
            choices: &[],
        },
        Param {
            name: "max_series",
            default: 47.0,
            unit: "ohm",
            doc: "the largest resistor in series with a line that the line is followed through",
            choices: &[],
        },
    ],
};

impl Check for Ser13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The CANH and CANL lines of each transceiver, over chokes, fuses and small series resistors to a connector whose
    /// place on the bus the project states: at an end with no termination between the lines, or in the middle with one
    /// that nothing opens
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let ohms = Ohms {
            min: cx.param(&META, "min_termination"),
            max: cx.param(&META, "max_termination"),
            series_max: cx.param(&META, "max_series"),
        };
        buses(cx, can_transceivers(cx), can_lines, ohms)
            .iter()
            .filter_map(|bus| {
                let place = bus.place(cx, META.id)?;
                match bus.termination(cx, ohms) {
                    Termination::None if place.end => Some(missing(
                        cx,
                        &META,
                        bus,
                        place,
                        "CAN",
                        "120 Ω from CANH to CANL (or 2 × 60 Ω with 4.7 nF to ground), switchable if the node can sit anywhere on the bus",
                    )),
                    Termination::Fixed { parts, ohms } if !place.end => {
                        Some(extra(cx, bus, place, &parts, ohms))
                    }
                    _ => None,
                }
            })
            .collect()
    }
}

/// The finding of a fixed termination on a node in the middle of the bus
fn extra(cx: &Ctx, bus: &Bus, place: Place, parts: &[PartId], ohms: f64) -> Finding {
    let resistors: BTreeSet<PartId> = parts
        .iter()
        .copied()
        .filter(|p| cx.classes().get(*p).is_resistor())
        .collect();
    let names = designators(cx, resistors.iter().copied());
    let (name, value, source) = stated(cx, place);
    cx.finding(&META)
        .parts(bus.transceivers.iter().copied())
        .part(place.connector)
        .parts(resistors)
        .related_nets(bus.lines.iter().flatten().copied())
        .message(format!(
            "CAN bus of {} on {}: this board sits in the middle of the bus, but {names} always terminates it with {}: a third termination lowers the dominant level at every node",
            designators(cx, bus.transceivers.iter().copied()),
            cx.board().part(place.connector).designator,
            format_si(ohms, Unit::Ohm),
        ))
        .fact(name, value, source)
        .fix("leave the termination to the two ends of the bus, or put it behind a jumper, a switch or a relay")
        .build()
}

inventory::submit!(Registered(&Ser13));

#[cfg(test)]
mod tests {
    #[test]
    fn termination_by_place() {
        let found = crate::testing::fingerprints(&super::Ser13, "ser-13_can_termination_place");
        assert_eq!(
            found,
            [
                "SER-13:part J1|part U1",
                "SER-13:part J4|part R4|part U4",
                "SER-13:part J5|part R5|part R6|part U5",
            ],
            "{found:?}"
        );
    }
}
