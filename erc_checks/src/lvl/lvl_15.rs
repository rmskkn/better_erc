//! `LVL-15` Single-MOSFET level shifter on a fast push-pull line

use super::auto_direction::{is_named, pulls};
use super::signal_direction::{Flow, Signal};
use crate::meta::*;
use crate::ser::spi_lines::{SpiSlave, spi_slaves};
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse, TransistorPins};
use erc_analysis::value::format_si;
use erc_model::class::Channel;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Lvl15;

static META: CheckMeta = CheckMeta {
    id: "LVL-15",
    category: "LVL",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "rise_time_max",
            default: 100e-9,
            unit: "s",
            doc: "the longest rise time of a fast line, from 10 % to 90 %",
            choices: &[],
        },
        Param {
            name: "line_capacitance",
            default: 20e-12,
            unit: "F",
            doc: "the capacitance of the line, its pins and the MOSFET, beside the capacitors on it",
            choices: &[],
        },
        Param {
            name: "series_max",
            default: 1000.0,
            unit: "ohm",
            doc: "the largest series resistor a signal is followed through",
            choices: &[],
        },
    ],
};

/// Words of net names for a line faster than a pull-up follows
const FAST: &[(&[&str], &str)] = &[
    (
        &["SCK", "SCLK", "MOSI", "MISO", "COPI", "CIPO", "SPICLK"],
        "SPI",
    ),
    (&["SWCLK", "SWDCLK", "SWDIO", "TCK"], "debug port"),
    (&["WS2812", "WS2812B", "SK6812", "NEOPIXEL"], "LED data"),
];

/// Pin names of an SPI slave's data input
const SPI_INPUTS: &[&str] = &["MOSI", "COPI", "SIMO", "SDI", "DIN", "DI", "SI"];

/// Pin names of the data input of an LED with a controller inside
const LED_INPUTS: &[&str] = &["DIN", "DI"];

/// A MOSFET with its gate held at a rail and a signal on its source and drain
struct Shifter {
    part: PartId,
    /// Source and drain
    sides: [(PinId, Signal); 2],
}

/// What makes a line a fast one
struct Fast {
    what: &'static str,
    source: Provenance,
    /// The pin that shows it, when one does
    pin: Option<PinId>,
}

/// A pull-up that is too slow for the line
struct Slow {
    pin: PinId,
    net: NetId,
    resistors: Vec<PartId>,
    ohms: f64,
    farads: f64,
    seconds: f64,
}

impl Check for Lvl15 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The N-channel MOSFETs that translate a level (gate at a rail, a signal on the source, a pull-up on the
    /// drain) on a line known to be fast, by the rise time that the pull-up and the line's capacitance give the end
    /// that listens. Without a known direction both ends must be too slow.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let slaves = spi_slaves(cx);
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            if !matches!(
                cx.classes().get(part),
                PartClass::Mosfet {
                    channel: None | Some(Channel::N)
                }
            ) {
                continue;
            }
            for pins in cx.pins().transistors(cx.view(), part) {
                let found = shifter(cx, part, &pins).and_then(|shifter| {
                    let fast = fast(cx, &shifter, &slaves)?;
                    let slow = slow(cx, &shifter)?;
                    Some(finding(cx, part, &fast, &slow))
                });
                out.extend(found);
            }
        }
        out
    }
}

/// The transistor as a level shifter; `None` for any other use, and on an open-drain line
fn shifter(cx: &Ctx, part: PartId, pins: &TransistorPins) -> Option<Shifter> {
    let series_max = cx.param(&META, "series_max");
    let (source, drain) = (*pins.source.first()?, *pins.drain.first()?);
    let gate = gate_volts(cx, pins.control)?;
    let sides = [
        (source, Signal::at(cx, source, series_max)?),
        (drain, Signal::at(cx, drain, series_max)?),
    ];
    let drain_up = pull_ups(cx, &sides[1].1);
    let tree = cx.power_tree();
    let translates = !drain_up.is_empty()
        && drain_up
            .iter()
            .all(|(_, _, to)| tree.volts(*to).is_some_and(|v| v >= gate * 0.95));
    let i2c: BTreeSet<NetId> = cx
        .i2c()
        .buses
        .iter()
        .flat_map(|bus| [bus.scl, bus.sda])
        .collect();
    let open_drain = sides
        .iter()
        .flat_map(|(_, signal)| &signal.nets)
        .any(|net| i2c.contains(net) || has_open_drain(cx, *net));
    (translates && !open_drain).then_some(Shifter { part, sides })
}

