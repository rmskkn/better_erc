//! `ETH-6` RMII REF_CLK direction wrong

use super::eth_straps::{Setting, datasheet, phys, pin_of, setting};
use crate::meta::*;
use crate::text::pin_list;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_analysis::value::format_si;
use erc_model::part_data::{RefClkPin, StrapSets};
use erc_model::{NetId, PartClass, PinId, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Eth6;

/// The RMII reference clock, hertz (TI SNLA076 section 3.1)
const REF_CLK: f64 = 50e6;

static META: CheckMeta = CheckMeta {
    id: "ETH-6",
    category: "ETH",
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
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_series",
        default: 1000.0,
        unit: "ohm",
        doc: "most resistance between a clock source and the pin it feeds; more is a pull or a divider",
        choices: &[],
    }],
};

/// What a pin on a reference clock line does
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    /// Drives a clock, 50 MHz unless its part says otherwise
    Source,
    /// Drives a clock of another frequency
    OtherClock,
    /// Gives no clock
    Quiet,
    /// May give one
    Unclear,
}

/// A PHY in RMII mode
struct Rmii {
    /// The pins that wait for the clock
    takes: Vec<PinId>,
    /// The pins that would carry the clock out, and whether they do as strapped
    gives: Vec<(PinId, Role)>,
    /// The places in the datasheet of both
    docs: BTreeSet<String>,
}

impl Check for Eth6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The line of each reference clock pin of a PHY in RMII mode, its direction read from the straps: two clock
    /// sources on it, or an input (of the PHY, or of an MCU's MAC on the PHY's clock output) on a line where every
    /// pin is known and none gives 50 MHz
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let links: Vec<Rmii> = phys(cx).iter().filter_map(|phy| rmii(cx, phy)).collect();
        let known: BTreeMap<PinId, Role> = links
            .iter()
            .flat_map(|l| {
                let takes = l.takes.iter().map(|p| (*p, Role::Quiet));
                takes.chain(l.gives.iter().copied())
            })
            .collect();
        let mut both: BTreeSet<Vec<PinId>> = BTreeSet::new();
        let mut out = Vec::new();
        for link in &links {
            let mut waiting: BTreeSet<PinId> = BTreeSet::new();
            let mut others: BTreeSet<PinId> = BTreeSet::new();
            let pins = link.gives.iter().map(|(p, _)| *p);
            for pin in link.takes.iter().copied().chain(pins) {
                let Some(net) = connected(cx, pin) else {
                    continue;
                };
                let line = line(cx, net, &known);
                let with = |role: Role| {
                    let of_role = line.iter().filter(move |(_, r)| **r == role);
                    of_role.map(|(p, _)| *p).collect::<Vec<PinId>>()
                };
                let (sources, other) = (with(Role::Source), with(Role::OtherClock));
                let drivers: BTreeSet<PinId> = sources.iter().chain(&other).copied().collect();
                if drivers.len() > 1 {
                    let drivers: Vec<PinId> = drivers.into_iter().collect();
                    if both.insert(drivers.clone()) {
                        out.push(clash(cx, link, &drivers));
                    }
                } else if sources.is_empty() && with(Role::Unclear).is_empty() {
                    let inputs = line.keys().copied();
                    let inputs = inputs.filter(|p| link.takes.contains(p) || mac_input(cx, *p));
                    waiting.extend(inputs);
                    others.extend(other);
                }
            }
            if !waiting.is_empty() {
                out.push(no_source(cx, link, &waiting, &others));
            }
        }
        out
    }
}

/// The reference clock pins of a PHY that is strapped to RMII, or has no other interface
fn rmii(cx: &Ctx, phy: &super::eth_straps::Phy) -> Option<Rmii> {
    let interface = setting(cx, phy, |s| match s {
        StrapSets::Rmii(level) => Some(level),
        _ => None,
    });
    if matches!(interface, Setting::Off | Setting::Unclear) {
        return None;
    }
    let gives_clock = setting(cx, phy, |s| match s {
        StrapSets::RefClkOut(level) => Some(level),
        _ => None,
    });
    let mut link = Rmii {
        takes: Vec::new(),
        gives: Vec::new(),
        docs: BTreeSet::new(),
    };
    for data in &phy.entry.data.pins {
        let Some(way) = data.rmii_ref_clk else {
            continue;
        };
        let Some(pin) = pin_of(cx, phy.part, data) else {
            continue;
        };
        link.docs.insert(data.doc.clone());
        match way {
            RefClkPin::In if matches!(gives_clock, Setting::None | Setting::Off) => {
                link.takes.push(pin);
            }
            RefClkPin::In => {}
            RefClkPin::Out => {
                let role = match gives_clock {
                    Setting::None | Setting::On => Role::Source,
                    Setting::Off => Role::Quiet,
                    Setting::Unclear => Role::Unclear,
                };
                link.gives.push((pin, role));
            }
        }
    }
    Some(link)
}

