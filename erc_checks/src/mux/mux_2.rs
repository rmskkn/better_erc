//! `MUX-2` The MCU pin does not support the function its symbol, or the part on its net, asks for

use super::mux_pins::{functions, is_analog, is_programmable_io, reached, shown, usb_links};
use super::pin_names;
use crate::meta::*;
use crate::ser::can_links::{CanLine, can_lines};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Mode;
use erc_analysis::graph::{net_degree, net_pins};
use erc_analysis::names::{Signal, Uart, interface_signals};
use erc_model::part_data::PeripheralSignal;
use erc_model::{PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Mux2;

static META: CheckMeta = CheckMeta {
    id: "MUX-2",
    category: "MUX",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinFunctions,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// Most parts between an MCU pin and the pin it serves: a series resistor, a ferrite, a common-mode choke
const SERIES_MAX: usize = 3;

impl Check for Mux2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The uses that are certain, against the vendor's pin data: the alternate function chosen in the schematic, and
    /// the lines that only a peripheral can drive, by the part at their other end (CAN transceiver, ULPI or Ethernet
    /// PHY, USB connector), and I2C lines on the pins of each other. SPI, UART and I2C on plain GPIOs may be driven
    /// by firmware and are not judged, nor is a pin with a programmable IO block.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = stated(cx);
        out.extend(can(cx));
        out.extend(phys(cx));
        out.extend(usb(cx));
        out.extend(i2c(cx));
        out
    }
}

/// Where a pin's functions are from
fn vendor() -> Provenance {
    Provenance::Vendor {
        name: "MCU pin data".into(),
    }
}

fn has(cx: &Ctx, pin: PinId, wanted: impl Fn(&PeripheralSignal) -> bool) -> bool {
    functions(cx, pin).is_some_and(|signals| signals.iter().any(wanted))
}

/// The pins of MCUs with vendor data on the nets a pin reaches; empty when another programmable part is there too
fn mcu_ends(cx: &Ctx, pin: PinId, mode: Mode) -> Vec<PinId> {
    let b = cx.board();
    let Some(net) = b.pin(pin).net else {
        return Vec::new();
    };
    let ends: Vec<PinId> = reached(cx, net, mode, SERIES_MAX)
        .into_iter()
        .flat_map(|n| net_pins(b, n))
        .filter(|p| {
            let part = b.pin(*p).part;
            cx.fitted(part) && cx.classes().get(part).is_programmable()
        })
        .collect();
    if ends.iter().all(|p| functions(cx, *p).is_some()) {
        ends
    } else {
        Vec::new()
    }
}

/// The pins whose chosen alternate function (`PB8/USART1_TX`) the MCU has on other pins only
fn stated(cx: &Ctx) -> Vec<Finding> {
    let b = cx.board();
    let mut out = Vec::new();
    for (pin, data) in &cx.mcu_pins().pins {
        let p = b.pin(*pin);
        let (Some(alt), Some(net)) = (p.alt.as_deref(), p.net) else {
            continue;
        };
        if net_degree(b, net) < 2 {
            continue;
        }
        let analog = data.signals.iter().any(is_analog);
        for name in alt.split('/').map(str::trim) {
            let same = |s: &PeripheralSignal| format!("{}_{}", s.peripheral, s.signal) == name;
            if data.signals.iter().any(same) {
                continue;
            }
            let others: Vec<PinId> = b
                .part(p.part)
                .pins
                .iter()
                .copied()
                .filter(|q| has(cx, *q, same))
                .collect();
            // An analog function on a pin without any is MUX-6's
            let analog_missing = !analog
                && others
                    .iter()
                    .any(|q| has(cx, *q, |s| same(s) && is_analog(s)));
            if others.is_empty() || analog_missing {
                continue;
            }
            let where_it_is: Vec<String> = others.iter().map(|q| shown(b, *q)).collect();
            out.push(
                cx.finding(&META)
                    .pin(*pin)
                    .related_nets([net])
                    .related_pins(others.iter().copied())
                    .message(format!(
                        "{} is set to {name}, which the part has on {} only",
                        shown(b, *pin),
                        where_it_is.join(", ")
                    ))
                    .fact(format!("{name} pins"), where_it_is.join(", "), vendor())
                    .fix("move the signal to a pin with the function, or choose one this pin has")
                    .build(),
            );
        }
    }
    out
}

