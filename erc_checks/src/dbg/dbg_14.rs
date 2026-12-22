//! `DBG-14` No UART console reachable on a header or test points

use super::probe_points::{MIN_CONNECTOR_PITCH, PassedOver, note, probed, with_passed_over};
use super::{named_pins, programmable};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::pin_name::PinFunction;
use erc_model::{PartId, PinId};
use std::collections::BTreeMap;

pub struct Dbg14;

static META: CheckMeta = CheckMeta {
    id: "DBG-14",
    category: "DBG",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses],
    overlaps: &[],
    params: &[MIN_CONNECTOR_PITCH],
};

impl Check for Dbg14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The UART TX/RX pairs (by pin name and peripheral instance) of the MCUs, SoCs and FPGAs: none whose two
    /// lines reach test points or a connector a probe goes to. A board whose pin names state no UART is not judged
    /// (NET-12).
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut with_uart: Vec<PartId> = Vec::new();
        let mut passed_over = PassedOver::new();
        for part in programmable(cx) {
            // (instance) -> (TX pins, RX pins)
            let mut uarts: BTreeMap<String, (Vec<PinId>, Vec<PinId>)> = BTreeMap::new();
            for (pin, f) in named_pins(cx, part) {
                match f.function {
                    PinFunction::UartTx => uarts.entry(f.instance).or_default().0.push(pin),
                    PinFunction::UartRx => uarts.entry(f.instance).or_default().1.push(pin),
                    _ => {}
                }
            }
            uarts.retain(|_, (tx, rx)| !tx.is_empty() && !rx.is_empty());
            if uarts.is_empty() {
                continue;
            }
            let mut out = |pins: &[PinId]| {
                pins.iter()
                    .filter_map(|p| b.pin(*p).net)
                    .any(|n| probed(cx, &META, n, &mut passed_over))
            };
            if uarts.values().any(|(tx, rx)| out(tx) && out(rx)) {
                return Vec::new();
            }
            with_uart.push(part);
        }
        if with_uart.is_empty() {
            return Vec::new();
        }
        vec![
            with_passed_over(cx, &META, cx.finding(&META), &passed_over)
                .parts(with_uart.iter().copied())
                .message(format!(
                    "no UART of {} reaches a header or test points: no console for boot logs and a shell{}",
                    designators(cx, with_uart.iter().copied()),
                    note(cx, &passed_over)
                ))
                .fix("three pads or a 3-pin header (TX, RX, GND) at the IO level, ideally a USB-UART cable's pinout")
                .build(),
        ]
    }
}

inventory::submit!(Registered(&Dbg14));

#[cfg(test)]
mod tests {
    #[test]
    fn no_console() {
        let found = crate::testing::fingerprints(&super::Dbg14, "dbg-14_uart_console");
        assert_eq!(found, ["DBG-14:part U1"], "{found:?}");
        // USART1 half on a test point, USART2 on a header: the console is there
        let found = crate::testing::fingerprints(&super::Dbg14, "test-5_bring_up_test_points");
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_console_on_a_fine_pitch_connector_is_none() {
        let found = crate::testing::fingerprints(&super::Dbg14, "dbg-14_fine_pitch_console");
        assert_eq!(found, ["DBG-14:part U1"], "{found:?}");
    }
}
