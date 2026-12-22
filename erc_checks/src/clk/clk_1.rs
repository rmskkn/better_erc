//! `CLK-1` MCU with CAN or USB and no crystal

use crate::meta::*;
use crate::mux::mux_pins::{functions, reached, shown, usb_links};
use crate::ser::can_links::{can_lines, can_roles};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Mode;
use erc_analysis::graph::net_pins;
use erc_analysis::interface::usb_data;
use erc_analysis::names::{Half, base};
use erc_analysis::pins::PinUse;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};

pub struct Clk1;

static META: CheckMeta = CheckMeta {
    id: "CLK-1",
    category: "CLK",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::PinFunctions,
        Need::PartDb,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "usb_tolerance",
            default: 0.0025,
            unit: "",
            doc: "largest clock error of full-speed USB, as a fraction (USB 2.0 section 7.1.11)",
            choices: &[],
        },
        Param {
            name: "can_tolerance",
            default: 0.005,
            unit: "",
            doc: "largest clock error accepted for CAN, as a fraction; a slow bus tolerates more",
            choices: &[],
        },
    ],
};

/// Most parts between a clock source and the MCU: a series resistor, a coupling capacitor
const CLOCK_PARTS_MAX: usize = 3;

/// Most parts between the MCU's USB pins and the connector or hub: series resistors, a choke, a switch
const USB_PARTS_MAX: usize = 4;

/// An interface that needs an accurate clock
struct Interface {
    name: &'static str,
    /// The part database figure with the error of the best internal clock for it
    figure: &'static str,
    tolerance: &'static str,
    in_use: fn(&Ctx, PartId) -> Option<PinId>,
}

static INTERFACES: [Interface; 2] = [
    Interface {
        name: "USB",
        figure: "clock_error_usb",
        tolerance: "usb_tolerance",
        in_use: usb_pin,
    },
    Interface {
        name: "CAN",
        figure: "clock_error_can",
        tolerance: "can_tolerance",
        in_use: can_pin,
    },
];

impl Check for Clk1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The MCUs that use USB (data lines to a connector or IC) or CAN (a line to a transceiver) with nothing that
    /// can clock them on their clock inputs, where the part database gives an internal clock worse than the
    /// interface allows. A part without that figure is not judged: it may run USB from a trimmed internal clock.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for (part, entry) in &cx.part_data().entries {
            if !cx.classes().get(*part).is_programmable() {
                continue;
            }
            let bad: Vec<_> = INTERFACES
                .iter()
                .filter_map(|i| {
                    let figure = entry.data.figures.get(i.figure)?;
                    let error = figure.max?;
                    let limit = cx.param(&META, i.tolerance);
                    (error > limit).then_some((i, figure, error, limit))
                })
                .filter_map(|(i, figure, error, limit)| {
                    Some((i, figure, error, limit, (i.in_use)(cx, *part)?))
                })
                .collect();
            if bad.is_empty() || !lacks_clock(cx, *part) {
                continue;
            }
            let what: Vec<String> = bad
                .iter()
                .map(|(i, _, error, limit, pin)| {
                    format!(
                        "{} at {} needs {} % and the internal clock is off by up to {} %",
                        i.name,
                        shown(b, *pin),
                        percent(*limit),
                        percent(*error)
                    )
                })
                .collect();
            let mut f = cx
                .finding(&META)
                .part(*part)
                .related_pins(bad.iter().map(|(.., pin)| *pin))
                .message(format!(
                    "{} has no crystal or clock source: {}",
                    b.part(*part).designator,
                    what.join("; ")
                ));
            for (i, figure, error, limit, _) in &bad {
                f = f
                    .fact(
                        format!("internal clock error for {}", i.name),
                        format!("{} %", percent(*error)),
                        Provenance::Datasheet {
                            doc: figure.doc.clone(),
                        },
                    )
                    .input(i.figure, *error)
                    .input(i.tolerance, *limit);
            }
            out.push(
                f.fix("a crystal or an oscillator on the MCU's clock input")
                    .build(),
            );
        }
        out
    }
}

