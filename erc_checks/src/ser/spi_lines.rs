//! SPI slaves by their pin names, and what holds one of their control pins while no firmware runs. Shared by
//! `SER-18`, `SER-19`, `MEM-4` and `MEM-11`.

use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::mem::line_nets;
use crate::usb::connected;
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::part_data::{ResetState, WhenOpen};
use erc_model::{Fact, NetId, PartClass, PartId, PinId, Provenance};

/// A part another one selects on an SPI bus
pub(crate) struct SpiSlave {
    pub part: PartId,
    /// Its active-low chip selects
    pub selects: Vec<PinId>,
    pub clocks: Vec<PinId>,
    /// The pins it takes data on
    pub inputs: Vec<PinId>,
    /// The pins it answers on
    pub outputs: Vec<PinId>,
}

/// The names of a pin's functions without marks and separators: `DO/IO_{1}` is `DO` and `IO1`
fn functions(name: &str) -> Vec<String> {
    name.split(['/', '(', ')'])
        .map(|f| {
            f.chars()
                .filter(char::is_ascii_alphanumeric)
                .map(|c| c.to_ascii_uppercase())
                .collect::<String>()
        })
        .filter(|f| !f.is_empty())
        .collect()
}

fn named(cx: &Ctx, part: PartId, names: &[&str]) -> Vec<PinId> {
    let b = cx.board();
    b.part(part)
        .pins
        .iter()
        .copied()
        .filter(|p| {
            functions(&b.pin(*p).name)
                .iter()
                .any(|f| names.contains(&f.as_str()))
        })
        .collect()
}

/// The SPI side of a fitted IC that runs no firmware: an active-low chip select beside a clock and a data pin
pub(crate) fn spi_slave(cx: &Ctx, part: PartId) -> Option<SpiSlave> {
    let class = cx.classes().get(part);
    if !class.is_ic() || class.is_programmable() {
        return None;
    }
    let selects: Vec<PinId> = cx
        .pins()
        .of_part(cx.view(), part, |u| {
            u == PinUse::ChipSelect { active_low: true }
        })
        .collect();
    let mut clocks = named(cx, part, &["SCK", "SCLK", "CLK", "SPC"]);
    let outputs = named(
        cx,
        part,
        &["MISO", "CIPO", "SOMI", "SDO", "DOUT", "DO", "SO"],
    );
    let inputs = named(
        cx,
        part,
        &[
            "MOSI", "COPI", "SIMO", "SDI", "DIN", "DI", "SI", "SDIO", "SIO0",
        ],
    );
    // `SCL` is an SPI clock on a part with a data input and output of their own and no `SDA`
    if clocks.is_empty()
        && !inputs.is_empty()
        && !outputs.is_empty()
        && named(cx, part, &["SDA"]).is_empty()
    {
        clocks = named(cx, part, &["SCL"]);
    }
    let data = !outputs.is_empty() || !inputs.is_empty();
    let spi = !selects.is_empty() && !clocks.is_empty() && data;
    spi.then_some(SpiSlave {
        part,
        selects,
        clocks,
        inputs,
        outputs,
    })
}

/// The SPI slaves of the board, in part order
pub(crate) fn spi_slaves(cx: &Ctx) -> Vec<SpiSlave> {
    cx.view()
        .fitted_components()
        .filter_map(|p| spi_slave(cx, p))
        .collect()
}

/// What sets the level of a control pin
pub(crate) enum Holder {
    /// A rail, a pull, or something whose level is not known here
    Settled,
    /// Only these GPIOs, which nothing drives until firmware sets them
    Firmware(Vec<PinId>),
    /// Nothing on the board
    Open,
}

