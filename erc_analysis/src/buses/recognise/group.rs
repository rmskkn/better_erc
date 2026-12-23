//! Puts the lines that belong together into interfaces: the name, the members with their roles, the termination

use super::parts::{Use, is_one_wire_controller};
use super::reader::{Found, Reader, Tie, family};
use super::termination::termination;
use crate::buses::{Interface, InterfaceKind, Line, Member, MemberRole, Told};
use crate::names::base;
use erc_model::part_data::PeripheralSignal;
use erc_model::system::primary_name;
use erc_model::{NetKind, PartClass, PartId, PinId, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

/// The lines by interface: those that share a tie, over others too
pub(super) fn together(found: Vec<Found>) -> Vec<Vec<Found>> {
    fn root(group: &[usize], mut i: usize) -> usize {
        while group[i] != i {
            i = group[i];
        }
        i
    }
    let mut group: Vec<usize> = (0..found.len()).collect();
    let mut first: BTreeMap<&Tie, usize> = BTreeMap::new();
    for (i, f) in found.iter().enumerate() {
        for tie in &f.ties {
            let other = *first.entry(tie).or_insert(i);
            let (a, b) = (root(&group, other), root(&group, i));
            group[a.max(b)] = a.min(b);
        }
    }
    let mut out: BTreeMap<usize, Vec<Found>> = BTreeMap::new();
    for (i, f) in found.into_iter().enumerate() {
        out.entry(root(&group, i)).or_default().push(f);
    }
    out.into_values().collect()
}

/// The interface of a group of lines; `None` when nothing speaks on them, a sentence when they are too few to be one
pub(super) fn interface(
    reader: &Reader<'_>,
    mut group: Vec<Found>,
) -> Result<Option<Interface>, String> {
    let board = reader.inputs.view.board;
    let Some(kind) = settle_kind(&mut group) else {
        return Ok(None);
    };
    let mut lines: Vec<Line> = Vec::new();
    let mut parts: BTreeSet<PartId> = BTreeSet::new();
    for f in &group {
        let pins = reader.pins(f.net);
        let pins: Vec<PinId> = pins.filter(|p| reader.is_member(board.pin(*p).part)).collect();
        parts.extend(pins.iter().map(|p| board.pin(*p).part));
        lines.push(Line {
            signal: f.word.signal.clone(),
            net: f.net,
            pins,
            told: f.told,
        });
    }
    if parts.is_empty() {
        return Ok(None);
    }
    lines.sort_by(|a, b| {
        (signal_order(&a.signal).cmp(&signal_order(&b.signal)))
            .then_with(|| natural_cmp(&a.signal, &b.signal))
            .then_with(|| natural_cmp(&board.net(a.net).name, &board.net(b.net).name))
    });
    if let Some(lack) = lack(kind, &lines) {
        // `CS`, `DIN` or `SS` alone can be anything
        if lines.len() == 1 && kind == InterfaceKind::Spi {
            return Ok(None);
        }
        let nets: Vec<&str> = lines.iter().map(|l| &*board.net(l.net).name).collect();
        let (nets, kind) = (nets.join(", "), kind.name());
        return Err(format!("{nets}: read as {kind}, but {lack}"));
    }
    let mut members: Vec<Member> = roles(reader, kind, &parts, &lines);
    members.sort_by(|a, b| {
        let name = |m: &Member| board.part(m.part).designator.as_str();
        natural_cmp(name(a), name(b))
    });
    let name = common_name(reader, &group).or_else(|| peripheral(reader, kind, &lines));
    let termination = termination(reader, kind, &lines, &members);
    Ok(Some(Interface {
        kind,
        name,
        lines,
        members,
        termination,
    }))
}

/// The kind of a group. SPI with the third and the fourth data line is QSPI, and its data lines are numbered.
fn settle_kind(group: &mut Vec<Found>) -> Option<InterfaceKind> {
    let kind = family(group.first()?.word.kind);
    if kind != InterfaceKind::Spi {
        return Some(kind);
    }
    let has = |signal: &str| group.iter().any(|f| f.word.signal == signal);
    let (kind, names) = if has("IO2") && has("IO3") {
        (InterfaceKind::Qspi, [("MOSI", "IO0"), ("MISO", "IO1")])
    } else {
        // `HOLD` or `WP` that a controller has is no data line
        group.retain(|f| {
            f.told == Told::NetName || !matches!(&*f.word.signal, "IO2" | "IO3")
        });
        (InterfaceKind::Spi, [("IO0", "MOSI"), ("IO1", "MISO")])
    };
    for f in group {
        if let Some((_, name)) = names.iter().find(|(signal, _)| *signal == f.word.signal) {
            (*name).clone_into(&mut f.word.signal);
        }
    }
    Some(kind)
}

/// What the lines lack to be an interface of the kind
fn lack(kind: InterfaceKind, lines: &[Line]) -> Option<&'static str> {
    let has = |signal: &str| lines.iter().any(|l| l.signal == signal);
    let starts = |start: &str| lines.iter().any(|l| l.signal.starts_with(start));
    let (is_whole, lack) = match kind {
        InterfaceKind::Spi | InterfaceKind::Qspi => {
            (has("SCK") && lines.len() > 1, "without its clock or its data")
        }
        InterfaceKind::I2s => (
            has("BCLK") || has("LRCLK") && has("SD"),
            "without its bit clock",
        ),
        InterfaceKind::Uart => (has("TX") || has("RX"), "without TX and RX"),
        InterfaceKind::Rmii => (starts("TXD") || starts("RXD"), "without data lines"),
        InterfaceKind::Sd => (has("CLK") || has("CMD"), "without CLK and CMD"),
        InterfaceKind::Ddr => (lines.len() > 1, "it is the only line"),
        _ => (true, ""),
    };
    (!is_whole).then_some(lack)
}