/// A fraction in percent, without the noise of the multiplication
fn percent(fraction: f64) -> f64 {
    (fraction * 1e6).round() / 1e4
}

/// The D+ pin of an MCU whose own USB pins reach a connector or an IC's USB pins
pub(super) fn usb_pin(cx: &Ctx, mcu: PartId) -> Option<PinId> {
    let is_dp = |pin: PinId| match functions(cx, pin) {
        Some(signals) => signals.iter().any(|s| s.signal == "DP"),
        None => usb_data(&cx.board().pin(pin).name) == Some(Half::Pos),
    };
    usb_links(cx, Mode::Logic, USB_PARTS_MAX)
        .into_iter()
        .find(|l| l.mcu == mcu && is_dp(l.dp))
        .map(|l| l.dp)
}

/// A CAN pin of an MCU on a transceiver's line
pub(super) fn can_pin(cx: &Ctx, mcu: PartId) -> Option<PinId> {
    can_lines(cx)
        .iter()
        .flat_map(|line| line.controllers.iter().copied())
        .find(|p| cx.board().pin(*p).part == mcu && !can_roles(cx, *p).is_empty())
}

/// Whether a pin takes the part's clock, from a crystal or as a signal
pub(super) fn is_clock_input(cx: &Ctx, pin: PinId) -> bool {
    let by_data = functions(cx, pin).is_some_and(|signals| {
        signals.iter().any(|s| {
            s.peripheral == "RCC"
                && matches!(
                    s.signal.as_str(),
                    "OSC_IN" | "OSC32_IN" | "OSCX_IN" | "CK_IN"
                )
        })
    });
    by_data || matches!(cx.pins().what(pin), Some(PinUse::CrystalIn))
}

/// Whether the part's clock inputs are drawn and none has a clock source. A 32 kHz crystal counts as one: some
/// parts trim an internal clock by it.
fn lacks_clock(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let inputs: Vec<PinId> = b
        .part(part)
        .pins
        .iter()
        .copied()
        .filter(|p| is_clock_input(cx, *p))
        .collect();
    let clocked = |pin: &PinId| {
        b.pin(*pin)
            .net
            .into_iter()
            .flat_map(|net| reached(cx, net, Mode::Ac, CLOCK_PARTS_MAX))
            .any(|net| has_source(cx, net, part))
    };
    !inputs.is_empty() && !inputs.iter().any(clocked)
}

/// Whether something on a net may clock the part: a crystal, an oscillator, a connector, another programmable part,
/// or an IC's pin that is a clock output or named as a clock
fn has_source(cx: &Ctx, net: NetId, part: PartId) -> bool {
    let b = cx.board();
    let names_clock = |name: &str| {
        let name = base(name).to_uppercase();
        ["CLK", "OSC", "XTAL", "XOUT", "MCO"]
            .iter()
            .any(|w| name.contains(w))
    };
    net_pins(b, net).any(|p| {
        let pin = b.pin(p);
        let class = cx.classes().get(pin.part);
        let clock_pin = || {
            matches!(
                cx.pins().what(p),
                Some(PinUse::ClockOut | PinUse::CrystalOut)
            ) || names_clock(&pin.name)
                || names_clock(&b.net(net).name)
        };
        pin.part != part
            && cx.fitted(pin.part)
            && (matches!(class, PartClass::Crystal | PartClass::Oscillator)
                || class.is_connector()
                || class.is_programmable()
                || (class.is_ic() && clock_pin()))
    })
}

inventory::submit!(Registered(&Clk1));

#[cfg(test)]
mod tests {
    #[test]
    fn usb_and_can_without_a_crystal() {
        // U1 runs USB, U3 CAN with its crystal not fitted. U2 has a crystal, U4 an oscillator behind R1, U5 no USB or
        // CAN in use, and the data of U6 gives no clock error: it may run USB from its internal clock
        let found = crate::testing::fingerprints(&super::Clk1, "clk-1_usb_can_without_crystal");
        assert_eq!(found, ["CLK-1:part U1", "CLK-1:part U3"], "{found:?}");
    }
}