/// The CAN instances with this line on a pin
fn can_instances<'a>(cx: &'a Ctx, pin: PinId, line: Uart) -> BTreeSet<&'a str> {
    let name = match line {
        Uart::Tx => "TX",
        Uart::Rx => "RX",
    };
    functions(cx, pin)
        .unwrap_or_default()
        .iter()
        .filter(|s| s.peripheral.contains("CAN") && s.signal == name)
        .map(|s| s.peripheral.as_str())
        .collect()
}

/// The lines of CAN transceivers that end on an MCU pin without CAN, and the pairs whose TX and RX pins belong to
/// different CAN instances
fn can(cx: &Ctx) -> Vec<Finding> {
    let b = cx.board();
    let lines = can_lines(cx);
    let judged = |line: &CanLine| -> Option<PinId> {
        let [end] = line.controllers.as_slice() else {
            return None;
        };
        functions(cx, *end)
            .is_some_and(|signals| !is_programmable_io(signals))
            .then_some(*end)
    };
    let mut out = Vec::new();
    let mut pairs: BTreeMap<PartId, Vec<(&CanLine, PinId)>> = BTreeMap::new();
    for line in &lines {
        let Some(end) = judged(line) else { continue };
        if has(cx, end, |s| s.peripheral.contains("CAN")) {
            pairs.entry(line.transceiver).or_default().push((line, end));
            continue;
        }
        out.push(
            cx.finding(&META)
                .nets(b.pin(line.pin).net)
                .parts([line.transceiver, b.pin(end).part])
                .related_pins([line.pin, end])
                .message(format!(
                    "CAN transceiver pin {} goes to {}, which has no CAN function",
                    shown(b, line.pin),
                    shown(b, end)
                ))
                .fact(format!("{} CAN functions", shown(b, end)), "none", vendor())
                .fix("move the line to a CAN pin of the MCU")
                .build(),
        );
    }
    for (transceiver, ends) in pairs {
        let of = |wanted: Uart| -> Vec<PinId> {
            ends.iter()
                .filter(|(line, _)| line.line == wanted)
                .map(|(_, end)| *end)
                .collect()
        };
        let (tx, rx) = (of(Uart::Tx), of(Uart::Rx));
        let ([tx], [rx]) = (tx.as_slice(), rx.as_slice()) else {
            continue;
        };
        let (on_tx, on_rx) = (
            can_instances(cx, *tx, Uart::Tx),
            can_instances(cx, *rx, Uart::Rx),
        );
        let same_part = b.pin(*tx).part == b.pin(*rx).part;
        if !same_part || on_tx.is_empty() || on_rx.is_empty() || !on_tx.is_disjoint(&on_rx) {
            continue;
        }
        let names = |set: &BTreeSet<&str>| set.iter().copied().collect::<Vec<_>>().join("/");
        out.push(
            cx.finding(&META)
                .nets(ends.iter().filter_map(|(line, _)| b.pin(line.pin).net))
                .parts([transceiver, b.pin(*tx).part])
                .related_pins([*tx, *rx])
                .message(format!(
                    "CAN transceiver {}: TX comes from {} ({}), RX goes to {} ({}), two different CAN instances",
                    b.part(transceiver).designator,
                    shown(b, *tx),
                    names(&on_tx),
                    shown(b, *rx),
                    names(&on_rx)
                ))
                .fact(shown(b, *tx), names(&on_tx), vendor())
                .fact(shown(b, *rx), names(&on_rx), vendor())
                .fix("take TX and RX from pins of one CAN instance")
                .build(),
        );
    }
    out
}

/// The functions of a PHY's pin name, upper case without separators: `RXD0/MODE0` is `RXD0` and `MODE0`
fn tokens(name: &str) -> impl Iterator<Item = String> + '_ {
    name.split('/').map(|f| {
        f.chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_uppercase())
            .collect()
    })
}

