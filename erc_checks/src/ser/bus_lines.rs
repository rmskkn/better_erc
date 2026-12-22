//! The lines of the serial buses and what each reaches: SPI slaves grouped into buses, the UART and CAN lines of
//! chips without firmware. Shared by `SER-2`, `SER-5` and `SER-6`.

use super::can_links::can_lines;
use super::spi_lines::{SpiSlave, spi_slaves};
use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::mux::mux_pins::reached;
use erc_analysis::conduction::{Element, Mode};
use erc_analysis::graph::{net_pins, part_on_net};
use erc_analysis::names::{Uart, uart_pin};
use erc_analysis::pins::named_pins;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

/// Most parts between two ends of a line: series resistors, a jumper, a translator
const PARTS_MAX: usize = 4;

/// What a pin of a bus reaches
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    /// Another chip, a connector or a test point, or a part that is not fitted
    Joined,
    /// On a rail or ground
    Tied,
    /// Left open on purpose, with a no-connect flag
    Flagged,
    /// Nothing but resistors, capacitors and the like
    Open,
}

/// Whether a part only passes a line on or loads it, so that a line with nothing else has no other end
fn is_passive(class: PartClass) -> bool {
    matches!(
        class,
        PartClass::Resistor
            | PartClass::Thermistor { .. }
            | PartClass::Capacitor { .. }
            | PartClass::Inductor
            | PartClass::FerriteBead
            | PartClass::Diode { .. }
            | PartClass::Fuse { .. }
            | PartClass::NetTie
    )
}

/// What `pin` reaches. `peers` are pins of the same line on other devices, which are no other end of it.
pub(crate) fn end_of(cx: &Ctx, pin: PinId, peers: &[PinId]) -> End {
    let b = cx.board();
    let p = b.pin(pin);
    if p.no_connect {
        return End::Flagged;
    }
    let Some(net) = p.net else {
        return End::Open;
    };
    if cx.power().is_power_net(net) {
        return End::Tied;
    }
    let joined = reached(cx, net, Mode::Logic, PARTS_MAX)
        .into_iter()
        .flat_map(|n| net_pins(b, n))
        .any(|other| {
            let part = b.pin(other).part;
            let is_end = !cx.fitted(part) || !is_passive(cx.classes().get(part));
            part != p.part && !peers.contains(&other) && is_end
        });
    if joined { End::Joined } else { End::Open }
}

pub(crate) fn is_joined(cx: &Ctx, pins: &[PinId]) -> bool {
    pins.iter().any(|p| end_of(cx, *p, &[]) == End::Joined)
}

/// The resistors and other DC links from the line of `pin` to the power nets that `wanted` accepts
pub(crate) fn ties(cx: &Ctx, pin: PinId, wanted: impl Fn(NetId) -> bool) -> Vec<PartId> {
    let Some(net) = cx.board().pin(pin).net else {
        return Vec::new();
    };
    let mut parts = BTreeSet::new();
    for line in reached(cx, net, Mode::Dc, PARTS_MAX) {
        for edge in cx.conduction().edges_at(line) {
            let links = matches!(
                edge.element,
                Element::Resistor(_) | Element::Ferrite | Element::Inductor | Element::Short
            );
            if links && wanted(edge.far(line)) {
                parts.insert(edge.part);
            }
        }
    }
    parts.into_iter().collect()
}

/// Whether the part's bus pins are on an I2C bus: a part with both interfaces that is used on the other one
pub(crate) fn on_i2c(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    cx.i2c()
        .buses
        .iter()
        .any(|bus| part_on_net(b, part, bus.scl) || part_on_net(b, part, bus.sda))
}

/// One line of an SPI bus, seen from the slave
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Line {
    Select,
    Clock,
    DataIn,
    DataOut,
}

impl Line {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Line::Select => "chip select",
            Line::Clock => "clock",
            Line::DataIn => "data input",
            Line::DataOut => "data output",
        }
    }
}

/// An SPI slave with the pins of each line
pub(crate) struct Device {
    pub part: PartId,
    pub selects: Vec<PinId>,
    clocks: Vec<PinId>,
    inputs: Vec<PinId>,
    /// Empty for a part whose one data pin goes both ways
    outputs: Vec<PinId>,
}

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

impl Device {
    fn of(cx: &Ctx, slave: SpiSlave) -> Device {
        let named = |names: &[&str]| named_pins(cx.view(), slave.part, &owned(names));
        let mut inputs = named(&[
            "MOSI", "COPI", "SIMO", "SDI", "DIN", "DI", "SI", "SDIO", "SIO0",
        ]);
        let both_ways =
            !named(&["SDIO"]).is_empty() || inputs.iter().any(|p| slave.outputs.contains(p));
        inputs.retain(|p| !slave.outputs.contains(p));
        Device {
            part: slave.part,
            selects: slave.selects,
            clocks: slave.clocks,
            inputs,
            outputs: if both_ways { Vec::new() } else { slave.outputs },
        }
    }

    pub(crate) fn pins(&self, line: Line) -> &[PinId] {
        match line {
            Line::Select => &self.selects,
            Line::Clock => &self.clocks,
            Line::DataIn => &self.inputs,
            Line::DataOut => &self.outputs,
        }
    }

    /// Whether a line other than `line` and the chip select reaches another part
    fn is_used_beside(&self, cx: &Ctx, line: Line) -> bool {
        [Line::Clock, Line::DataIn, Line::DataOut]
            .into_iter()
            .any(|l| l != line && is_joined(cx, self.pins(l)))
    }
}

