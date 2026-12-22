//! `SER-5` Not the whole bus is present, maybe nets shorted out

use super::bus_lines::{
    Device, End, Line, Missing, Serial, devices, end_of, is_joined, meant_fact, missing_lines,
    serial_ports, ties,
};
use crate::meta::*;
use crate::mux::mux_pins::reached;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Mode;
use erc_analysis::graph::net_pins;
use erc_analysis::names::base;
use erc_analysis::pins::named_pins;
use erc_model::{NetId, NetKind, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Ser5;

static META: CheckMeta = CheckMeta {
    id: "SER-5",
    category: "SER",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &["SER-6"],
    params: &[],
};

/// Most parts between a flash and its controller
const PARTS_MAX: usize = 4;

impl Check for Ser5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Buses that lack a line everywhere, and nets that join two lines of one bus. A line that some slaves of the bus
    /// have is SER-6's.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out: Vec<Finding> = missing_lines(cx)
            .iter()
            .filter(|m| m.with.is_empty())
            .map(|m| absent(cx, m))
            .collect();
        let devices = devices(cx);
        out.extend(devices.iter().filter_map(|d| half_quad(cx, d)));
        let ports = serial_ports(cx);
        out.extend(ports.iter().filter_map(|p| one_way(cx, p)));
        out.extend(joined_lines(cx, &devices, &ports));
        out
    }
}

/// An SPI line that no slave of the bus has
fn absent(cx: &Ctx, missing: &Missing) -> Finding {
    let pins: Vec<PinId> = missing
        .without
        .iter()
        .flat_map(|(_, pins)| pins)
        .copied()
        .collect();
    let parts: Vec<PartId> = missing.without.iter().map(|(part, _)| *part).collect();
    let what = pin_list(cx, &pins);
    let line = match missing.line {
        Line::Select => "chip select",
        Line::Clock => "clock",
        Line::DataIn => "data line from the controller (MOSI)",
        Line::DataOut => "data line to the controller (MISO)",
    };
    let f = cx
        .finding(&META)
        .pins(pins.iter().copied())
        .related_parts(parts.iter().copied())
        .message(format!(
            "the SPI bus of {} has no {line}: {what} meets no pin of the controller",
            designators(cx, parts)
        ))
        .fix("connect the line, or look for a label with another name; a no-connect flag says that it is not used");
    meant_fact(f, &what).build()
}

/// The data line 2 or 3 of a quad SPI port that a pin or net name gives: `QSPI_IO2`, `FLASH_SPI_DQ3`, `QSPI_SD2`
fn quad_line(name: &str) -> Option<u8> {
    let words: Vec<String> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_uppercase)
        .collect();
    let port = words.iter().any(|w| {
        ["QSPI", "QUADSPI", "OSPI", "OCTOSPI", "XSPI", "SPI", "FLASH"]
            .iter()
            .any(|p| w.starts_with(p))
    });
    let last = words.last()?;
    let kind = last.trim_end_matches(|c: char| c.is_ascii_digit());
    let line = last[kind.len()..].parse().ok()?;
    (port && matches!(kind, "IO" | "SIO" | "DQ" | "SD" | "D") && matches!(line, 2 | 3))
        .then_some(line)
}

/// The controller pins named as quad line `line`, by the pin or by the label on it, that reach nothing
fn waiting(cx: &Ctx, hosts: &BTreeSet<PartId>, line: u8) -> Vec<PinId> {
    let b = cx.board();
    hosts
        .iter()
        .flat_map(|h| &b.part(*h).pins)
        .copied()
        .filter(|p| {
            let pin = b.pin(*p);
            let label = pin
                .net
                .map(|n| b.net(n))
                .filter(|n| n.kind == NetKind::Named)
                .and_then(|n| quad_line(base(&n.name)));
            label.or_else(|| quad_line(&pin.name)) == Some(line) && end_of(cx, *p, &[]) == End::Open
        })
        .collect()
}