/// A parallel PHY interface, whose lines only the MCU's peripheral drives
#[derive(Clone, Copy, PartialEq, Eq)]
enum PhyBus {
    Ulpi,
    /// MII or RMII
    Mii,
}

impl PhyBus {
    fn name(self) -> &'static str {
        match self {
            PhyBus::Ulpi => "ULPI",
            PhyBus::Mii => "Ethernet",
        }
    }

    /// The pins that tell a PHY by its names
    fn marks(self) -> &'static [&'static str] {
        match self {
            PhyBus::Ulpi => &["STP", "DIR", "NXT"],
            PhyBus::Mii => &["MDIO", "TXD0", "TXEN"],
        }
    }

    fn peripheral(self) -> &'static str {
        match self {
            PhyBus::Ulpi => "USB",
            PhyBus::Mii => "ETH",
        }
    }

    /// The MCU's signals that serve a PHY's pin, any of them; empty for a pin that is not judged (clocks, the
    /// management bus, optional error lines)
    fn signals(self, pin_name: &str) -> Vec<String> {
        tokens(pin_name)
            .find_map(|t| {
                let digit = |prefix: &str, last: char| {
                    let n = t.strip_prefix(prefix)?;
                    let mut chars = n.chars();
                    let c = chars.next()?;
                    (chars.next().is_none() && ('0'..=last).contains(&c)).then_some(c)
                };
                match self {
                    PhyBus::Ulpi => match t.as_str() {
                        "STP" | "DIR" | "NXT" => Some(vec![format!("ULPI_{t}")]),
                        _ => digit("DATA", '7')
                            .or_else(|| digit("D", '7'))
                            .map(|n| vec![format!("ULPI_D{n}")]),
                    },
                    PhyBus::Mii => match t.as_str() {
                        "TXEN" => Some(vec!["TX_EN".to_owned()]),
                        "CRSDV" | "RXDV" => Some(vec!["CRS_DV".to_owned(), "RX_DV".to_owned()]),
                        _ => digit("TXD", '3')
                            .map(|n| vec![format!("TXD{n}")])
                            .or_else(|| digit("RXD", '3').map(|n| vec![format!("RXD{n}")])),
                    },
                }
            })
            .unwrap_or_default()
    }
}

/// The lines of ULPI and Ethernet PHYs on MCU pins without their signal. Judged where another line of the PHY is on
/// its right pin of the same MCU.
fn phys(cx: &Ctx) -> Vec<Finding> {
    let b = cx.board();
    let mut out = Vec::new();
    for phy in cx.view().fitted_components() {
        let class = cx.classes().get(phy);
        if class.is_programmable() || !class.is_ic() {
            continue;
        }
        let pins = &b.part(phy).pins;
        let names: BTreeSet<String> = pins.iter().flat_map(|p| tokens(&b.pin(*p).name)).collect();
        for bus in [PhyBus::Ulpi, PhyBus::Mii] {
            if !bus.marks().iter().all(|m| names.contains(*m)) {
                continue;
            }
            let mut right: BTreeSet<PartId> = BTreeSet::new();
            let mut wrong: BTreeMap<PartId, Vec<(PinId, PinId, String)>> = BTreeMap::new();
            for pin in pins {
                let wanted = bus.signals(&b.pin(*pin).name);
                if wanted.is_empty() {
                    continue;
                }
                let ends = mcu_ends(cx, *pin, Mode::Dc);
                let serves = |s: &PeripheralSignal| {
                    s.peripheral.starts_with(bus.peripheral())
                        && wanted.iter().any(|w| {
                            s.signal == *w || s.signal.strip_prefix("RGMII_") == Some(w.as_str())
                        })
                };
                if let Some(end) = ends.iter().find(|e| has(cx, **e, serves)) {
                    right.insert(b.pin(*end).part);
                } else if let [end] = ends.as_slice() {
                    wrong
                        .entry(b.pin(*end).part)
                        .or_default()
                        .push((*pin, *end, wanted.join("/")));
                }
            }
            wrong.retain(|mcu, _| right.contains(mcu));
            for (mcu, lines) in wrong {
                out.push(phy_finding(cx, bus, (phy, mcu), &lines));
            }
        }
    }
    out
}

