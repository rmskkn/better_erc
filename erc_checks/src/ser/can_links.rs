//! The logic side of the CAN transceivers: their TXD and RXD pins, and the controller pins each line reaches

use crate::Ctx;
use crate::mux::mux_pins::{functions, reached};
use crate::mux::pin_names;
use erc_analysis::conduction::Mode;
use erc_analysis::graph::net_pins;
use erc_analysis::interface::can_line;
use erc_analysis::names::{Half, Uart};
use erc_model::{PartId, PinId};
use std::collections::BTreeSet;

/// Most parts between a transceiver and its controller: series resistors, a jumper, an isolator
const PARTS_MAX: usize = 4;

/// The TXD or RXD line of a CAN transceiver
pub(crate) struct CanLine {
    pub transceiver: PartId,
    /// The transceiver's pin
    pub pin: PinId,
    /// `Tx` for TXD, the transceiver's input
    pub line: Uart,
    /// The pins of MCUs, SoCs, FPGAs and CAN controllers on the line
    pub controllers: Vec<PinId>,
}

/// A function name in upper case without separators and digits: `CAN1_TX` is `CANTX`
fn letters(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphabetic)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// The logic line of a transceiver's pin by its name: `TXD`, `CAN_TXD`, `D` take the controller's TX
fn transceiver_line(name: &str) -> Option<Uart> {
    name.split('/').find_map(|f| match letters(f).as_str() {
        "TXD" | "TX" | "CANTXD" | "CANTX" | "TXDCAN" | "TXCAN" | "TXDC" | "D" => Some(Uart::Tx),
        "RXD" | "RX" | "CANRXD" | "CANRX" | "RXDCAN" | "RXCAN" | "RXDC" | "R" => Some(Uart::Rx),
        _ => None,
    })
}

/// The CAN line a controller's pin name gives: `CAN1_TX`, `PB9/FDCAN1_TX`, `TXCAN`
fn controller_line(name: &str) -> Option<Uart> {
    name.split('/').find_map(|f| match letters(f).as_str() {
        "CANTX" | "CANTXD" | "TXCAN" | "FDCANTX" | "FDCANTXD" => Some(Uart::Tx),
        "CANRX" | "CANRXD" | "RXCAN" | "FDCANRX" | "FDCANRXD" => Some(Uart::Rx),
        _ => None,
    })
}

/// The CAN lines a controller's pin can carry: by the vendor data, for a pin it does not cover by the pin's names
pub(crate) fn can_roles(cx: &Ctx, pin: PinId) -> BTreeSet<Uart> {
    match functions(cx, pin) {
        Some(signals) => signals
            .iter()
            .filter(|s| s.peripheral.contains("CAN"))
            .filter_map(|s| match s.signal.as_str() {
                "TX" => Some(Uart::Tx),
                "RX" => Some(Uart::Rx),
                _ => None,
            })
            .collect(),
        None => pin_names(cx.board(), pin)
            .into_iter()
            .filter_map(controller_line)
            .collect(),
    }
}

/// Whether a part is a CAN transceiver: an IC without firmware that has both bus lines
fn is_transceiver(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let class = cx.classes().get(part);
    let has = |half: Half| {
        b.part(part)
            .pins
            .iter()
            .any(|p| can_line(&b.pin(*p).name) == Some(half))
    };
    class.is_ic() && !class.is_programmable() && has(Half::Pos) && has(Half::Neg)
}

/// The TXD and RXD lines of the fitted CAN transceivers
pub(crate) fn can_lines(cx: &Ctx) -> Vec<CanLine> {
    let b = cx.board();
    let mut out = Vec::new();
    for transceiver in cx.view().fitted_components() {
        if !is_transceiver(cx, transceiver) {
            continue;
        }
        for pin in &b.part(transceiver).pins {
            let p = b.pin(*pin);
            let (Some(line), Some(net)) = (transceiver_line(&p.name), p.net) else {
                continue;
            };
            let controllers: BTreeSet<PinId> = reached(cx, net, Mode::Logic, PARTS_MAX)
                .into_iter()
                .flat_map(|n| net_pins(b, n))
                .filter(|q| {
                    let part = b.pin(*q).part;
                    let class = cx.classes().get(part);
                    let controller = class.is_programmable()
                        || (class.is_ic()
                            && !is_transceiver(cx, part)
                            && !can_roles(cx, *q).is_empty());
                    cx.fitted(part) && controller
                })
                .collect();
            out.push(CanLine {
                transceiver,
                pin: *pin,
                line,
                controllers: controllers.into_iter().collect(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_name_lines() {
        for n in ["TXD", "TXD1", "CAN_TXD", "D", "TX"] {
            assert_eq!(transceiver_line(n), Some(Uart::Tx), "{n}");
        }
        for n in ["RXD", "R", "RXD/CFG"] {
            assert_eq!(transceiver_line(n), Some(Uart::Rx), "{n}");
        }
        for n in ["TXD_LIN", "RS", "STB", "GND"] {
            assert_eq!(transceiver_line(n), None, "{n}");
        }
        for n in ["CAN1_TX", "PB9/FDCAN1_TX", "TXCAN"] {
            assert_eq!(controller_line(n), Some(Uart::Tx), "{n}");
        }
        for n in ["USART1_TX", "TXD", "PB9"] {
            assert_eq!(controller_line(n), None, "{n}");
        }
    }
}