/// The voltage of the rail a gate is on, directly or through a resistor, when nothing else can drive it
fn gate_volts(cx: &Ctx, gate: PinId) -> Option<f64> {
    let net = cx.board().pin(gate).net?;
    if cx.power().is_ground(net) {
        return None;
    }
    if cx.power().is_rail(net) {
        return cx.power_tree().volts(net);
    }
    let driven = net_pins(cx.board(), net).any(|p| {
        let part = cx.board().pin(p).part;
        let class = cx.classes().get(part);
        cx.fitted(part)
            && !class.is_mosfet()
            && !class.is_resistor()
            && !class.is_capacitor()
            && class != PartClass::TestPoint
    });
    let to: Vec<NetId> = pulls(cx, &[net]).into_iter().map(|(_, _, to)| to).collect();
    match to.as_slice() {
        [rail] if !driven && cx.power().is_rail(*rail) => cx.power_tree().volts(*rail),
        _ => None,
    }
}

fn has_open_drain(cx: &Ctx, net: NetId) -> bool {
    net_pins(cx.board(), net)
        .any(|p| cx.fitted(cx.board().pin(p).part) && cx.pins().drive(p) == Some(Drive::OpenDrain))
}

fn pull_ups(cx: &Ctx, signal: &Signal) -> Vec<(PartId, f64, NetId)> {
    pulls(cx, &signal.nets)
        .into_iter()
        .filter(|(_, _, to)| cx.power().is_rail(*to))
        .collect()
}

/// Whether one of a pin's functions has one of these names
fn pin_named(cx: &Ctx, pin: PinId, names: &[&str]) -> bool {
    cx.board()
        .pin(pin)
        .name
        .to_uppercase()
        .split(['/', '(', ')'])
        .any(|function| names.contains(&function))
}

/// Whether a pin is the data input of an LED with a controller inside
fn is_led_data(cx: &Ctx, pin: PinId) -> bool {
    cx.classes().get(cx.board().pin(pin).part).is_led() && pin_named(cx, pin, LED_INPUTS)
}

/// The pins of fitted parts on both ends of a shifter
fn line_pins(cx: &Ctx, shifter: &Shifter) -> Vec<PinId> {
    let b = cx.board();
    shifter
        .sides
        .iter()
        .flat_map(|(_, signal)| &signal.nets)
        .flat_map(|net| net_pins(b, *net))
        .filter(|p| b.pin(*p).part != shifter.part && cx.fitted(b.pin(*p).part))
        .collect()
}

fn fast(cx: &Ctx, shifter: &Shifter, slaves: &[SpiSlave]) -> Option<Fast> {
    let b = cx.board();
    let shown = line_pins(cx, shifter).into_iter().find_map(|pin| {
        let on_spi = slaves.iter().any(|slave| {
            slave.part == b.pin(pin).part
                && (slave.clocks.contains(&pin)
                    || slave.outputs.contains(&pin)
                    || pin_named(cx, pin, SPI_INPUTS))
        });
        let clock = matches!(
            cx.pins().what(pin),
            Some(PinUse::ClockIn | PinUse::ClockOut)
        );
        let what = if is_led_data(cx, pin) {
            "LED data"
        } else if on_spi {
            "SPI"
        } else if clock {
            "clock"
        } else {
            return None;
        };
        Some((what, pin))
    });
    if let Some((what, pin)) = shown {
        return Some(Fast {
            what,
            source: Provenance::Derived {
                rule: format!("pin {} on the line", pin_list(cx, &[pin])),
            },
            pin: Some(pin),
        });
    }
    let nets = || shifter.sides.iter().flat_map(|(_, signal)| &signal.nets);
    let &(_, what) = FAST
        .iter()
        .find(|(words, _)| nets().any(|net| is_named(cx, *net, words)))?;
    Some(Fast {
        what,
        source: Provenance::Derived {
            rule: "the function in the net's name".into(),
        },
        pin: None,
    })
}

/// The end of a line that listens, or both without a known direction
fn listening<'s>(cx: &Ctx, shifter: &'s Shifter) -> Vec<&'s (PinId, Signal)> {
    let b = cx.board();
    let [source, drain] = &shifter.sides;
    let listens = |signal: &Signal| {
        let led = signal
            .nets
            .iter()
            .flat_map(|net| net_pins(b, *net))
            .any(|p| is_led_data(cx, p));
        led || !signal.ends.is_empty() && signal.is_undriven(cx)
    };
    let drives = |signal: &Signal| signal.ends.iter().any(|e| e.flow == Some(Flow::Drives));
    if listens(&drain.1) || drives(&source.1) {
        vec![drain]
    } else if listens(&source.1) || drives(&drain.1) {
        vec![source]
    } else {
        vec![source, drain]
    }
}