/// The finding on the lines between a PHY and an MCU: the PHY's pin, the MCU's pin and the signal it lacks
fn phy_finding(
    cx: &Ctx,
    bus: PhyBus,
    (phy, mcu): (PartId, PartId),
    lines: &[(PinId, PinId, String)],
) -> Finding {
    let b = cx.board();
    let what: Vec<String> = lines
        .iter()
        .map(|(pin, end, signal)| {
            format!(
                "{} goes to {}, which has no {signal}",
                shown(b, *pin),
                shown(b, *end)
            )
        })
        .collect();
    let mut f = cx
        .finding(&META)
        .nets(lines.iter().filter_map(|(pin, ..)| b.pin(*pin).net))
        .parts([phy, mcu])
        .related_pins(lines.iter().flat_map(|(pin, end, _)| [*pin, *end]))
        .message(format!("{} PHY: {}", bus.name(), what.join("; ")));
    for (_, end, signal) in lines {
        f = f.fact(format!("{} {signal}", shown(b, *end)), "none", vendor());
    }
    f.fix("move the line to the MCU pin that has the signal")
        .build()
}

/// The USB data lines, D+ and D- both, on MCU pins without USB. A pin pair that is one UART's TX and RX may use the
/// connector for a console, and a line with another USB part on it is that part's.
fn usb(cx: &Ctx) -> Vec<Finding> {
    let b = cx.board();
    let links = usb_links(cx, Mode::Dc, SERIES_MAX);
    let mut out = Vec::new();
    for link in &links {
        let shared = links
            .iter()
            .any(|l| l.peer != link.peer && (l.dp == link.dp || l.dm == link.dm));
        let (Some(dp), Some(dm)) = (functions(cx, link.dp), functions(cx, link.dm)) else {
            continue;
        };
        let is_usb = |s: &PeripheralSignal| matches!(s.signal.as_str(), "DP" | "DM");
        let uart = dp.iter().any(|a| {
            dm.iter().any(|c| {
                a.peripheral == c.peripheral
                    && matches!(
                        (a.signal.as_str(), c.signal.as_str()),
                        ("TX", "RX") | ("RX", "TX")
                    )
            })
        });
        let possible = |signals: &[PeripheralSignal]| {
            signals.iter().any(is_usb) || is_programmable_io(signals)
        };
        if shared || uart || possible(dp) || possible(dm) {
            continue;
        }
        out.push(
            cx.finding(&META)
                .nets([link.dp, link.dm].into_iter().filter_map(|p| b.pin(p).net))
                .parts([link.mcu, link.peer])
                .related_pins([link.dp, link.dm])
                .message(format!(
                    "USB D+ and D- of {} go to {} and {}, which have no USB function",
                    b.part(link.peer).designator,
                    shown(b, link.dp),
                    shown(b, link.dm)
                ))
                .fact(
                    format!("{} USB functions", shown(b, link.dp)),
                    "none",
                    vendor(),
                )
                .fact(
                    format!("{} USB functions", shown(b, link.dm)),
                    "none",
                    vendor(),
                )
                .fix("move the lines to the MCU's USB data pins")
                .build(),
        );
    }
    out
}