/// The SPI slaves of the board that are not used on an I2C bus, in part order
pub(crate) fn devices(cx: &Ctx) -> Vec<Device> {
    spi_slaves(cx)
        .into_iter()
        .filter(|s| !on_i2c(cx, s.part))
        .map(|s| Device::of(cx, s))
        .collect()
}

/// The signal nets that `pins` reach
fn line_nets(cx: &Ctx, pins: &[PinId]) -> BTreeSet<NetId> {
    pins.iter()
        .filter_map(|p| cx.board().pin(*p).net)
        .flat_map(|n| reached(cx, n, Mode::Logic, PARTS_MAX))
        .collect()
}

/// The slaves something selects, grouped by the clock and data nets they share
fn buses(cx: &Ctx) -> Vec<Vec<Device>> {
    let mut groups: Vec<(BTreeSet<NetId>, Vec<Device>)> = Vec::new();
    for device in devices(cx) {
        if !is_joined(cx, &device.selects) {
            continue;
        }
        let mut nets: BTreeSet<NetId> = [Line::Clock, Line::DataIn, Line::DataOut]
            .into_iter()
            .flat_map(|l| line_nets(cx, device.pins(l)))
            .collect();
        let (same, others): (Vec<_>, Vec<_>) = groups
            .into_iter()
            .partition(|(theirs, _)| !theirs.is_disjoint(&nets));
        let mut members = Vec::new();
        for (theirs, slaves) in same {
            nets.extend(theirs);
            members.extend(slaves);
        }
        members.push(device);
        groups = others;
        groups.push((nets, members));
    }
    groups.into_iter().map(|(_, members)| members).collect()
}

/// Whether a slave's data output feeds the data input of the next
fn is_chain(cx: &Ctx, bus: &[Device]) -> bool {
    bus.iter().any(|from| {
        let out = line_nets(cx, &from.outputs);
        bus.iter()
            .any(|to| to.part != from.part && !line_nets(cx, &to.inputs).is_disjoint(&out))
    })
}

/// A line of an SPI bus that some of its slaves do not have
pub(crate) struct Missing {
    pub line: Line,
    /// The slaves without it, with their pins of the line
    pub without: Vec<(PartId, Vec<PinId>)>,
    /// The pins of the line at the slaves that have it; empty when the whole bus lacks it
    pub with: Vec<PinId>,
}

/// The clock and data lines that a slave in use leaves open without a no-connect flag
pub(crate) fn missing_lines(cx: &Ctx) -> Vec<Missing> {
    let mut out = Vec::new();
    for bus in buses(cx) {
        for line in [Line::Clock, Line::DataIn, Line::DataOut] {
            // The last slave of a chain may answer to nobody
            if line == Line::DataOut && is_chain(cx, &bus) {
                continue;
            }
            let peers: Vec<PinId> = bus.iter().flat_map(|d| d.pins(line)).copied().collect();
            let mut missing = Missing {
                line,
                without: Vec::new(),
                with: Vec::new(),
            };
            for device in &bus {
                let pins = device.pins(line);
                let ends: Vec<End> = pins.iter().map(|p| end_of(cx, *p, &peers)).collect();
                if ends.contains(&End::Joined) {
                    missing.with.extend(pins);
                    continue;
                }
                // An input held by a resistor is not used on purpose
                let held = line != Line::DataOut
                    && pins
                        .iter()
                        .any(|p| !ties(cx, *p, |n| cx.power().is_power_net(n)).is_empty());
                let open = !ends.is_empty() && ends.iter().all(|e| *e == End::Open);
                if open && !held && device.is_used_beside(cx, line) {
                    missing.without.push((device.part, pins.to_vec()));
                }
            }
            if !missing.without.is_empty() {
                out.push(missing);
            }
        }
    }
    out
}

/// The TX and RX pins of a chip without firmware that has one of each: a UART bridge, a radio module, a CAN or LIN
/// transceiver
pub(crate) struct Serial {
    pub tx: PinId,
    pub rx: PinId,
}

pub(crate) fn serial_ports(cx: &Ctx) -> Vec<Serial> {
    let b = cx.board();
    let mut lines: BTreeMap<PartId, (Vec<PinId>, Vec<PinId>)> = BTreeMap::new();
    for line in can_lines(cx) {
        let (tx, rx) = lines.entry(line.transceiver).or_default();
        match line.line {
            Uart::Tx => tx.push(line.pin),
            Uart::Rx => rx.push(line.pin),
        }
    }
    for part in cx.view().fitted_components() {
        let class = cx.classes().get(part);
        if !class.is_ic() || class.is_programmable() || lines.contains_key(&part) {
            continue;
        }
        let of = |wanted: Uart| -> Vec<PinId> {
            b.part(part)
                .pins
                .iter()
                .copied()
                .filter(|p| uart_pin(&b.pin(*p).name) == Some(wanted))
                .collect()
        };
        lines.insert(part, (of(Uart::Tx), of(Uart::Rx)));
    }
    lines
        .into_values()
        .filter_map(|(tx, rx)| match (tx.as_slice(), rx.as_slice()) {
            ([tx], [rx]) => Some(Serial { tx: *tx, rx: *rx }),
            _ => None,
        })
        .collect()
}

/// Adds that a bus pin without a no-connect flag is taken for one in use, which makes the finding an estimate
pub(crate) fn meant_fact<'c, 'a>(f: FindingBuilder<'c, 'a>, pins: &str) -> FindingBuilder<'c, 'a> {
    f.fact(
        pins,
        "meant to be used",
        Provenance::Assumed {
            rule: "a bus pin without a no-connect flag is in use".into(),
        },
    )
}
