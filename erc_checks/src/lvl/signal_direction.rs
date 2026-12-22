//! Which pins on a net certainly drive it and which certainly only listen, for a translator or isolator channel to
//! be compared with. Shared by `LVL-5`, `LVL-11`, `LVL-12`, `LVL-14` and `LVL-15`.
//!
//! The direction is the pin's drive on an ordinary IC. A controller's pin goes both ways, so it counts only where
//! its net's name states one function (`TX`, `RX`, `MOSI`, `MISO`) that the vendor's pin data gives the pin without
//! the opposite one.

use super::control_pins::{always_on, is_passive};
use crate::Ctx;
use crate::text::pin_list;
use erc_analysis::conduction::{Element, Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::names::base;
use erc_analysis::pins::{Drive, PinUse};
use erc_model::part_data::McuPin;
use erc_model::{NetId, NetKind, PartId, PinId, Provenance};

/// What a pin certainly does to its net
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Flow {
    Drives,
    Listens,
}

/// A pin that is not a passive part's
#[derive(Clone, Debug)]
pub(super) struct End {
    pub pin: PinId,
    /// `None` when it could be either
    pub flow: Option<Flow>,
    /// The function of a controller's pin
    pub function: Option<&'static str>,
}

impl End {
    /// Where the pin's direction is known from
    pub fn source(&self, cx: &Ctx) -> Provenance {
        if self.function.is_some() {
            return Provenance::Derived {
                rule: "the function in the net's name, one the vendor's pin data gives the pin"
                    .into(),
            };
        }
        cx.pins()
            .get(self.pin)
            .and_then(|p| p.drive.as_ref())
            .map_or_else(
                || Provenance::Derived {
                    rule: "the pin's drive".into(),
                },
                |d| d.source.clone(),
            )
    }
}

/// A function of a controller's pin by the words of net names
struct Function {
    words: &'static [&'static str],
    signal: &'static str,
    opposite: &'static str,
    peripherals: &'static [&'static str],
    flow: Flow,
}

const SERIAL: &[&str] = &["USART", "UART", "LPUART", "FDCAN", "CAN"];

const FUNCTIONS: &[Function] = &[
    Function {
        words: &["TX", "TXD"],
        signal: "TX",
        opposite: "RX",
        peripherals: SERIAL,
        flow: Flow::Drives,
    },
    Function {
        words: &["RX", "RXD"],
        signal: "RX",
        opposite: "TX",
        peripherals: SERIAL,
        flow: Flow::Listens,
    },
    Function {
        words: &["MOSI", "COPI"],
        signal: "MOSI",
        opposite: "MISO",
        peripherals: &["SPI"],
        flow: Flow::Drives,
    },
    Function {
        words: &["MISO", "CIPO"],
        signal: "MISO",
        opposite: "MOSI",
        peripherals: &["SPI"],
        flow: Flow::Listens,
    },
];

/// The one function a net's name and the pin data agree on
fn function(cx: &Ctx, pin: PinId, mcu: &McuPin) -> Option<&'static Function> {
    let b = cx.board();
    let net = b.net(b.pin(pin).net?);
    if net.kind != NetKind::Named {
        return None;
    }
    let name = base(&net.name).to_uppercase();
    let words: Vec<&str> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(|w| w.trim_end_matches(|c: char| c.is_ascii_digit()))
        .collect();
    let mut named = FUNCTIONS
        .iter()
        .filter(|f| words.iter().any(|w| f.words.contains(w)));
    let found = named.next().filter(|_| named.next().is_none())?;
    let has = |signal: &str| {
        mcu.signals.iter().any(|s| {
            s.signal == signal
                && found
                    .peripherals
                    .iter()
                    .any(|p| s.peripheral.starts_with(p))
        })
    };
    (has(found.signal) && !has(found.opposite)).then_some(found)
}

/// Whether a part lets go of its outputs at times: selected by a chip select, or not enabled all the time
fn lets_go(cx: &Ctx, part: PartId) -> bool {
    let selected = cx
        .pins()
        .of_part(cx.view(), part, |u| matches!(u, PinUse::ChipSelect { .. }))
        .next()
        .is_some();
    selected || !always_on(cx, part)
}

