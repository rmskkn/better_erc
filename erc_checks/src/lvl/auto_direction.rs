//! The channels of translators that find the direction of each signal by themselves, with the way the signal goes.
//! Shared by `LVL-5` and `LVL-11`.
//!
//! Two kinds: an accelerated one (TXS01xx class) has a pull-up inside at both ends of a channel, which alone holds a
//! high after each edge; a push-pull one (TXB01xx class) holds both levels with a weak output. Open-drain lines are
//! left out: the first kind is made for them, and the second on I2C is `I2C-14`'s.

use super::signal_direction::{Flow, Signal};
use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::text::pin_list;
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::names::base;
use erc_analysis::pins::Drive;
use erc_model::class::TranslatorClass;
use erc_model::part_data::{PullSide, ResetRole};
use erc_model::{NetId, NetKind, PartClass, PartId, PinId, Provenance};
use std::collections::BTreeSet;

/// Words of net names for a clock, which only the controller drives
const CLOCKS: &[&str] = &["SCK", "SCLK", "SWCLK", "SWDCLK", "TCK"];

/// The word of a net name for the data line of a debug port, which both ends drive by turns
const DEBUG_DATA: &[&str] = &["SWDIO"];

/// Words of net names for an open-drain line
const OPEN_DRAIN: &[&str] = &["SCL", "SDA", "SMBCLK", "SMBDAT", "CEC"];

/// How a translator holds a level after an edge
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hold {
    /// By a pull-up inside the part
    PullUp,
    /// By a weak output
    Output,
}

/// Which ends of a channel the translator drives
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// Always this one of the two sides
    To(usize),
    /// Either, by turns
    Both,
}

/// What shows the way of a signal
#[derive(Clone, Debug)]
pub(super) struct Shown {
    pub way: Way,
    /// The pin that shows it; `None` when the name of a net does
    by: Option<PinId>,
    /// `drives`, `listens`, `goes both ways`
    does: &'static str,
    source: Provenance,
}

/// One end of a channel
pub(super) struct Side {
    pub pin: PinId,
    pub signal: Signal,
}

pub(super) struct Channel {
    pub part: PartId,
    pub hold: Hold,
    pub sides: [Side; 2],
    /// `None` when nothing tells
    pub shown: Option<Shown>,
}

/// The channels of the board's auto-direction translators that carry no open-drain line
pub(super) fn channels(cx: &Ctx, series_max: f64) -> Vec<Channel> {
    let i2c: BTreeSet<NetId> = cx
        .i2c()
        .buses
        .iter()
        .flat_map(|bus| [bus.scl, bus.sda])
        .collect();
    let mut out = Vec::new();
    for edge in &cx.conduction().edges {
        if !matches!(edge.element, Element::PassGate | Element::Buffered) {
            continue;
        }
        let pins = [edge.pins.0, edge.pins.1];
        let Some(hold) = hold(cx, edge.part, pins) else {
            continue;
        };
        let (Some(a), Some(b)) = (
            Signal::at(cx, pins[0], series_max),
            Signal::at(cx, pins[1], series_max),
        ) else {
            continue;
        };
        let signals = [a, b];
        let open_drain = signals.iter().flat_map(|s| &s.nets).any(|net| {
            i2c.contains(net) || is_named(cx, *net, OPEN_DRAIN) || has_open_drain(cx, *net)
        });
        if open_drain {
            continue;
        }
        let shown = shown(cx, &signals);
        let [a, b] = signals;
        out.push(Channel {
            part: edge.part,
            hold,
            sides: [
                Side {
                    pin: pins[0],
                    signal: a,
                },
                Side {
                    pin: pins[1],
                    signal: b,
                },
            ],
            shown,
        });
    }
    out
}

/// How an auto-direction translator holds its levels; `None` for any other part
fn hold(cx: &Ctx, part: PartId, pins: [PinId; 2]) -> Option<Hold> {
    let PartClass::Translator { class } = cx.classes().get(part) else {
        return None;
    };
    let pulled_up = pins.iter().all(|pin| {
        cx.pins()
            .get(*pin)
            .and_then(|p| p.pull.as_ref())
            .is_some_and(|p| p.value.side == PullSide::Up)
    });
    match class {
        Some(TranslatorClass::Buffer | TranslatorClass::DirectionPin) => None,
        _ if pulled_up => Some(Hold::PullUp),
        Some(TranslatorClass::AutoDirection) => Some(Hold::Output),
        _ => None,
    }
}

fn has_open_drain(cx: &Ctx, net: NetId) -> bool {
    net_pins(cx.board(), net)
        .any(|p| cx.fitted(cx.board().pin(p).part) && cx.pins().drive(p) == Some(Drive::OpenDrain))
}

/// Whether one of `words` is in the name given to a net, a number behind it or not
pub(super) fn is_named(cx: &Ctx, net: NetId, words: &[&str]) -> bool {
    let net = cx.board().net(net);
    net.kind == NetKind::Named
        && base(&net.name)
            .to_uppercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| words.contains(&w.trim_end_matches(|c: char| c.is_ascii_digit())))
}