/// A flash whose data lines 2 and 3 end elsewhere than the controller pins named for them
fn half_quad(cx: &Ctx, flash: &Device) -> Option<Finding> {
    let b = cx.board();
    let hosts: BTreeSet<PartId> = flash
        .pins(Line::Clock)
        .iter()
        .filter_map(|p| b.pin(*p).net)
        .flat_map(|n| reached(cx, n, Mode::Logic, PARTS_MAX))
        .flat_map(|n| net_pins(b, n))
        .map(|p| b.pin(p).part)
        .filter(|p| cx.fitted(*p) && cx.classes().get(*p).is_programmable())
        .collect();
    let (mut at_flash, mut at_host) = (Vec::new(), Vec::new());
    for line in [2, 3] {
        let names = ["IO", "SIO", "DQ"].map(|kind| format!("{kind}{line}"));
        let pins = named_pins(cx.view(), flash.part, &names);
        let apart = !pins.is_empty()
            && pins
                .iter()
                .all(|p| matches!(end_of(cx, *p, &[]), End::Open | End::Tied));
        if let [host] = waiting(cx, &hosts, line).as_slice()
            && apart
        {
            at_flash.extend(pins);
            at_host.push(*host);
        }
    }
    if at_host.is_empty() {
        return None;
    }
    let host = pin_list(cx, &at_host);
    let f = cx
        .finding(&META)
        .pins(at_flash.iter().chain(&at_host).copied())
        .message(format!(
            "{} and {host} do not meet: the quad data lines of the controller end without the flash, so only single-bit reads work",
            pin_list(cx, &at_flash)
        ))
        .fix("give both ends of each line one label");
    Some(meant_fact(f, &host).build())
}

/// A UART or transceiver with one of TX and RX connected and the other open
fn one_way(cx: &Ctx, port: &Serial) -> Option<Finding> {
    let (open, joined) = match (end_of(cx, port.tx, &[]), end_of(cx, port.rx, &[])) {
        (End::Open, End::Joined) => (port.tx, port.rx),
        (End::Joined, End::Open) => (port.rx, port.tx),
        _ => return None,
    };
    if !ties(cx, open, |n| cx.power().is_power_net(n)).is_empty() {
        return None;
    }
    let what = pin_list(cx, &[open]);
    let f = cx
        .finding(&META)
        .pin(open)
        .related_pins([joined])
        .message(format!(
            "{what} reaches no other part, while {} is connected: the serial link works one way only",
            pin_list(cx, &[joined])
        ))
        .fix("connect the pin, or put a no-connect flag on it if the link is one-way on purpose");
    Some(meant_fact(f, &what).build())
}

/// The pins of the controller on a net, when one controller has two or more there
fn controller_pins(cx: &Ctx, net: NetId) -> Vec<PinId> {
    let b = cx.board();
    let mut by_part: BTreeMap<PartId, Vec<PinId>> = BTreeMap::new();
    for pin in net_pins(b, net) {
        let part = b.pin(pin).part;
        if cx.fitted(part) && cx.classes().get(part).is_programmable() {
            by_part.entry(part).or_default().push(pin);
        }
    }
    by_part
        .into_values()
        .filter(|pins| pins.len() > 1)
        .flatten()
        .collect()
}

/// Lines of one bus on one net, by the pins of the devices there
#[derive(Default)]
struct Shorted {
    lines: BTreeSet<&'static str>,
    pins: BTreeSet<PinId>,
    /// The controller pins that show that two lines were meant, where a single one would be a half-duplex bus
    controller: Vec<PinId>,
}

