//! `SER-13` CAN termination wrong for the node's place

use super::bus_termination::{
    Bus, Ohms, Place, Termination, buses, doubled, missing, resistors, stated, unstated,
};
use super::bus_transceiver::{can_lines, can_transceivers};
use super::line_resistance::Between;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::Unit;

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
    /// that nothing opens. A bus without a connector stays on the board and is fine with any termination. On one that
    /// leaves the board, both terminations in one resistor are a suggestion, and so is a fixed termination while the
    /// project states no place.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let ohms = Ohms {
            min: cx.param(&META, "min_termination"),
            max: cx.param(&META, "max_termination"),
            series_max: cx.param(&META, "max_series"),
        };
        buses(cx, can_transceivers(cx), can_lines, ohms)
            .iter()
            .filter_map(|bus| {
                let place = bus.place(cx, META.id);
                match (bus.termination(cx, ohms), place) {
                    (Termination::None, Some(place)) if place.end => Some(missing(
                        cx,
                        &META,
                        bus,
                        place,
                        "CAN",
                        "120 Ω from CANH to CANL (or 2 × 60 Ω with 4.7 nF to ground), behind a switch, a mechanical relay or a solder jumper if the node can sit anywhere on the bus",
                    )),
                    (Termination::Fixed(fixed), Some(place)) if !place.end => {
                        Some(extra(cx, bus, place, &fixed))
                    }
                    (Termination::Fixed(fixed), place) => {
                        doubled(cx, &META, bus, place, "CAN", ohms).or_else(|| {
                            place
                                .is_none()
                                .then(|| unstated(cx, &META, bus, "CAN", &fixed))?
                        })
                    }
                    _ => None,
                }
            })
            .collect()
    }
}

/// The finding of a fixed termination on a node in the middle of the bus
fn extra(cx: &Ctx, bus: &Bus, place: Place, fixed: &Between) -> Finding {
    let resistors = resistors(cx, &fixed.parts);
    let names = designators(cx, resistors.iter().copied());
    let terminate = if resistors.len() == 1 {
        "terminates"
    } else {
        "terminate"
    };
    let (name, value, source) = stated(cx, place);
    cx.finding(&META)
        .parts(bus.transceivers.iter().copied())
        .part(place.connector)
        .parts(resistors)
        .related_nets(bus.lines.iter().flatten().copied())
        .message(format!(
            "CAN bus of {} on {}: this board sits in the middle of the bus, but {names} always {terminate} it with {}: a third termination lowers the dominant level at every node",
            designators(cx, bus.transceivers.iter().copied()),
            cx.board().part(place.connector).designator,
            format_si(fixed.ohms, Unit::Ohm),
        ))
        .fact(name, value, source)
        .fix("leave the termination to the two ends of the bus, or put it behind a switch, a mechanical relay or a solder jumper")
        .build()
}

inventory::submit!(Registered(&Ser13));

#[cfg(test)]
mod tests {
    #[test]
    fn termination_by_place() {
        // Right: J8 ends the bus with two 240 Ω in parallel, J10 has 1.3 kΩ in the middle, U12 has 60 Ω and U13
        // two 120 Ω on a bus without a connector. Wrong: J9 has 60 Ω in the middle. Suggestions: 60 Ω on J11 at an end,
        // and on J14 and J15, whose place is not stated, 120 Ω and 60 Ω. Right: 120 Ω behind a jumper on J16
        let found = crate::testing::fingerprints(&super::Ser13, "ser-13_can_termination_place");
        assert_eq!(
            found,
            [
                "SER-13:part J11|part R13|part U11",
                "SER-13:part J14|part R17|part U14",
                "SER-13:part J15|part R18|part U15",
                "SER-13:part J1|part U1",
                "SER-13:part J4|part R4|part U4",
                "SER-13:part J5|part R5|part R6|part U5",
                "SER-13:part J9|part R11|part U9",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn without_a_stated_place() {
        // No project file. The terminations behind Q1, Q2 and Q3, K3, K4 and JP5 are not reported here (SER-3 has the
        // first three), only the fixed 120 Ω of U6
        let found = crate::testing::fingerprints(&super::Ser13, "ser-3_can_termination_switch");
        assert_eq!(found, ["SER-13:part J6|part R8|part U6"], "{found:?}");
    }
}
