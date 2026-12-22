//! The lines of UART links: which pins drive them, which listen, and the lines where every pin does the same.
//!
//! An MCU's pin has the UART signals of the vendor's pin data, any other pin those of its names. Only parts that name
//! their pins from their own side are read: a bus transceiver's TXD is an input, and `LVL-14` compares those.

use super::bus_transceiver;
use crate::meta::CheckMeta;
use crate::mux::mux_pins::{functions, is_programmable_io, reached};
use crate::mux::pin_names;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::names::active_low;
use erc_model::class::TransceiverKind;
use erc_model::part_data::PeripheralSignal;
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

/// Most parts between the two ends of a line: series resistors, a jumper, a translator
const PARTS_MAX: usize = 4;

/// The names of an MCU's UART blocks, without their numbers
const UARTS: [&str; 3] = ["USART", "UART", "LPUART"];

/// Pins that make a part something else than a UART's end: a CAN, LIN or RS-485 transceiver, an Ethernet PHY, an
/// infrared transceiver
const OTHER_BUS: [&str; 9] = [
    "CANH", "CANL", "LIN", "DE", "MDC", "TXEN", "TXCLK", "IRED", "LEDA",
];

/// Which lines of a UART link
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lines {
    /// TX and RX
    Data,
    /// RTS and CTS
    FlowControl,
}

/// What a pin does on its line
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Flow {
    Drives,
    Listens,
}

impl Lines {
    fn flow(self, signal: &str) -> Option<Flow> {
        match (self, signal) {
            (Lines::Data, "TX" | "TXD") | (Lines::FlowControl, "RTS") => Some(Flow::Drives),
            (Lines::Data, "RX" | "RXD") | (Lines::FlowControl, "CTS") => Some(Flow::Listens),
            _ => None,
        }
    }

    fn signal(self, flow: Flow) -> &'static str {
        match (self, flow) {
            (Lines::Data, Flow::Drives) => "TX",
            (Lines::Data, Flow::Listens) => "RX",
            (Lines::FlowControl, Flow::Drives) => "RTS",
            (Lines::FlowControl, Flow::Listens) => "CTS",
        }
    }
}

/// A UART pin on a line
struct End {
    pin: PinId,
    flow: Flow,
    source: Provenance,
}

/// A line of two parts or more where every pin drives, or every pin listens
pub(super) struct Clash {
    ends: Vec<End>,
    flow: Flow,
}

/// The UART blocks an MCU (first) uses on its links with another part
type Blocks = BTreeMap<(PartId, PartId), BTreeSet<String>>;

/// The UART signal of one function of a pin name: `TXD0`, `U0TXD`, `USART1_TX` and `~{RTS}`, not `TX_EN` or `TX+`
fn uart_signal(function: &str) -> Option<String> {
    if function.contains(['+', '-']) {
        return None;
    }
    let marked = active_low(function);
    let base = marked.as_ref().map_or(function, |m| m.base.as_str());
    let letters: String = base
        .chars()
        .filter(char::is_ascii_alphabetic)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let signal = ["LPUART", "USART", "UART", "U"]
        .iter()
        .find_map(|p| letters.strip_prefix(p))
        .unwrap_or(letters.as_str());
    matches!(signal, "TX" | "TXD" | "RX" | "RXD" | "RTS" | "CTS").then(|| signal.to_owned())
}

/// The one thing all of `flows` say
fn agreed(mut flows: impl Iterator<Item = Flow>) -> Option<Flow> {
    let first = flows.next()?;
    flows.all(|f| f == first).then_some(first)
}

fn carried(signal: &PeripheralSignal, lines: Lines) -> Option<Flow> {
    let block = signal
        .peripheral
        .trim_end_matches(|c: char| c.is_ascii_digit());
    if !UARTS.contains(&block) {
        return None;
    }
    lines.flow(&signal.signal)
}

/// What the pin's names say it does, against its electrical type. An MCU names its pins from its own side; a modem
/// may name them from the host's, so a type that says the opposite leaves the pin open, and one that says nothing
/// makes it an assumption.
fn named(cx: &Ctx, pin: PinId, lines: Lines) -> Option<(Flow, Provenance)> {
    let b = cx.board();
    let p = b.pin(pin);
    let names = match p.alt.as_deref() {
        Some(chosen) => vec![chosen],
        None => pin_names(b, pin),
    };
    let flow = agreed(
        names
            .into_iter()
            .flat_map(|n| n.split('/'))
            .filter_map(uart_signal)
            .filter_map(|s| lines.flow(&s)),
    )?;
    if cx.classes().get(p.part).is_programmable() {
        let rule = "the function in the pin's name".to_owned();
        return Some((flow, Provenance::Derived { rule }));
    }
    let etype = p.etype.resolve();
    let typed = match etype.map(|t| t.value) {
        Some(EcadPinType::Input) => Some(Flow::Listens),
        Some(EcadPinType::Output | EcadPinType::TriState | EcadPinType::OpenCollector) => {
            Some(Flow::Drives)
        }
        _ => None,
    };
    match (typed, etype) {
        (Some(typed), Some(fact)) => (typed == flow).then(|| (flow, fact.source.clone())),
        _ => {
            let rule = "a part names its UART pins from its own side".to_owned();
            Some((flow, Provenance::Assumed { rule }))
        }
    }
}

