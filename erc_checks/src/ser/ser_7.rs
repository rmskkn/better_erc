//! `SER-7` CAN TX and RX crossed between MCU and transceiver

use super::can_links::{can_lines, can_roles};
use crate::meta::*;
use crate::mux::mux_pins::shown;
use crate::{Ctx, Finding};
use erc_analysis::names::Uart;
use erc_model::{PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Ser7;

static META: CheckMeta = CheckMeta {
    id: "SER-7",
    category: "SER",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// The CAN signal of the controller, as its pins name it
fn signal(line: Uart) -> &'static str {
    match line {
        Uart::Tx => "TX",
        Uart::Rx => "RX",
    }
}

/// A line of the transceiver, the controller pin it reaches, and what that pin can carry
type Crossed = (PinId, PinId, Uart);

impl Check for Ser7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The lines from a transceiver's TXD or RXD to one controller pin that can carry only the other CAN signal. A
    /// pin with both signals or none, and a line that reaches several controller pins, are not judged.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut crossed: BTreeMap<(PartId, PartId), Vec<Crossed>> = BTreeMap::new();
        for line in can_lines(cx) {
            let [controller] = line.controllers.as_slice() else {
                continue;
            };
            let other = match line.line {
                Uart::Tx => Uart::Rx,
                Uart::Rx => Uart::Tx,
            };
            if can_roles(cx, *controller) == BTreeSet::from([other]) {
                crossed
                    .entry((line.transceiver, b.pin(*controller).part))
                    .or_default()
                    .push((line.pin, *controller, other));
            }
        }
        crossed
            .into_iter()
            .map(|((transceiver, controller), lines)| {
                let what: Vec<String> = lines
                    .iter()
                    .map(|(pin, end, carries)| {
                        format!(
                            "{} goes to {}, which is CAN {}",
                            shown(b, *pin),
                            shown(b, *end),
                            signal(*carries)
                        )
                    })
                    .collect();
                cx.finding(&META)
                    .nets(lines.iter().filter_map(|(pin, ..)| b.pin(*pin).net))
                    .parts([transceiver, controller])
                    .related_pins(lines.iter().flat_map(|(pin, end, _)| [*pin, *end]))
                    .message(format!("CAN lines crossed: {}", what.join("; ")))
                    .fix("connect TX to TXD and RX to RXD: a CAN transceiver's TXD is an input")
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Ser7));

#[cfg(test)]
mod tests {
    #[test]
    fn crossed_lines() {
        // U3 behind series resistors and U6, whose controller only its pin names describe, are crossed; U2 and U8
        // are not
        let found = crate::testing::fingerprints(&super::Ser7, "ser-7_can_lines_crossed");
        assert_eq!(
            found,
            [
                "SER-7:net /CAN2_RXD|net /CAN2_TXD|part U1|part U3",
                "SER-7:net /CAN3_A|net /CAN3_B|part U5|part U6",
            ],
            "{found:?}"
        );
    }
}
