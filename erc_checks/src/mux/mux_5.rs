//! `MUX-5` Debug pins (SWDIO, SWCLK, JTAG) reused as GPIO

use super::mux_pins::{reached, shown};
use crate::dbg::debug_pins::{DebugLine, DebugPort};
use crate::dbg::{pins_with, programmable, reached as reached_by_probe};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Mode;
use erc_analysis::graph::{net_degree, net_pins};
use erc_analysis::names::{Interface, interface_signals};
use erc_analysis::pin_name::{PinFunction, functions};
use erc_analysis::pins::PinUse;
use erc_model::part_data::ResetRole;
use erc_model::{NetId, PartId, PinId, Provenance};

pub struct Mux5;

static META: CheckMeta = CheckMeta {
    id: "MUX-5",
    category: "MUX",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &["DBG-1"],
    params: &[],
};

/// Most parts between the debug pin and what it works: a series, base or LED resistor
const SERIES_MAX: usize = 1;

/// Why a debug pin counts as taken by the application
struct Taken {
    /// `drives LED D1`
    text: String,
    parts: Vec<PartId>,
    pins: Vec<PinId>,
    source: Provenance,
}

impl Check for Mux5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The SWDIO and SWCLK pins of an MCU, the four JTAG pins of one without SWD, that are ports the firmware can
    /// take, and that work something of the application: an LED, a transistor, a control pin, an I2C or UART pin of
    /// another IC, or whose chosen alternate is another peripheral's. One level lower where a probe reaches the
    /// reset pin, since it can then still attach under reset.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for part in programmable(cx) {
            let Some(port) = DebugPort::of(cx, part) else {
                continue;
            };
            let reset_reached = reached_by_probe(cx, &reset_pins(cx, part));
            for (pin, line) in &port.pins {
                let needed = match line {
                    DebugLine::Data | DebugLine::Clock => true,
                    DebugLine::Tdi | DebugLine::Tdo => !port.swd,
                    DebugLine::Trst => false,
                };
                let Some(net) = b.pin(*pin).net else { continue };
                if !needed || !is_port(cx, *pin) || cx.power().is_power_net(net) {
                    continue;
                }
                let Some(taken) = other_alternate(cx, *pin, net).or_else(|| load(cx, *pin, net))
                else {
                    continue;
                };
                let lost = if reset_reached {
                    "a probe can attach under reset only"
                } else {
                    "no probe can attach, and none reaches its reset"
                };
                let mut f = cx
                    .finding(&META)
                    .pin(*pin)
                    .net(net)
                    .related_parts(taken.parts)
                    .related_pins(taken.pins)
                    .message(format!(
                        "debug pin {} {}: once the firmware takes the pin, {lost}",
                        shown(b, *pin),
                        taken.text
                    ))
                    .fact(
                        format!("{} use", b.pin_name(*pin)),
                        &taken.text,
                        taken.source,
                    )
                    .fix("move the signal to another pin; if the pin must be shared, a weak load on it, and the reset pin on the debug connector");
                if reset_reached {
                    f = f.severity(Severity::Warning);
                }
                out.push(f.build());
            }
        }
        out
    }
}

/// The reset inputs of a part, by the vendor's data or their names
fn reset_pins(cx: &Ctx, part: PartId) -> Vec<PinId> {
    let mut pins = pins_with(cx, part, PinFunction::Reset);
    pins.extend(
        cx.board()
            .part(part)
            .pins
            .iter()
            .filter(|pin| cx.mcu_pins().at_reset(**pin).contains(&ResetRole::Reset)),
    );
    pins
}

/// Whether the firmware can take the pin for something else: a GPIO, not a dedicated debug pin
fn is_port(cx: &Ctx, pin: PinId) -> bool {
    cx.mcu_pins().pins.contains_key(&pin) || cx.pins().what(pin) == Some(PinUse::Gpio)
}