/// Whether the pin has a signal of these lines at all
fn may_carry(cx: &Ctx, pin: PinId, lines: Lines) -> bool {
    match functions(cx, pin) {
        Some(signals) => signals.iter().any(|s| carried(s, lines).is_some()),
        None => named(cx, pin, lines).is_some(),
    }
}

/// The fitted parts whose UART pins are named from their own side
fn speakers(cx: &Ctx) -> BTreeSet<PartId> {
    let other_bus = |part: PartId| {
        cx.board().part(part).pins.iter().any(|p| {
            bus_transceiver::functions(cx, *p)
                .iter()
                .any(|f| OTHER_BUS.contains(&f.name.as_str()))
        })
    };
    cx.view()
        .fitted_components()
        .filter(|part| {
            let class = cx.classes().get(*part);
            let named = matches!(
                class,
                PartClass::Ic
                    | PartClass::Transceiver {
                        kind: Some(TransceiverKind::Usb)
                    }
            );
            class.is_programmable() || named && !other_bus(*part)
        })
        .collect()
}

/// The search over the lines of a board
struct Search<'c, 'a> {
    cx: &'c Ctx<'a>,
    lines: Lines,
    speakers: BTreeSet<PartId>,
    /// For flow control: a pin with the CTS of a block the link does not use is a plain output there
    blocks: Blocks,
}

impl Search<'_, '_> {
    /// The pins of the fitted UART parts that have a signal of `lines`
    fn starts(&self, lines: Lines) -> Vec<PinId> {
        let b = self.cx.board();
        self.speakers
            .iter()
            .flat_map(|part| b.part(*part).pins.iter().copied())
            .filter(|pin| may_carry(self.cx, *pin, lines))
            .collect()
    }

    /// The blocks each MCU may use for its data lines with each other part: those every such line has in common
    fn used_blocks(&self) -> Blocks {
        let cx = self.cx;
        let b = cx.board();
        let mut out = Blocks::new();
        for pin in self.starts(Lines::Data) {
            let (Some(signals), Some(net)) = (functions(cx, pin), b.pin(pin).net) else {
                continue;
            };
            let mcu = b.pin(pin).part;
            let own: BTreeSet<String> = signals
                .iter()
                .filter(|s| carried(s, Lines::Data).is_some())
                .map(|s| s.peripheral.clone())
                .collect();
            let peers: BTreeSet<PartId> = reached(cx, net, Mode::Logic, PARTS_MAX)
                .into_iter()
                .flat_map(|n| net_pins(b, n))
                .filter(|p| self.speakers.contains(&b.pin(*p).part))
                .filter(|p| may_carry(cx, *p, Lines::Data))
                .map(|p| b.pin(p).part)
                .filter(|part| *part != mcu)
                .collect();
            for peer in peers {
                out.entry((mcu, peer))
                    .and_modify(|blocks| blocks.retain(|x| own.contains(x)))
                    .or_insert_with(|| own.clone());
            }
        }
        out
    }

    /// What a UART part's pin does on a line it shares with the parts `on_line`; `None` when that is not certain
    fn end(&self, pin: PinId, on_line: &BTreeSet<PartId>) -> Option<End> {
        let own = self.cx.board().pin(pin).part;
        let (flow, source) = match functions(self.cx, pin) {
            Some(signals) if is_programmable_io(signals) => return None,
            Some(signals) => {
                let used = |s: &PeripheralSignal| {
                    self.lines == Lines::Data
                        || on_line.iter().any(|other| {
                            self.blocks
                                .get(&(own, *other))
                                .is_some_and(|blocks| blocks.contains(&s.peripheral))
                        })
                };
                let flow = agreed(
                    signals
                        .iter()
                        .filter(|s| used(s))
                        .filter_map(|s| carried(s, self.lines)),
                )?;
                let name = "MCU pin data".to_owned();
                (flow, Provenance::Vendor { name })
            }
            None => named(self.cx, pin, self.lines)?,
        };
        // Modems commonly name RTS and CTS from the host's side
        if self.lines == Lines::FlowControl && source.is_estimate() {
            return None;
        }
        Some(End { pin, flow, source })
    }

    /// The line at `start`, when its pins are all known and all do the same
    fn clash(&self, start: PinId) -> Option<Clash> {
        let cx = self.cx;
        let b = cx.board();
        let nets = reached(cx, b.pin(start).net?, Mode::Logic, PARTS_MAX);
        let pins: BTreeSet<PinId> = nets
            .iter()
            .flat_map(|n| net_pins(b, *n))
            .filter(|p| cx.fitted(b.pin(*p).part))
            .collect();
        let on_line: BTreeSet<PartId> = pins
            .iter()
            .map(|p| b.pin(*p).part)
            .filter(|part| self.speakers.contains(part))
            .collect();
        if on_line.len() < 2 {
            return None;
        }
        let mut ends = Vec::new();
        let mut connector = false;
        for pin in pins {
            let part = b.pin(pin).part;
            let class = cx.classes().get(part);
            if on_line.contains(&part) {
                ends.push(self.end(pin, &on_line)?);
            } else if class.is_connector() || class == PartClass::Mated {
                connector = true;
            } else if !self.is_beside(pin) {
                return None;
            }
        }
        let flow = agreed(ends.iter().map(|e| e.flow))?;
        let fed = flow == Flow::Listens && (connector || self.leads_on(&nets));
        (!fed).then_some(Clash { ends, flow })
    }