/// What sets the level of `pin`, on its net and one series part away
pub(crate) fn holder(cx: &Ctx, pin: PinId) -> Holder {
    let b = cx.board();
    let power = cx.power();
    let Some(net) = connected(cx, pin) else {
        return Holder::Open;
    };
    if power.is_power_net(net) {
        return Holder::Settled;
    }
    let lines = line_nets(cx, net);
    let followed = lines
        .iter()
        .flat_map(|line| {
            cx.conduction()
                .edges_at(*line)
                .map(move |e| (e, e.far(*line)))
        })
        .any(|(edge, far)| {
            let idle = match edge.element {
                Element::Capacitor(_) | Element::Clamp | Element::Coupled => true,
                // A clamp diode to a rail or ground
                Element::Diode | Element::Zener | Element::BodyDiode => power.is_power_net(far),
                _ => false,
            };
            !idle && !lines.contains(&far)
        });
    if followed {
        return Holder::Settled;
    }
    let mut firmware = Vec::new();
    let mut off_board = false;
    for other in lines.iter().flat_map(|n| net_pins(b, *n)) {
        let part = b.pin(other).part;
        let class = cx.classes().get(part);
        if other == pin || !cx.fitted(part) {
            continue;
        }
        if class.is_connector() {
            off_board = true;
            continue;
        }
        let listens = cx.pins().drive(other) == Some(Drive::Input)
            || matches!(class, PartClass::Memory { .. });
        if listens || !(class.is_ic() || class == PartClass::Unknown) {
            continue;
        }
        if !undriven_at_reset(cx, other, class) {
            return Holder::Settled;
        }
        firmware.push(other);
    }
    if !firmware.is_empty() {
        Holder::Firmware(firmware)
    } else if off_board {
        Holder::Settled
    } else {
        Holder::Open
    }
}

/// Whether a pin is a controller's GPIO that neither drives nor pulls until firmware sets it, as far as known
fn undriven_at_reset(cx: &Ctx, pin: PinId, class: PartClass) -> bool {
    matches!(class, PartClass::Mcu | PartClass::Soc)
        && cx.pins().what(pin) == Some(PinUse::Gpio)
        && cx.pins().get(pin).is_some_and(|p| {
            let state = p.reset.as_ref().map(|r| r.value);
            p.pull.is_none()
                && p.drive.as_ref().map(|d| d.value) != Some(Drive::PushPull)
                && matches!(state, None | Some(ResetState::HighZ | ResetState::Analog))
        })
}

/// The part data's statement that `pin` must not be left open, for a pin without a pull inside the part
pub(crate) fn must_be_set<'c>(cx: &'c Ctx, pin: PinId) -> Option<&'c Fact<WhenOpen>> {
    let model = cx.pins().get(pin)?;
    model
        .when_open
        .as_ref()
        .filter(|open| open.value == WhenOpen::Forbidden && model.pull.is_none())
}

/// Adds what the part data says of each open pin
pub(crate) fn open_facts<'c, 'a>(
    cx: &Ctx,
    f: FindingBuilder<'c, 'a>,
    pins: &[PinId],
) -> FindingBuilder<'c, 'a> {
    pins.iter().fold(f, |f, pin| match must_be_set(cx, *pin) {
        Some(open) => {
            let doc = open.note.as_deref().unwrap_or("part data");
            f.fact(
                cx.board().pin_name(*pin),
                format!("may not be left open ({doc})"),
                open.source.clone(),
            )
        }
        None => f,
    })
}

/// Adds that the GPIOs `hosts` set no level in reset: from the part data, else as an assumption
pub(crate) fn reset_facts<'c, 'a>(
    cx: &Ctx,
    f: FindingBuilder<'c, 'a>,
    hosts: &[PinId],
) -> FindingBuilder<'c, 'a> {
    hosts.iter().fold(f, |f, host| {
        let reset = cx.pins().get(*host).and_then(|p| p.reset.as_ref());
        let source = reset.map_or_else(
            || Provenance::Assumed {
                rule: "a GPIO is an input from reset until firmware sets it".into(),
            },
            |r| r.source.clone(),
        );
        f.fact(cx.board().pin_name(*host), "not driven in reset", source)
    })
}

/// The nets of `pins` with the nets one series part away, power nets left out
pub(crate) fn signal_lines(cx: &Ctx, pins: &[PinId]) -> Vec<NetId> {
    pins.iter()
        .filter_map(|p| connected(cx, *p))
        .filter(|n| !cx.power().is_power_net(*n))
        .flat_map(|n| line_nets(cx, n))
        .collect()
}
