//! `SER-9` RS-485 bus without termination at both ends

use super::bus_termination::{Ohms, Termination, buses, missing};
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
        Need::Project("connectors.bus_end"),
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
    /// a switch, jumper, relay, header or transistor, nor one inside the transceiver
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let ohms = Ohms {
            min: cx.param(&META, "min_termination"),
            max: cx.param(&META, "max_termination"),
            series_max: cx.param(&META, "max_series"),
        };
        buses(cx, rs485_transceivers(cx), rs485_lines, ohms)
            .iter()
            .filter_map(|bus| {
                let place = bus.place(cx, META.id).filter(|p| p.end)?;
                matches!(bus.termination(cx, ohms), Termination::None).then(|| {
                    missing(
                        cx,
                        &META,
                        bus,
                        place,
                        "RS-485",
                        "120 Ω from A to B at the connector, behind a jumper or a switch if the board can sit anywhere on the bus",
                    )
                })
            })
            .collect()
    }
}

inventory::submit!(Registered(&Ser9));

#[cfg(test)]
mod tests {
    #[test]
    fn bus_ends() {
        // Right: J9 has two 240 Ω in parallel
        let found = crate::testing::fingerprints(&super::Ser9, "ser-9_rs485_termination");
        assert_eq!(
            found,
            ["SER-9:part J1|part U1", "SER-9:part J5|part U5"],
            "{found:?}"
        );
    }
}