/// The clock first, then the data, then the rest
fn signal_order(signal: &str) -> usize {
    const FIRST: [&str; 19] = [
        "SCK", "CLK", "BCLK", "LRCLK", "SWCLK", "TCK", "MDC", "CMD", "MOSI", "MISO", "SWDIO", "TMS",
        "TX", "RX", "CAN_H", "CAN_L", "A", "B", "CS",
    ];
    let signal = signal.split('/').next().unwrap_or(signal);
    let place = FIRST.iter().position(|s| *s == signal);
    place.unwrap_or(FIRST.len())
}

/// The members with their roles
fn roles(
    reader: &Reader<'_>,
    kind: InterfaceKind,
    parts: &BTreeSet<PartId>,
    lines: &[Line],
) -> Vec<Member> {
    let programmable = |p: &PartId| reader.inputs.classes.get(*p).is_programmable();
    let controllers = parts.iter().filter(|p| programmable(p)).count();
    let member = |part: &PartId| Member {
        part: *part,
        role: role(reader, kind, *part, controllers, lines),
    };
    parts.iter().map(member).collect()
}

/// What a part does; `controllers` is how many programmable parts the interface has
fn role(
    reader: &Reader<'_>,
    kind: InterfaceKind,
    part: PartId,
    controllers: usize,
    lines: &[Line],
) -> MemberRole {
    let class = reader.inputs.classes.get(part);
    let uses = reader.uses(part);
    if class.is_programmable() {
        return match kind {
            // The probe on the connector drives a debug port
            InterfaceKind::Debug => MemberRole::Device,
            // Host or device: the parts do not say
            InterfaceKind::Usb => MemberRole::Unknown,
            // Each end of these starts transfers
            InterfaceKind::Uart
            | InterfaceKind::Rs485
            | InterfaceKind::Can
            | InterfaceKind::HighSpeed => MemberRole::Controller,
            _ if controllers == 1 => MemberRole::Controller,
            _ => MemberRole::Unknown,
        };
    }
    if class.is_connector() || class == PartClass::Mated {
        return MemberRole::Connector;
    }
    if class == PartClass::TestPoint {
        return MemberRole::TestPoint;
    }
    if uses.iter().any(|u| u.is_transceiver()) {
        // A PHY answers on MDIO as any device does
        return match kind {
            InterfaceKind::Mdio | InterfaceKind::Spi | InterfaceKind::Debug => MemberRole::Device,
            _ => MemberRole::Transceiver,
        };
    }
    let is_controller = match kind {
        // A CAN controller without a transceiver
        InterfaceKind::Can => class.is_ic() && lines.iter().any(|l| told_by(reader, l, part)),
        InterfaceKind::OneWire => {
            uses.contains(&Use::OneWire) && is_one_wire_controller(reader.inputs.view, part)
        }
        _ => false,
    };
    match class {
        _ if is_controller => MemberRole::Controller,
        PartClass::Ic
        | PartClass::Memory { .. }
        | PartClass::Transceiver { .. } => MemberRole::Device,
        _ if lines.iter().any(|l| told_by(reader, l, part)) => MemberRole::Device,
        _ => MemberRole::Unknown,
    }
}