/// The alternate chosen in the schematic is a signal of another peripheral (`USART2_TX` on SWCLK)
fn other_alternate(cx: &Ctx, pin: PinId, net: NetId) -> Option<Taken> {
    let b = cx.board();
    let alt = b.pin(pin).alt.as_deref()?;
    let debug = functions(alt).iter().any(|f| f.function.is_debug());
    if debug || net_degree(b, net) < 2 {
        return None;
    }
    let signal = alt.split('/').map(str::trim).find(|f| {
        f.split_once('_').is_some_and(|(peripheral, _)| {
            peripheral.starts_with(|c: char| c.is_ascii_uppercase())
                && !matches!(peripheral, "SYS" | "DEBUG")
        })
    })?;
    Some(Taken {
        text: format!("is set to {signal}"),
        parts: Vec::new(),
        pins: Vec::new(),
        source: Provenance::Derived {
            rule: "alternate function chosen in the schematic".into(),
        },
    })
}

/// What on the pin's net, or behind one resistor, only the application works. Connectors, switches of a debug
/// path, other processors and pins of unknown use are none.
fn load(cx: &Ctx, pin: PinId, net: NetId) -> Option<Taken> {
    let b = cx.board();
    let own = b.pin(pin).part;
    reached(cx, net, Mode::Dc, SERIES_MAX)
        .into_iter()
        .flat_map(|n| net_pins(b, n))
        .find_map(|p| {
            let part = b.pin(p).part;
            let class = cx.classes().get(part);
            if part == own || !cx.fitted(part) || class.is_programmable() {
                return None;
            }
            if class.is_led() {
                return Some(Taken {
                    text: format!("drives LED {}", b.part(part).designator),
                    parts: vec![part],
                    pins: Vec::new(),
                    source: cx.classes().fact(part).source.clone(),
                });
            }
            let what = cx.pins().get(p)?.what.as_ref()?;
            let works = if class.is_transistor() {
                matches!(what.value, PinUse::Gate | PinUse::Base)
            } else {
                class.is_ic() && (is_control(what.value) || on_bus(&b.pin(p).name))
            };
            works.then(|| Taken {
                text: format!("goes to {}", shown(b, p)),
                parts: Vec::new(),
                pins: vec![p],
                source: what.source.clone(),
            })
        })
}

/// A pin that a controller works, or reads, as part of the application
fn is_control(what: PinUse) -> bool {
    matches!(
        what,
        PinUse::Enable { .. }
            | PinUse::OutputEnable { .. }
            | PinUse::Reset { .. }
            | PinUse::ChipSelect { .. }
            | PinUse::WriteProtect { .. }
            | PinUse::Hold { .. }
            | PinUse::Standby { .. }
            | PinUse::PowerGood
            | PinUse::Interrupt
            | PinUse::Mode
            | PinUse::Direction
    )
}

/// An I2C or UART pin. The SPI pins of a USB bridge may be a debug probe's.
fn on_bus(name: &str) -> bool {
    interface_signals([name])
        .iter()
        .any(|s| matches!(s.interface(), Interface::I2c | Interface::Uart))
}

inventory::submit!(Registered(&Mux5));

#[cfg(test)]
mod tests {
    #[test]
    fn debug_pins_taken() {
        // U1: an LED on SWDIO and a transistor on SWCLK, its reset on no header. U2: an I2C sensor on both, its
        // reset on J2. Right: U3 (header, pull-down, analog switch), U4 (SWD on a header, JTAG pins as GPIO)
        let found = crate::testing::fingerprints(&super::Mux5, "mux-5_debug_pins_reused");
        assert_eq!(
            found,
            [
                "MUX-5:net /CTRL|pin U1.36",
                "MUX-5:net /I2C_SCL|pin U2.35",
                "MUX-5:net /I2C_SDA|pin U2.36",
                "MUX-5:net /STATUS|pin U1.35",
            ],
            "{found:?}"
        );
    }
}