/// Nets on which one device has two lines of its bus. Data in and out on one net is a three-wire or half-duplex bus,
/// unless the controller has two pins there too.
fn joined_lines(cx: &Ctx, devices: &[Device], ports: &[Serial]) -> Vec<Finding> {
    let b = cx.board();
    let mut shorted: BTreeMap<NetId, Shorted> = BTreeMap::new();
    let mut add = |lines: &[(&'static str, PinId)], data: [&'static str; 2]| {
        let mut on: BTreeMap<NetId, Vec<(&'static str, PinId)>> = BTreeMap::new();
        for (line, pin) in lines {
            if let Some(net) = b.pin(*pin).net
                && !cx.power().is_power_net(net)
            {
                on.entry(net).or_default().push((*line, *pin));
            }
        }
        for (net, met) in on {
            let names: BTreeSet<&'static str> = met.iter().map(|(line, _)| *line).collect();
            let pins: BTreeSet<PinId> = met.iter().map(|(_, pin)| *pin).collect();
            if names.len() < 2 || pins.len() < 2 {
                continue;
            }
            let controller = controller_pins(cx, net);
            if names == BTreeSet::from(data) && controller.is_empty() {
                continue;
            }
            let short = shorted.entry(net).or_default();
            short.lines.extend(names);
            short.pins.extend(pins);
            short.controller = controller;
        }
    };
    for device in devices.iter().filter(|d| is_joined(cx, &d.selects)) {
        let lines: Vec<(&'static str, PinId)> =
            [Line::Select, Line::Clock, Line::DataIn, Line::DataOut]
                .into_iter()
                .flat_map(|line| device.pins(line).iter().map(move |p| (line.name(), *p)))
                .collect();
        add(&lines, [Line::DataIn.name(), Line::DataOut.name()]);
    }
    for port in ports {
        add(&[("TX", port.tx), ("RX", port.rx)], ["TX", "RX"]);
    }
    shorted
        .into_iter()
        .map(|(net, short)| short_finding(cx, net, &short))
        .collect()
}

fn short_finding(cx: &Ctx, net: NetId, short: &Shorted) -> Finding {
    let b = cx.board();
    let lines: Vec<&str> = short.lines.iter().copied().collect();
    let pins: Vec<PinId> = short.pins.iter().copied().collect();
    let mut message = format!(
        "{} joins the {} of one bus: {}",
        b.net(net).name,
        and_list(&lines),
        pin_list(cx, &pins)
    );
    if !short.controller.is_empty() {
        message.push_str(&format!(
            " meet {} of the controller",
            pin_list(cx, &short.controller)
        ));
    }
    let mut f = cx
        .finding(&META)
        .net(net)
        .pins(pins.iter().copied())
        .related_pins(short.controller.iter().copied())
        .message(message)
        .fix("give each line a net of its own: one label was copied without changing its name");
    if short.controller.is_empty() {
        f = f.fact(
            b.net(net).name.as_str(),
            "one line only",
            Provenance::Assumed {
                rule: "the select, the clock and the data of an SPI slave are separate lines"
                    .into(),
            },
        );
    }
    f.build()
}

inventory::submit!(Registered(&Ser5));

#[cfg(test)]
mod tests {
    use super::quad_line;

    #[test]
    fn quad_line_names() {
        for n in ["QSPI_IO2", "FLASH_SPI_DQ2", "QSPI_SD2", "QSPI_BK1_IO2"] {
            assert_eq!(quad_line(n), Some(2), "{n}");
        }
        for n in ["QSPI_IO1", "PB2", "SDMMC_D2", "SPI2", "QSPI_IO12", "IO2"] {
            assert_eq!(quad_line(n), None, "{n}");
        }
    }

    #[test]
    fn incomplete_buses() {
        // The data outputs of U2 and U3 have another label than the controller, the data lines of U4 are on one net,
        // the quad lines of U5 are apart, U6 has no RXD. Right: U7 with both UART lines, U8 with a no-connect flag
        // on its data output, U9 on a three-wire bus
        let found = crate::testing::fingerprints(&super::Ser5, "ser-5_incomplete_buses");
        assert_eq!(
            found,
            [
                "SER-5:net /SPI2_DATA|pin U4.3|pin U4.4",
                "SER-5:pin U1.17|pin U1.18|pin U5.3|pin U5.7",
                "SER-5:pin U2.4|pin U3.4",
                "SER-5:pin U6.3",
            ],
            "{found:?}"
        );
    }
}