/// Whether a pin of the part told what the line is
fn told_by(reader: &Reader<'_>, line: &Line, part: PartId) -> bool {
    match line.told {
        Told::PinName(pin) | Told::Part(pin) => reader.inputs.view.board.pin(pin).part == part,
        Told::NetName | Told::Series(_) => false,
    }
}

/// What the lines are called besides their signals: what most names leave, else what the nets' names begin with
fn common_name(reader: &Reader<'_>, group: &[Found]) -> Option<String> {
    let board = reader.inputs.view.board;
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for f in group.iter().filter(|f| f.told == Told::NetName) {
        let port = spoken(&f.word.port);
        if !port.is_empty() {
            *counts.entry(port).or_default() += 1;
        }
    }
    let most = counts.values().max().copied().unwrap_or_default();
    if let Some((name, _)) = counts.iter().find(|(_, n)| **n == most) {
        return Some((*name).to_owned());
    }
    let named = group.iter().map(|f| board.net(f.net));
    let named = named.filter(|n| n.kind == NetKind::Named);
    let names: Vec<&str> = named.map(|n| base(primary_name(&n.name))).collect();
    let [first, rest @ ..] = &names[..] else {
        return None;
    };
    if rest.is_empty() {
        return None;
    }
    let ends = first.char_indices().filter(|(_, c)| "_-. ".contains(*c));
    let begins = ends.map(|(i, _)| &first[..i]);
    let shared = begins.filter(|begin| rest.iter().all(|n| n.starts_with(begin)));
    let longest = shared.last().map(spoken).filter(|n| !n.is_empty());
    longest.map(str::to_owned)
}

/// A port's name, or nothing for a bare number, which says nothing without its part
fn spoken(port: &str) -> &str {
    if port.contains(char::is_alphabetic) {
        port
    } else {
        ""
    }
}

/// The one peripheral of a controller that can have all the lines on the pins they are on (`USART2`)
fn peripheral(reader: &Reader<'_>, kind: InterfaceKind, lines: &[Line]) -> Option<String> {
    let mcu = &reader.inputs.mcu.pins;
    let mut common: Option<BTreeSet<&str>> = None;
    for line in lines {
        for pin in line.pins.iter().filter_map(|p| mcu.get(p)) {
            if !has_peripheral_name(kind, &line.signal) {
                continue;
            }
            let able = pin.signals.iter().filter(|s| is_signal(kind, &line.signal, s));
            let able: BTreeSet<&str> = able.map(|s| s.peripheral.as_str()).collect();
            common = Some(match common {
                Some(known) => known.intersection(&able).copied().collect(),
                None => able,
            });
        }
    }
    let common = common?;
    let mut names = common.into_iter();
    match (names.next(), names.next()) {
        (Some(name), None) => Some(name.to_owned()),
        _ => None,
    }
}

/// Whether a controller's peripheral has to have the line; a chip select is any port
fn has_peripheral_name(kind: InterfaceKind, signal: &str) -> bool {
    match kind {
        InterfaceKind::Spi => matches!(signal, "SCK" | "MOSI" | "MISO"),
        InterfaceKind::Uart => matches!(signal, "TX" | "RX"),
        InterfaceKind::Can => matches!(signal, "TX" | "RX"),
        InterfaceKind::Usb => matches!(signal, "D+" | "D-"),
        InterfaceKind::Sd => !matches!(signal, "CD" | "WP"),
        _ => false,
    }
}

/// Whether a function of a controller's pin is the line of the kind
fn is_signal(kind: InterfaceKind, signal: &str, function: &PeripheralSignal) -> bool {
    let is_one_of = |names: &[&str]| names.iter().any(|n| function.peripheral.contains(n));
    let (is_kind, name) = match kind {
        InterfaceKind::Spi => (is_one_of(&["SPI"]), signal),
        InterfaceKind::Uart => (is_one_of(&["UART", "USART"]), signal),
        InterfaceKind::Can => (is_one_of(&["CAN"]), signal),
        InterfaceKind::Sd => (
            is_one_of(&["SDMMC", "SDIO"]),
            if signal == "CLK" { "CK" } else { signal },
        ),
        InterfaceKind::Usb => (
            is_one_of(&["USB"]),
            if signal == "D+" { "DP" } else { "DM" },
        ),
        _ => return false,
    };
    is_kind && function.signal == name
}
