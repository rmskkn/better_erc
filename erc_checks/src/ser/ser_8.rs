//! `SER-8` UART flow control mis-paired

use super::uart_links::{Lines, clashes, finding};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Ser8;

static META: CheckMeta = CheckMeta {
    id: "SER-8",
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

impl Check for Ser8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The lines between two ICs whose UART pins are all RTS or all CTS. An MCU's pin counts by the flow control
    /// signal of the UART its TX and RX use with the same part; a pin of another IC only when its electrical type
    /// agrees with its name, for modems name these pins from the host's side.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        clashes(cx, Lines::FlowControl)
            .iter()
            .map(|clash| {
                finding(
                    cx,
                    &META,
                    clash,
                    Lines::FlowControl,
                    "cross the flow control: RTS of one part to CTS of the other",
                )
            })
            .collect()
    }
}

inventory::submit!(Registered(&Ser8));

#[cfg(test)]
mod tests {
    #[test]
    fn flow_control_not_crossed() {
        // U2 has both lines wrong, U8 only RTS, behind a resistor. Right: U3; U4, a modem that names its pins from the
        // host's side; U6, whose pins have no direction; U9, whose CTS a plain output of U1 holds
        let found = crate::testing::fingerprints(&super::Ser8, "ser-8_flow_control_not_crossed");
        assert_eq!(
            found,
            [
                "SER-8:net /LINK1_C|part U1|part U2",
                "SER-8:net /LINK1_R|part U1|part U2",
                "SER-8:net /LINK5_R|net /LINK5_R_MCU|part U7|part U8",
            ],
            "{found:?}"
        );
    }
}