    /// Whether the part of a pin only passes the line on, or neither drives nor reads it
    fn is_beside(&self, pin: PinId) -> bool {
        let inst = self.cx.board().pin(pin);
        let class = self.cx.classes().get(inst.part);
        class == PartClass::TestPoint
            || class.is_diode()
            || inst.net.is_some_and(|net| {
                let mut edges = self.cx.conduction().edges_at(net);
                edges.any(|e| e.part == inst.part)
            })
    }

    /// Whether something may still drive the nets: a transistor, or a part that leads to another signal
    fn leads_on(&self, nets: &[NetId]) -> bool {
        nets.iter().any(|net| {
            self.cx.conduction().edges_at(*net).any(|e| {
                let far = e.far(*net);
                if self.cx.power().is_power_net(far) {
                    matches!(e.element, Element::Transistor { .. })
                } else {
                    !nets.contains(&far)
                }
            })
        })
    }
}

/// The lines between UART parts on which every pin drives, or every pin listens
pub(super) fn clashes(cx: &Ctx, lines: Lines) -> Vec<Clash> {
    let mut search = Search {
        cx,
        lines,
        speakers: speakers(cx),
        blocks: Blocks::new(),
    };
    if lines == Lines::FlowControl {
        search.blocks = search.used_blocks();
    }
    let mut found: BTreeMap<BTreeSet<PinId>, Clash> = BTreeMap::new();
    for start in search.starts(lines) {
        if let Some(clash) = search.clash(start) {
            found.insert(clash.ends.iter().map(|e| e.pin).collect(), clash);
        }
    }
    // From the common pin of a switch both throws are reached, though one conducts at a time
    let sets: Vec<BTreeSet<PinId>> = found.keys().cloned().collect();
    found
        .into_iter()
        .filter(|(pins, _)| {
            !sets
                .iter()
                .any(|s| s.len() < pins.len() && s.is_subset(pins))
        })
        .map(|(_, clash)| clash)
        .collect()
}

/// The finding on a line: its nets and parts
pub(super) fn finding(
    cx: &Ctx,
    meta: &'static CheckMeta,
    clash: &Clash,
    lines: Lines,
    fix: &str,
) -> Finding {
    let b = cx.board();
    let pins: Vec<PinId> = clash.ends.iter().map(|e| e.pin).collect();
    let own = lines.signal(clash.flow);
    let all = if pins.len() == 2 { "both" } else { "all" };
    let what = match clash.flow {
        Flow::Drives => format!(
            "{all} drive the line, and no {} listens",
            lines.signal(Flow::Listens)
        ),
        Flow::Listens => format!(
            "{all} listen, and no {} drives the line",
            lines.signal(Flow::Drives)
        ),
    };
    let mut f = cx
        .finding(meta)
        .nets(pins.iter().filter_map(|p| b.pin(*p).net))
        .parts(pins.iter().map(|p| b.pin(*p).part))
        .related_pins(pins.iter().copied())
        .message(format!(
            "UART {own} meets {own}: {} {what}",
            pin_list(cx, &pins)
        ));
    for end in &clash.ends {
        f = f.fact(pin_list(cx, &[end.pin]), own, end.source.clone());
    }
    f.fix(fix).build()
}

/// Whether two pins can be the TX and RX of one UART, either way round
pub(super) fn can_be_a_link(cx: &Ctx, a: PinId, b: PinId) -> bool {
    match (functions(cx, a), functions(cx, b)) {
        (Some(a), Some(b)) => a.iter().any(|x| {
            b.iter().any(|y| {
                let flows = (carried(x, Lines::Data), carried(y, Lines::Data));
                x.peripheral == y.peripheral && matches!(flows, (Some(x), Some(y)) if x != y)
            })
        }),
        (None, None) => {
            let flow = |pin| named(cx, pin, Lines::Data).map(|(flow, _)| flow);
            matches!((flow(a), flow(b)), (Some(x), Some(y)) if x != y)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uart_signals() {
        for (name, signal) in [
            ("TXD", "TXD"),
            ("U0TXD", "TXD"),
            ("USART1_TX", "TX"),
            ("RXD0", "RXD"),
            ("~{RTS}", "RTS"),
            ("CTS#", "CTS"),
        ] {
            assert_eq!(uart_signal(name).as_deref(), Some(signal), "{name}");
        }
        for name in ["TX_EN", "TX+", "TX_P", "CAN_TX", "PA9", "DTR", "TXLED"] {
            assert_eq!(uart_signal(name), None, "{name}");
        }
    }
}
