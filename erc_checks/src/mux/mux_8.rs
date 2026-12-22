//! `MUX-8` 5 V net on a pin that is not 5 V tolerant where the part has tolerant pins to choose from

use super::mux_7::chosen;
use crate::lvl::level_links::{
    Driver, Fault, Limit, Link, Network, Relief, faults, links, rail, too_high,
};
use crate::meta::*;
use crate::text::{and_list, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::graph::{net_degree, net_pins};
use erc_analysis::pins::{Drive, PinUse};
use erc_analysis::value::format_si;
use erc_model::{PinId, Unit};
use std::collections::BTreeSet;

pub struct Mux8;

static META: CheckMeta = CheckMeta {
    id: "MUX-8",
    category: "MUX",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PinFunctions,
        Need::PartDb,
        Need::Conduction,
    ],
    overlaps: &["LVL-10"],
    params: &[
        Param {
            name: "own_clamp_current",
            default: 1e-3,
            unit: "A",
            doc: "the current through a series resistor or divider that an input's own clamp diode takes without a finding",
            choices: &[],
        },
        Param {
            name: "clamp_resistor",
            default: 100.0,
            unit: "ohm",
            doc: "the least series resistance in front of a clamp diode on the board",
            choices: &[],
        },
    ],
};

/// Most pins the message names as places for the signal
const NAMED_MAX: usize = 3;

impl Check for Mux8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The faults of `LVL-10` on the pins of an MCU, and the pins a rail or pull-ups alone hold too high, where each
    /// of these pins has a free one beside it that takes the voltage. The finding has the subjects of `LVL-10`'s and
    /// so stands in for it; without such a pin `LVL-10` speaks.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let relief = Relief {
            own_clamp: cx.param(&META, "own_clamp_current"),
            clamp_ohms: cx.param(&META, "clamp_resistor"),
        };
        let judged = |links: Vec<Link>| -> Vec<(Link, Limit)> {
            links
                .into_iter()
                .filter_map(|link| {
                    let limit = too_high(cx, &link, relief)?;
                    Some((link, limit))
                })
                .collect()
        };
        let (transceivers, driven): (Vec<Link>, Vec<Link>) = links(cx)
            .into_iter()
            .partition(|link| link.transceiver_side(cx).is_some());
        let known: BTreeSet<PinId> = transceivers
            .iter()
            .chain(&driven)
            .map(|link| link.receiver)
            .collect();
        let held = held(cx, &known);
        faults(cx, judged(driven))
            .iter()
            .chain(&faults(cx, judged(held)))
            .filter_map(|fault| finding(cx, fault))
            .collect()
    }
}

/// The MCU ports a rail or pull-ups hold while nothing drives the line, without those in `known`
fn held(cx: &Ctx, known: &BTreeSet<PinId>) -> Vec<Link> {
    let ports = cx.mcu_pins().pins.keys().copied();
    ports
        .filter(|pin| !known.contains(pin) && cx.pins().what(*pin) == Some(PinUse::Gpio))
        .filter_map(|pin| held_link(cx, pin))
        .collect()
}

fn held_link(cx: &Ctx, pin: PinId) -> Option<Link> {
    let net = cx.board().pin(pin).net?;
    if cx.power().is_ground(net) {
        return None;
    }
    let (rails, volts, ohms) = if cx.power().is_power_net(net) {
        (BTreeSet::from([net]), cx.power_tree().volts(net)?, 0.0)
    } else {
        let network = Network::around(cx, net)?;
        let rails = network.pull_up_rails(cx);
        if rails.is_empty() || another_drives(cx, &network, pin) {
            return None;
        }
        let (volts, ohms) = network.level_with(cx, None, net, &|n| cx.power_tree().volts(n))?;
        (rails, volts, ohms)
    };
    Some(Link {
        driver: Driver::PullUp { rails },
        receiver: pin,
        receiver_rail: rail(cx, pin),
        volts,
        ohms,
        released: None,
    })
}

