//! `MUX-7` One peripheral signal on two pins, or two peripherals in use that exclude each other

use super::mux_pins::{functions, reached, shown, usb_links};
use crate::meta::*;
use crate::ser::can_links::can_lines;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Mode;
use erc_analysis::graph::net_pins;
use erc_analysis::names::Uart;
use erc_model::part_data::{Exclusive, PartEntry, PeripheralSignal};
use erc_model::{NetId, PartId, PinId, Provenance};
use std::collections::BTreeMap;

pub struct Mux7;

static META: CheckMeta = CheckMeta {
    id: "MUX-7",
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

/// Most parts between an MCU pin and the part it serves: series resistors, a choke, a switch
const PARTS_MAX: usize = 4;

/// The peripherals whose signals serve one line each. A timer channel or a clock output may be wanted on two pins.
const BUSES: &[&str] = &[
    "USART", "UART", "LPUART", "SPI", "I2C", "I3C", "CAN", "FDCAN", "USB", "ETH", "SDMMC", "SDIO",
    "QUADSPI", "OCTOSPI", "HSPI", "XSPI", "SAI", "UCPD", "SWPMI",
];

/// The signal a pin surely carries, and what says so
struct Carried<'a> {
    signal: &'a PeripheralSignal,
    source: Provenance,
}

/// The pins with one signal of one part: by part, peripheral and signal
type BySignal<'a> = BTreeMap<(PartId, &'a str, &'a str), Vec<PinId>>;

impl Check for Mux7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The MCU pins that surely carry a signal of a peripheral: by the alternate function chosen in the schematic, or
    /// as the only CAN function of a pin on a transceiver's line. Two of them with one signal of a bus peripheral, on
    /// two lines, are a finding. So are two peripherals in use, USB by its connector or hub too, that the part
    /// database says exclude each other.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let carried = carried(cx);
        let mut out = doubled(cx, &carried);
        for (part, entry) in &cx.part_data().entries {
            for group in &entry.data.exclusive {
                out.extend(excluded(cx, *part, entry, group, &carried));
            }
        }
        out
    }
}

/// The signal of the alternate function chosen for an MCU pin (`PB6/USART1_TX`), when the pin has it
pub(super) fn chosen<'a>(cx: &'a Ctx, pin: PinId) -> Option<&'a PeripheralSignal> {
    let signals = functions(cx, pin)?;
    let alt = cx.board().pin(pin).alt.as_deref()?;
    alt.split('/').map(str::trim).find_map(|name| {
        signals
            .iter()
            .find(|s| format!("{}_{}", s.peripheral, s.signal) == name)
    })
}

/// Whether an IC or a connector is on the line of an MCU's pin
fn serves(cx: &Ctx, pin: PinId) -> bool {
    let b = cx.board();
    let own = b.pin(pin).part;
    b.pin(pin)
        .net
        .into_iter()
        .flat_map(|net| reached(cx, net, Mode::Logic, PARTS_MAX))
        .flat_map(|net| net_pins(b, net))
        .any(|p| {
            let part = b.pin(p).part;
            let class = cx.classes().get(part);
            part != own && cx.fitted(part) && (class.is_ic() || class.is_connector())
        })
}

fn carried<'a>(cx: &'a Ctx) -> BTreeMap<PinId, Carried<'a>> {
    let mut out: BTreeMap<PinId, Carried> = cx
        .mcu_pins()
        .pins
        .keys()
        .filter_map(|pin| {
            let signal = chosen(cx, *pin)?;
            serves(cx, *pin).then(|| {
                let source = Provenance::Derived {
                    rule: "alternate function chosen in the schematic".into(),
                };
                (*pin, Carried { signal, source })
            })
        })
        .collect();
    for line in can_lines(cx) {
        let [end] = line.controllers.as_slice() else {
            continue;
        };
        let name = match line.line {
            Uart::Tx => "TX",
            Uart::Rx => "RX",
        };
        let mut signals = functions(cx, *end)
            .unwrap_or_default()
            .iter()
            .filter(|s| s.peripheral.contains("CAN") && s.signal == name);
        if let (Some(signal), None) = (signals.next(), signals.next()) {
            out.entry(*end).or_insert_with(|| Carried {
                signal,
                source: Provenance::Vendor {
                    name: "MCU pin data".into(),
                },
            });
        }
    }
    out
}

/// Whether a peripheral is a bus or a serial port: `USART1`, `USB_OTG_FS`
fn is_bus(peripheral: &str) -> bool {
    let name = peripheral.split('_').next().unwrap_or(peripheral);
    BUSES.contains(&name.trim_end_matches(|c: char| c.is_ascii_digit()))
}

/// One pin of each line: of pins joined by resistors or on one net, the first
fn lines(cx: &Ctx, pins: &[PinId]) -> Vec<(PinId, NetId)> {
    let mut out: Vec<(PinId, NetId)> = Vec::new();
    for pin in pins {
        let Some(net) = cx.board().pin(*pin).net else {
            continue;
        };
        let joined = out
            .iter()
            .any(|(_, other)| reached(cx, *other, Mode::Dc, PARTS_MAX).contains(&net));
        if !joined {
            out.push((*pin, net));
        }
    }
    out
}