/// What a fitted part's pin is on its net; `None` for a passive part's
fn end(cx: &Ctx, pin: PinId) -> Option<End> {
    let part = cx.board().pin(pin).part;
    let class = cx.classes().get(part);
    if !cx.fitted(part) || is_passive(class) {
        return None;
    }
    if let Some(mcu) = cx.mcu_pins().pins.get(&pin) {
        let found = function(cx, pin, mcu);
        return Some(End {
            pin,
            flow: found.map(|f| f.flow),
            function: found.map(|f| f.signal),
        });
    }
    let flow = match cx.pins().drive(pin) {
        Some(Drive::Input) if class.is_ic() || class.is_transistor() => Some(Flow::Listens),
        Some(Drive::PushPull)
            if class.is_ic() && !class.is_programmable() && !lets_go(cx, part) =>
        {
            Some(Flow::Drives)
        }
        _ => None,
    };
    Some(End {
        pin,
        flow,
        function: None,
    })
}

/// The net with those that small series resistors, ferrites and net ties make one signal with it
fn signal_nets(cx: &Ctx, net: NetId, series_max: f64) -> Vec<NetId> {
    let graph = cx.conduction();
    let power = cx.power();
    let limits = Limits {
        parts_max: 2,
        stop_at_power: true,
    };
    let joined = graph
        .reach(power, net, Mode::Dc, limits)
        .into_iter()
        .filter(|path| {
            !power.is_power_net(path.end)
                && path.edges.iter().all(|i| match graph.edges[*i].element {
                    Element::Resistor(ohms) => ohms.is_some_and(|r| r <= series_max),
                    Element::Ferrite | Element::Short => true,
                    _ => false,
                })
        })
        .map(|path| path.end);
    std::iter::once(net).chain(joined).collect()
}

/// Whether a part on the nets leads to another signal that could drive them: a larger resistor, a diode
fn leads_on(cx: &Ctx, nets: &[NetId]) -> bool {
    let graph = cx.conduction();
    nets.iter().any(|net| {
        graph.edges_at(*net).any(|e| {
            let far = e.far(*net);
            let conducts = matches!(
                e.element,
                Element::Resistor(_)
                    | Element::Inductor
                    | Element::Ferrite
                    | Element::Short
                    | Element::Fuse
                    | Element::Diode
                    | Element::Zener
            );
            conducts && !nets.contains(&far) && !cx.power().is_power_net(far)
        })
    })
}

/// The signal at a pin: its nets, and what the other pins on them do
#[derive(Clone, Debug)]
pub(super) struct Signal {
    pub nets: Vec<NetId>,
    pub ends: Vec<End>,
}

impl Signal {
    /// The signal at `pin`, the pins of its own part left out; `None` on a rail or ground, or on no net
    pub fn at(cx: &Ctx, pin: PinId, series_max: f64) -> Option<Signal> {
        let b = cx.board();
        let own = b.pin(pin);
        let net = own.net.filter(|n| !cx.power().is_power_net(*n))?;
        let nets = signal_nets(cx, net, series_max);
        let ends = nets
            .iter()
            .flat_map(|n| net_pins(b, *n))
            .filter(|p| b.pin(*p).part != own.part)
            .filter_map(|p| end(cx, p))
            .collect();
        Some(Signal { nets, ends })
    }

    /// Whether nothing on the signal could drive it
    pub fn is_undriven(&self, cx: &Ctx) -> bool {
        self.ends.iter().all(|e| e.flow == Some(Flow::Listens)) && !leads_on(cx, &self.nets)
    }
}

/// The pin that proves a channel end wrong: another driver on the net of an output, or, on the net of an input, a
/// controller's own input when nothing there could drive
pub(super) fn against(cx: &Ctx, pin: PinId, output: bool, series_max: f64) -> Option<End> {
    let signal = Signal::at(cx, pin, series_max)?;
    if output {
        return signal
            .ends
            .into_iter()
            .find(|e| e.flow == Some(Flow::Drives));
    }
    let undriven = signal.is_undriven(cx);
    signal
        .ends
        .into_iter()
        .find(|e| undriven && e.function.is_some())
}

/// A channel end that faces the wrong way, with the pin that proves it
pub(super) struct Wrong {
    pub pin: PinId,
    pub output: bool,
    pub by: End,
}

impl Wrong {
    /// `output U3.4 (B) meets the driver U1.7 (PA9) (TX by its net's name)`
    pub fn text(&self, cx: &Ctx) -> String {
        let own = pin_list(cx, &[self.pin]);
        let by = pin_list(cx, &[self.by.pin]);
        let function = self
            .by
            .function
            .map_or_else(String::new, |f| format!(" ({f} by its net's name)"));
        if self.output {
            format!("output {own} meets the driver {by}{function}")
        } else {
            format!("input {own} has no driver, only the input {by}{function}")
        }
    }

    /// Where the direction of the pin that proves it is known from
    pub fn source(&self, cx: &Ctx) -> Provenance {
        self.by.source(cx)
    }
}