/// The I2C buses with SCL on a pin that is only SDA, and SDA on a pin of the same instance that is only SCL
fn i2c(cx: &Ctx) -> Vec<Finding> {
    let b = cx.board();
    let mut crossed: BTreeMap<(PinId, PinId), BTreeSet<PartId>> = BTreeMap::new();
    for device in cx.view().fitted_components() {
        let class = cx.classes().get(device);
        if class.is_programmable() || !class.is_ic() {
            continue;
        }
        let end = |wanted: Signal| -> Option<PinId> {
            let mut pins = b
                .part(device)
                .pins
                .iter()
                .filter(|p| interface_signals(pin_names(b, **p)).contains(&wanted));
            let (pin, None) = (pins.next()?, pins.next()) else {
                return None;
            };
            match mcu_ends(cx, *pin, Mode::Logic).as_slice() {
                [end] => Some(*end),
                _ => None,
            }
        };
        let (Some(scl), Some(sda)) = (end(Signal::Scl), end(Signal::Sda)) else {
            continue;
        };
        if is_crossed(cx, scl, sda) {
            crossed.entry((scl, sda)).or_default().insert(device);
        }
    }
    crossed
        .into_iter()
        .map(|((scl, sda), devices)| {
            let names: Vec<&str> = devices
                .iter()
                .map(|d| b.part(*d).designator.as_str())
                .collect();
            cx.finding(&META)
                .nets([scl, sda].into_iter().filter_map(|p| b.pin(p).net))
                .part(b.pin(scl).part)
                .related_parts(devices.iter().copied())
                .related_pins([scl, sda])
                .message(format!(
                    "I2C crossed at the MCU: SCL of {} goes to {}, an SDA pin, and SDA to {}, an SCL pin",
                    names.join(", "),
                    shown(b, scl),
                    shown(b, sda)
                ))
                .fact(shown(b, scl), "SDA only", vendor())
                .fact(shown(b, sda), "SCL only", vendor())
                .fix("swap the two lines at the MCU")
                .build()
        })
        .collect()
}

/// Whether the pins on SCL and SDA are each other's: only SDA and only SCL, of one instance
fn is_crossed(cx: &Ctx, scl: PinId, sda: PinId) -> bool {
    let (Some(on_scl), Some(on_sda)) = (functions(cx, scl), functions(cx, sda)) else {
        return false;
    };
    let instances = |signals: &[PeripheralSignal], name: &str| -> BTreeSet<String> {
        signals
            .iter()
            .filter(|s| s.peripheral.contains("I2C") && s.signal == name)
            .map(|s| s.peripheral.clone())
            .collect()
    };
    scl != sda
        && cx.board().pin(scl).part == cx.board().pin(sda).part
        && !is_programmable_io(on_scl)
        && !is_programmable_io(on_sda)
        && instances(on_scl, "SCL").is_empty()
        && instances(on_sda, "SDA").is_empty()
        && !instances(on_scl, "SDA").is_disjoint(&instances(on_sda, "SCL"))
}

inventory::submit!(Registered(&Mux2));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phy_pins() {
        assert_eq!(PhyBus::Ulpi.signals("DATA5"), ["ULPI_D5"]);
        assert_eq!(PhyBus::Ulpi.signals("NXT"), ["ULPI_NXT"]);
        assert!(PhyBus::Ulpi.signals("CLKOUT").is_empty());
        assert_eq!(PhyBus::Mii.signals("RXD0/MODE0"), ["RXD0"]);
        assert_eq!(PhyBus::Mii.signals("TX_EN"), ["TX_EN"]);
        assert_eq!(PhyBus::Mii.signals("CRS_DV/MODE2"), ["CRS_DV", "RX_DV"]);
        assert!(PhyBus::Mii.signals("MDIO").is_empty());
        assert!(PhyBus::Mii.signals("TXD4").is_empty());
    }

    #[test]
    fn functions_the_pins_lack() {
        // U1: U3's RXD on a pin without CAN, U4 split over two instances, one Ethernet line off its pin. U10: a USB
        // connector on plain GPIOs, U11's I2C crossed, an alternate function of another pin. Not judged or right:
        // U2, U12, U13 (I2C on GPIOs), J2
        let found = crate::testing::fingerprints(&Mux2, "mux-2_pin_lacks_function");
        assert_eq!(
            found,
            [
                "MUX-2:net /CAN2_RXD|part U1|part U3",
                "MUX-2:net /CAN3_RXD|net /CAN3_TXD|part U1|part U4",
                "MUX-2:net /ETH_TXD1|part U1|part U5",
                "MUX-2:net /I2C1_SCL|net /I2C1_SDA|part U10",
                "MUX-2:net /USB1_D+|net /USB1_D-|part J1|part U10",
                "MUX-2:pin U10.86",
            ],
            "{found:?}"
        );
    }
}
