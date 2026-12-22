//! `SER-1` USART TX connected to TX

use super::uart_links::{Lines, clashes, finding};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Ser1;

static META: CheckMeta = CheckMeta {
    id: "SER-1",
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
    overlaps: &["MUX-1"],
    params: &[],
};

impl Check for Ser1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The lines between two ICs, over series parts, switches and translators, whose UART pins are all TX or all RX.
    /// A line with a pin that could be either, and one of RX pins that a connector, a transistor or another signal
    /// may drive, are not judged.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        clashes(cx, Lines::Data)
            .iter()
            .map(|clash| {
                finding(
                    cx,
                    &META,
                    clash,
                    Lines::Data,
                    "cross the UART: TX of one part to RX of the other",
                )
            })
            .collect()
    }
}

inventory::submit!(Registered(&Ser1));

#[cfg(test)]
mod tests {
    #[test]
    fn uart_not_crossed() {
        // U2 behind series resistors, and U4, whose pins have no direction, are wired straight. Right: U3; U6, a modem
        // that names its pins from the host's side; U7, which listens to J1 with the MCU; the CAN transceiver U8
        let found = crate::testing::fingerprints(&super::Ser1, "ser-1_uart_not_crossed");
        assert_eq!(
            found,
            [
                "SER-1:net /LINK1_A|net /LINK1_MCU_A|part U1|part U2",
                "SER-1:net /LINK1_B|net /LINK1_MCU_B|part U1|part U2",
                "SER-1:net /LINK3_A|part U4|part U5",
                "SER-1:net /LINK3_B|part U4|part U5",
            ],
            "{found:?}"
        );
    }
}