/// Which way the signal of a channel goes; `None` when nothing tells or two things disagree
fn shown(cx: &Ctx, signals: &[Signal; 2]) -> Option<Shown> {
    let role = |wanted: ResetRole| {
        signals.iter().enumerate().find_map(|(i, signal)| {
            let end = signal
                .ends
                .iter()
                .find(|e| cx.mcu_pins().at_reset(e.pin).contains(&wanted))?;
            Some((i, end.pin))
        })
    };
    let debug = |way: Way, by: PinId, does: &'static str| Shown {
        way,
        by: Some(by),
        does,
        source: Provenance::Vendor {
            name: "MCU pin data, a debug pin".into(),
        },
    };
    if let Some((_, pin)) = role(ResetRole::Swdio) {
        return Some(debug(Way::Both, pin, "goes both ways"));
    }
    if let Some((i, pin)) = role(ResetRole::Swclk) {
        return Some(debug(Way::To(i), pin, "listens"));
    }
    let mut found: Vec<Shown> = Vec::new();
    for (i, signal) in signals.iter().enumerate() {
        let by = |flow: Flow| signal.ends.iter().find(|e| e.flow == Some(flow));
        if let Some(end) = by(Flow::Drives) {
            found.push(Shown {
                way: Way::To(1 - i),
                by: Some(end.pin),
                does: "drives",
                source: end.source(cx),
            });
        } else if signal.is_undriven(cx)
            && let Some(end) = by(Flow::Listens)
        {
            found.push(Shown {
                way: Way::To(i),
                by: Some(end.pin),
                does: "listens",
                source: end.source(cx),
            });
        }
    }
    let Some(first) = found.first().map(|s| s.way) else {
        return named(cx, signals);
    };
    if found.iter().any(|s| s.way != first) {
        return None;
    }
    found.into_iter().next()
}

/// What the names of the nets tell: a debug port's data line goes both ways, and a clock between a controller and
/// something without firmware comes from the controller
fn named(cx: &Ctx, signals: &[Signal; 2]) -> Option<Shown> {
    let has = |words: &[&str]| {
        signals
            .iter()
            .flat_map(|s| &s.nets)
            .any(|net| is_named(cx, *net, words))
    };
    let shown = |way: Way, does: &'static str| Shown {
        way,
        by: None,
        does,
        source: Provenance::Derived {
            rule: "the function in the net's name".into(),
        },
    };
    if has(DEBUG_DATA) {
        return Some(shown(Way::Both, "goes both ways"));
    }
    if !has(CLOCKS) {
        return None;
    }
    let programmable = signals.each_ref().map(|signal| {
        signal.ends.iter().any(|e| {
            cx.classes()
                .get(cx.board().pin(e.pin).part)
                .is_programmable()
        })
    });
    let way = match programmable {
        [true, false] => Way::To(1),
        [false, true] => Way::To(0),
        _ => return None,
    };
    Some(shown(way, "a clock from the controller"))
}

impl Channel {
    /// The side the translator drives, when it is always the same one
    pub fn output(&self) -> Option<&Side> {
        match self.shown.as_ref()?.way {
            Way::To(i) => self.sides.get(i),
            Way::Both => None,
        }
    }

    /// The sides the translator may drive
    pub fn outputs(&self) -> Vec<&Side> {
        match self.output() {
            Some(side) => vec![side],
            None => self.sides.iter().collect(),
        }
    }

    /// The nets at the two pins
    pub fn nets(&self, cx: &Ctx) -> Vec<NetId> {
        self.sides
            .iter()
            .filter_map(|side| cx.board().pin(side.pin).net)
            .collect()
    }

    /// Adds what shows the way of the signal to a finding
    pub fn state<'c, 'a>(&self, cx: &Ctx, f: FindingBuilder<'c, 'a>) -> FindingBuilder<'c, 'a> {
        let Some(shown) = &self.shown else {
            return f;
        };
        let name = match shown.by {
            Some(pin) => pin_list(cx, &[pin]),
            None => pin_list(cx, &[self.sides[0].pin]),
        };
        f.related_pins(shown.by)
            .fact(name, shown.does, shown.source.clone())
    }
}

/// The resistors from the nets of a signal to rails or grounds: the part, its ohms, and the power net
pub(super) fn pulls(cx: &Ctx, nets: &[NetId]) -> Vec<(PartId, f64, NetId)> {
    nets.iter()
        .flat_map(|net| {
            cx.conduction()
                .edges_at(*net)
                .map(move |edge| (edge, edge.far(*net)))
        })
        .filter(|(_, far)| cx.power().is_power_net(*far))
        .filter_map(|(edge, far)| match edge.element {
            Element::Resistor(Some(ohms)) if ohms > 0.0 => Some((edge.part, ohms, far)),
            _ => None,
        })
        .collect()
}