/// The pins on a net and the nets it conducts to over little resistance, with what each does
fn line(cx: &Ctx, net: NetId, known: &BTreeMap<PinId, Role>) -> BTreeMap<PinId, Role> {
    let max = cx.param(&META, "max_series");
    let paths = cx
        .conduction()
        .reach(cx.power(), net, Mode::Ac, Limits::default());
    let far = paths
        .iter()
        .filter(|p| p.ohms.is_none_or(|r| r <= max))
        .map(|p| p.end);
    std::iter::once(net)
        .chain(far)
        .filter(|n| !cx.power().is_power_net(*n))
        .flat_map(|n| net_pins(cx.board(), n))
        .filter(|p| cx.fitted(cx.board().pin(*p).part))
        .map(|p| (p, known.get(&p).copied().unwrap_or_else(|| role(cx, p))))
        .collect()
}

/// What the pin of a part other than an RMII PHY does on the line
fn role(cx: &Ctx, pin: PinId) -> Role {
    let part = cx.board().pin(pin).part;
    let class = cx.classes().get(part);
    let (what, drive) = (cx.pins().what(pin), cx.pins().drive(pin));
    if class == PartClass::Oscillator {
        let drives = matches!(drive, Some(Drive::PushPull | Drive::Tristate));
        return if !drives && what != Some(PinUse::ClockOut) {
            Role::Unclear
        } else if frequency(cx, pin).is_some_and(|f| (f / REF_CLK - 1.0).abs() > 0.01) {
            Role::OtherClock
        } else {
            Role::Source
        };
    }
    let passive = class.is_resistor()
        || class.is_capacitor()
        || class.is_diode()
        || class.is_dc_tie()
        || matches!(
            class,
            PartClass::Inductor | PartClass::Crystal | PartClass::TestPoint
        );
    let input = drive == Some(Drive::Input)
        || matches!(what, Some(PinUse::CrystalIn | PinUse::CrystalOut))
        || mac_input(cx, pin);
    if passive || input {
        Role::Quiet
    } else {
        Role::Unclear
    }
}

/// The frequency an oscillator's value states, hertz
fn frequency(cx: &Ctx, pin: PinId) -> Option<f64> {
    let value = cx.values().get(cx.board().pin(pin).part);
    value.value.filter(|_| value.unit == Some(Unit::Hertz))
}

/// Whether the pin is an MCU's RMII reference clock input and can give no clock itself
fn mac_input(cx: &Ctx, pin: PinId) -> bool {
    cx.mcu_pins().pins.get(&pin).is_some_and(|mcu| {
        let ref_clk = mcu
            .signals
            .iter()
            .any(|s| s.peripheral.starts_with("ETH") && s.signal == "REF_CLK");
        ref_clk && !mcu.signals.iter().any(|s| s.signal.starts_with("MCO"))
    })
}

/// The finding on two sources on one line
fn clash(cx: &Ctx, link: &Rmii, drivers: &[PinId]) -> Finding {
    let mut f = cx
        .finding(&META)
        .pins(drivers.iter().copied())
        .message(format!(
            "RMII reference clock: {} drive one line against each other",
            pin_list(cx, drivers)
        ));
    for doc in &link.docs {
        f = f.fact("reference clock pin", "as strapped", datasheet(doc));
    }
    f.fix("one source: the PHY strapped to take the clock, or the other source removed")
        .build()
}

/// The finding on inputs that nothing gives 50 MHz
fn no_source(
    cx: &Ctx,
    link: &Rmii,
    waiting: &BTreeSet<PinId>,
    others: &BTreeSet<PinId>,
) -> Finding {
    let pins: Vec<PinId> = waiting.iter().copied().collect();
    let mut message = format!(
        "RMII reference clock: nothing gives {} the 50 MHz, and the PHY is not strapped to make it",
        pin_list(cx, &pins)
    );
    for pin in others {
        if let Some(f) = frequency(cx, *pin) {
            message.push_str(&format!(
                "; {} gives {}",
                pin_list(cx, &[*pin]),
                format_si(f, Unit::Hertz)
            ));
        }
    }
    let mut f = cx
        .finding(&META)
        .pins(pins)
        .related_pins(others.iter().copied())
        .message(message);
    for doc in &link.docs {
        f = f.fact("reference clock pin", "as strapped", datasheet(doc));
    }
    f.fix("a 50 MHz oscillator to the PHY and the MAC, or, where the PHY can make the clock, its strap at that level")
        .build()
}

inventory::submit!(Registered(&Eth6));

#[cfg(test)]
mod tests {
    #[test]
    fn reference_clock_sources() {
        // Right: U3 strapped to give the clock, with a crystal; U5 and its MCU fed by the oscillator Y4; U9 fed by a
        // connector, which may carry any clock
        let found = crate::testing::fingerprints(&super::Eth6, "eth-6_ref_clk_direction");
        assert_eq!(
            found,
            [
                "ETH-6:pin U1.24|pin U2.5",
                "ETH-6:pin U7.14|pin Y5.3",
                "ETH-6:pin U8.5",
            ],
            "{found:?}"
        );
    }
}
