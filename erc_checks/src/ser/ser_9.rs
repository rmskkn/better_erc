//! `SER-9` RS-485 bus without termination at both ends

use super::bus_termination::{Ohms, Termination, buses, doubled, extra, missing, unstated};
use super::bus_transceiver::{rs485_lines, rs485_transceivers};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Ser9;

static META: CheckMeta = CheckMeta {
    id: "SER-9",
    category: "SER",
    severity: Severity::Error,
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
            doc: "the least resistance between A and B that counts as a termination",
            choices: &[],
        },
        Param {
            name: "max_termination",
            default: 130.0,
            unit: "ohm",
            doc: "the largest resistance between A and B that counts as a termination",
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

impl Check for Ser9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The A and B lines of each RS-485 transceiver, over chokes, fuses and small series resistors to a connector the
    /// project states as a bus end, with no termination between them: neither a resistor or two halves, nor one behind
    /// a switch, jumper, relay, header or transistor, nor one inside the transceiver. A fixed one on
    /// a node the project states in the middle is a warning. On a bus that leaves the board
    /// on a connector with no stated place, a fixed termination is a suggestion, and so is one resistor for both
    /// terminations at an end or with no stated place.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let ohms = Ohms {
            min: cx.param(&META, "min_termination"),
            max: cx.param(&META, "max_termination"),
            series_max: cx.param(&META, "max_series"),
        };
        buses(cx, rs485_transceivers(cx), rs485_lines, ohms)
            .iter()
            .filter_map(|bus| {
                let place = bus.place(cx, META.id);
                match (bus.termination(cx, ohms), place) {
                    (Termination::None, Some(place)) if place.end => Some(missing(
                        cx,
                        &META,
                        bus,
                        place,
                        "RS-485",
                        "120 Ω from A to B at the connector, behind a switch, a mechanical relay or a solder jumper if the board can sit anywhere on the bus",
                    )),
                    (Termination::Fixed(fixed), Some(place)) if !place.end => Some(extra(
                        cx,
                        &META,
                        bus,
                        place,
                        "RS-485",
                        &fixed,
                        "lowers the differential voltage of every driver",
                    )),
                    (Termination::Fixed(fixed), place) => {
                        doubled(cx, &META, bus, place, "RS-485", ohms).or_else(|| {
                            place
                                .is_none()
                                .then(|| unstated(cx, &META, bus, "RS-485", &fixed))?
                        })
                    }
                    _ => None,
                }
            })
            .collect()
    }
}

inventory::submit!(Registered(&Ser9));

#[cfg(test)]
mod tests {
    #[test]
    fn bus_ends() {
        // Right: J9 has two 240 Ω in parallel, J12 a termination behind a jumper, U13 one inside. Wrong: J14 has 120 Ω in the middle. Suggestions: 120 Ω on
        // J10 and 60 Ω on J11, whose place is not stated
        let found = crate::testing::fingerprints(&super::Ser9, "ser-9_rs485_termination");
        assert_eq!(
            found,
            [
                "SER-9:part J10|part R101|part U10",
                "SER-9:part J11|part R111|part U11",
                "SER-9:part J14|part R141|part U14",
                "SER-9:part J1|part U1",
                "SER-9:part J5|part U5",
            ],
            "{found:?}"
        );
    }
}