/// Whether an IC's output, or an IC's pin of which nothing is known, may set the level of the line
fn another_drives(cx: &Ctx, network: &Network, pin: PinId) -> bool {
    let b = cx.board();
    let own = b.pin(pin).part;
    network
        .nets
        .iter()
        .flat_map(|net| net_pins(b, *net))
        .any(|p| {
            let part = b.pin(p).part;
            part != own
                && cx.fitted(part)
                && cx.classes().get(part).is_ic()
                && matches!(
                    cx.pins().drive(p),
                    None | Some(Drive::PushPull | Drive::Tristate | Drive::OpenSource)
                )
        })
}

/// The unused ports of the receiving MCU that take the link's voltage, with the function chosen for the receiver.
/// A reset, boot or debug pin is no place for the signal.
fn places(cx: &Ctx, link: &Link) -> Vec<PinId> {
    let b = cx.board();
    let mcu = cx.mcu_pins();
    let part = b.pin(link.receiver).part;
    if !mcu.pins.contains_key(&link.receiver) {
        return Vec::new();
    }
    let wanted = chosen(cx, link.receiver);
    let takes = |pin: PinId| {
        let limit = cx.pins().get(pin).and_then(|p| p.abs_max.as_ref());
        let supply = rail(cx, pin).map(|supply| supply.volts);
        limit
            .and_then(|level| level.value.volts(supply))
            .is_some_and(|limit| link.volts <= limit)
    };
    mcu.pins
        .iter()
        .filter(|(pin, data)| {
            let p = b.pin(**pin);
            p.part == part
                && p.net.is_none_or(|net| net_degree(b, net) < 2)
                && mcu.at_reset(**pin).is_empty()
                && wanted.is_none_or(|w| {
                    data.signals
                        .iter()
                        .any(|s| s.peripheral == w.peripheral && s.signal == w.signal)
                })
        })
        .map(|(pin, _)| *pin)
        .filter(|pin| takes(*pin))
        .collect()
}

fn finding(cx: &Ctx, fault: &Fault) -> Option<Finding> {
    let b = cx.board();
    let (link, limit) = fault.links.first()?;
    let free = places(cx, link);
    if free.is_empty() || fault.links.iter().any(|(l, _)| places(cx, l).is_empty()) {
        return None;
    }
    let named = &free[..free.len().min(NAMED_MAX)];
    let more = match free.len() - named.len() {
        0 => String::new(),
        n => format!(" (and {n} more)"),
    };
    let driver = match &link.driver {
        Driver::PullUp { rails } => {
            let names: Vec<&str> = rails.iter().map(|net| b.net(*net).name.as_str()).collect();
            and_list(&names)
        }
        Driver::Pin { .. } => fault.driver_text(cx),
    };
    Some(
        fault
            .describe(cx, cx.finding(&META), "absolute maximum")
            .related_pins(named.iter().copied())
            .message(format!(
                "{driver} puts {} on {}, above the absolute maximum of {}, while {}{more} would take it and {} free",
                format_si(link.volts, Unit::Volt),
                fault.receivers_text(cx),
                format_si(limit.volts, Unit::Volt),
                pin_list(cx, named),
                if free.len() == 1 { "is" } else { "are" },
            ))
            .fix("move the signal to a pin that takes the voltage, and use that pin as a digital input or open drain without its internal pull")
            .build(),
    )
}

inventory::submit!(Registered(&Mux8));

#[cfg(test)]
mod tests {
    #[test]
    fn high_levels_beside_tolerant_pins() {
        // On U1, PA4 is pulled up to 5 V, PA5 is driven by U5 on 5 V, and PA6 is on the +5V rail itself. Right: PB12 of
        // U1 is tolerant, PA7 is behind a divider. U2 has no free tolerant pin, and PA2 of U3 needs USART2_TX, which
        // only pins without tolerance have
        let found = crate::testing::fingerprints(&super::Mux8, "mux-8_tolerant_pins");
        assert_eq!(
            found,
            [
                "MUX-8:net /+5V|net /FAULT|part U1",
                "MUX-8:net /ENCODER|part U1|part U5",
            ],
            "{found:?}"
        );
    }
}