/// The pull-up that is too slow, the faster of two when the direction is not known. `None` when an end that may
/// listen is fast enough or has no pull-up.
fn slow(cx: &Ctx, shifter: &Shifter) -> Option<Slow> {
    let ends: Option<Vec<Slow>> = listening(cx, shifter)
        .into_iter()
        .map(|(pin, signal)| rise(cx, *pin, signal))
        .collect();
    let fastest = ends?
        .into_iter()
        .min_by(|a, b| a.seconds.total_cmp(&b.seconds))?;
    (fastest.seconds > cx.param(&META, "rise_time_max")).then_some(fastest)
}

/// The rise time of one end, which its pull-ups alone finish
fn rise(cx: &Ctx, pin: PinId, signal: &Signal) -> Option<Slow> {
    /// Time constants from 10 % to 90 % of an exponential edge: ln 9
    const EDGE: f64 = 2.197;
    let up = pull_ups(cx, signal);
    if up.is_empty() {
        return None;
    }
    let ohms = 1.0 / up.iter().map(|(_, ohms, _)| 1.0 / ohms).sum::<f64>();
    let fitted: f64 = signal
        .nets
        .iter()
        .flat_map(|net| {
            cx.conduction()
                .edges_at(*net)
                .filter(move |edge| cx.power().is_power_net(edge.far(*net)))
        })
        .filter_map(|edge| match edge.element {
            Element::Capacitor(farads) => farads,
            _ => None,
        })
        .sum();
    let farads = fitted + cx.param(&META, "line_capacitance");
    Some(Slow {
        pin,
        net: cx.board().pin(pin).net?,
        resistors: up.iter().map(|(part, _, _)| *part).collect(),
        ohms,
        farads,
        seconds: EDGE * ohms * farads,
    })
}

fn finding(cx: &Ctx, part: PartId, fast: &Fast, slow: &Slow) -> Finding {
    let b = cx.board();
    let limit = cx.param(&META, "rise_time_max");
    cx.finding(&META)
        .part(part)
        .net(slow.net)
        .related_parts(slow.resistors.iter().copied())
        .related_pins([slow.pin])
        .related_pins(fast.pin)
        .message(format!(
            "MOSFET {} shifts the level of a fast line ({}), and only {} ({}) raises {}: about {:.0} ns from 10 % to 90 %, more than {:.0} ns",
            b.part(part).designator,
            fast.what,
            designators(cx, slow.resistors.iter().copied()),
            format_si(slow.ohms, Unit::Ohm),
            b.net(slow.net).name,
            slow.seconds * 1e9,
            limit * 1e9,
        ))
        .fact("signal", fast.what, fast.source.clone())
        .fact(
            "line capacitance",
            format_si(slow.farads, Unit::Farad),
            Provenance::Assumed {
                rule: "LVL-15.line_capacitance and the capacitors on the line".into(),
            },
        )
        .input("ohms", slow.ohms)
        .input("farads", slow.farads)
        .input("rise_time_max", limit)
        .fix("a buffer on the higher supply with TTL inputs, or a translator with a direction pin or fixed directions")
        .build()
}

inventory::submit!(Registered(&Lvl15));

#[cfg(test)]
mod tests {
    #[test]
    fn mosfets_on_fast_lines() {
        // Q1 on the clock of an SPI flash and Q2 on LED data, each with 10 kΩ, and both halves
        // of Q8, whose gates are on one rail. Right: Q3 (1 kΩ on SPI), Q4 (a reset
        // line), Q5 and Q6 (I2C), Q7 (a switch whose gate a GPIO drives)
        let found = crate::testing::fingerprints(&super::Lvl15, "lvl-15_mosfet_on_fast_lines");
        assert_eq!(
            found,
            [
                "LVL-15:net /DUAL_CLK_5V|part Q8",
                "LVL-15:net /DUAL_MOSI_5V|part Q8",
                "LVL-15:net /FLASH_CLK|part Q1",
                "LVL-15:net /LED_DATA|part Q2"
            ],
            "{found:?}"
        );
    }
}