/// The signals of bus peripherals that several pins of a part carry to lines of their own
fn doubled(cx: &Ctx, carried: &BTreeMap<PinId, Carried>) -> Vec<Finding> {
    let b = cx.board();
    let mut groups: BySignal = BTreeMap::new();
    for (pin, c) in carried {
        if is_bus(&c.signal.peripheral) {
            let key = (
                b.pin(*pin).part,
                c.signal.peripheral.as_str(),
                c.signal.signal.as_str(),
            );
            groups.entry(key).or_default().push(*pin);
        }
    }
    let mut out = Vec::new();
    for ((part, peripheral, signal), pins) in groups {
        let lines = lines(cx, &pins);
        if lines.len() < 2 {
            continue;
        }
        let name = format!("{peripheral}_{signal}");
        let places: Vec<String> = lines
            .iter()
            .map(|(pin, net)| format!("{} on {}", shown(b, *pin), b.net(*net).name))
            .collect();
        let mut f = cx
            .finding(&META)
            .part(part)
            .nets(lines.iter().map(|(_, net)| *net))
            .related_pins(lines.iter().map(|(pin, _)| *pin))
            .message(format!(
                "{name} goes to {} lines: {}. One signal of a peripheral serves one line",
                lines.len(),
                and_list(&places)
            ));
        for (pin, _) in &lines {
            if let Some(c) = carried.get(pin) {
                f = f.fact(
                    format!("{} function", shown(b, *pin)),
                    &name,
                    c.source.clone(),
                );
            }
        }
        out.push(
            f.fix("another instance of the peripheral for one of the lines, on pins that have it")
                .build(),
        );
    }
    out
}

/// A pin that shows a peripheral of a part in use
fn in_use(
    cx: &Ctx,
    part: PartId,
    peripheral: &str,
    carried: &BTreeMap<PinId, Carried>,
) -> Option<PinId> {
    let of_part = carried
        .iter()
        .find(|(pin, c)| cx.board().pin(**pin).part == part && c.signal.peripheral == peripheral)
        .map(|(pin, _)| *pin);
    of_part.or_else(|| {
        usb_links(cx, Mode::Logic, PARTS_MAX)
            .into_iter()
            .filter(|link| link.mcu == part)
            .map(|link| link.dp)
            .find(|dp| {
                functions(cx, *dp).is_some_and(|signals| {
                    signals
                        .iter()
                        .any(|s| s.peripheral == peripheral && s.signal == "DP")
                })
            })
    })
}

/// The finding on a part that uses several peripherals of a group of which only one can run
fn excluded(
    cx: &Ctx,
    part: PartId,
    entry: &PartEntry,
    group: &Exclusive,
    carried: &BTreeMap<PinId, Carried>,
) -> Option<Finding> {
    let b = cx.board();
    let used: Vec<(&str, PinId)> = group
        .peripherals
        .iter()
        .filter_map(|p| Some((p.as_str(), in_use(cx, part, p, carried)?)))
        .collect();
    if used.len() < 2 {
        return None;
    }
    let places: Vec<String> = used
        .iter()
        .map(|(name, pin)| format!("{name} ({})", shown(b, *pin)))
        .collect();
    let names: Vec<&str> = used.iter().map(|(name, _)| *name).collect();
    Some(
        cx.finding(&META)
            .part(part)
            .nets(used.iter().filter_map(|(_, pin)| b.pin(*pin).net))
            .related_pins(used.iter().map(|(_, pin)| *pin))
            .message(format!(
                "{} uses {}, which share {} and cannot run at the same time",
                b.part(part).designator,
                and_list(&places),
                group.share
            ))
            .fact(
                format!("{} share", and_list(&names)),
                format!("{} ({})", group.share, group.doc),
                Provenance::PartDb {
                    file: entry.file.clone(),
                    entry: entry.entry.clone(),
                },
            )
            .fix("an MCU whose peripherals run together, or firmware that never needs both at once")
            .build(),
    )
}

inventory::submit!(Registered(&Mux7));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bus_peripherals() {
        for p in ["USART1", "FDCAN2", "CAN", "USB_OTG_FS", "I2C1", "SPI3"] {
            assert!(is_bus(p), "{p}");
        }
        for p in ["TIM1", "RCC", "ADC1", "PIO0", "COMP1", "LPTIM1"] {
            assert!(!is_bus(p), "{p}");
        }
    }

    #[test]
    fn signals_and_peripherals_used_twice() {
        // U1 has USART1_TX on two lines, U2 two transceivers on FDCAN1, U3 USB beside CAN. Right or not judged: U4
        // with a timer channel on two pins, two pins joined by resistors, and a second USART2_TX that serves nothing;
        // U5 with CAN alone
        let found = crate::testing::fingerprints(&Mux7, "mux-7_signal_on_two_pins");
        assert_eq!(
            found,
            [
                "MUX-7:net /CAN3_RX|net /USB_D+|part U3",
                "MUX-7:net /GPS_RXD|net /MODEM_RXD|part U1",
                "MUX-7:net /MAIN_RXD|net /SPARE_RXD|part U2",
                "MUX-7:net /MAIN_TXD|net /SPARE_TXD|part U2",
            ],
            "{found:?}"
        );
    }
}
