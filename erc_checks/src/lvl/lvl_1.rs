//! `LVL-1` Pull-up or divider to a voltage the pin on it is not made for

use super::level_links::{
    Driver, Limit, Line, Link, Network, Rail, Relief, links, logic_drive, rail, too_high, too_low,
};
use crate::meta::*;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_analysis::value::format_si;
use erc_model::part_data::PullSide;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lvl1;

static META: CheckMeta = CheckMeta {
    id: "LVL-1",
    category: "LVL",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PinThresholds,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "current_min",
            default: 10e-6,
            unit: "A",
            doc: "the least current from the higher rail into the pin's supply that counts",
            choices: &[],
        },
        Param {
            name: "above_supply",
            default: 0.3,
            unit: "V",
            doc: "how far a pull-up may go above the supply of a push-pull output",
            choices: &[],
        },
        Param {
            name: "clamp_resistor",
            default: 100.0,
            unit: "ohm",
            doc: "the least series resistance in front of a clamp diode on the board",
            choices: &[],
        },
        Param {
            name: "ttl_high",
            default: 2.0,
            unit: "V",
            doc: "the high threshold taken at most for an input without one in the part data",
            choices: &[],
        },
    ],
};

/// What a level does to the pin that sees it
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Wrong {
    AboveMaximum,
    /// Above the supply of an output that drives high from it
    AboveOutput,
    /// Above the supply of a translator's pull-up inside
    AbovePullUp,
    BelowThreshold,
}

/// A pin with the wrong level from the resistors on its line
struct Seen {
    pin: PinId,
    net: NetId,
    supply: Option<Rail>,
    volts: f64,
    limit: Limit,
}

/// One cause: a kind of fault, the resistors' rails and the part that sees it
type Key = (Wrong, BTreeSet<NetId>, PartId);

/// The pins of one cause, with the resistors to the rails
#[derive(Default)]
struct Cause {
    seen: Vec<Seen>,
    resistors: BTreeSet<PartId>,
}

impl Check for Lvl1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The lines with a resistor to a rail that are no open-drain lines, by the level the resistors give while
    /// nothing drives: above the absolute maximum of a pin, above the supply of a push-pull output, or below the
    /// high threshold of an input that nothing else drives. An open-drain line and a driver that is too high itself
    /// are `LVL-2`'s and `LVL-10`'s, an enable of a converter is `RAIL-15`'s, a divider into an ADC `ANA-13`'s and
    /// `ANA-20`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let driven_too_high = driven_too_high(cx);
        let mut causes: BTreeMap<Key, Cause> = BTreeMap::new();
        let mut done: BTreeSet<NetId> = BTreeSet::new();
        for net in signal_nets(cx) {
            if done.contains(&net) {
                continue;
            }
            let Some(network) = Network::around(cx, net) else {
                continue;
            };
            done.extend(&network.nets);
            let line = Line::on(cx, &network);
            let rails = network.pull_up_rails(cx);
            if rails.is_empty() || line.pulled() || driven_analog(cx, &network) {
                continue;
            }
            let resistors = resistors(cx, &network, &rails);
            for (wrong, seen) in judged(cx, &network, &line, &rails) {
                if driven_too_high.contains(&seen.pin) {
                    continue;
                }
                let part = cx.board().pin(seen.pin).part;
                let cause = causes.entry((wrong, rails.clone(), part)).or_default();
                cause.resistors.extend(&resistors);
                cause.seen.push(seen);
            }
        }
        causes
            .into_iter()
            .filter_map(|((wrong, rails, part), cause)| finding(cx, wrong, &rails, part, &cause))
            .collect()
    }
}

/// The nets with a logic pin, rails and grounds left out
fn signal_nets(cx: &Ctx) -> BTreeSet<NetId> {
    let b = cx.board();
    cx.view()
        .fitted_components()
        .flat_map(|part| b.part(part).pins.iter().copied())
        .filter(|pin| logic_drive(cx, *pin).is_some())
        .filter_map(|pin| b.pin(pin).net)
        .filter(|net| !cx.power().is_power_net(*net))
        .collect()
}

/// The inputs whose driver puts them above their maximum, with or without the resistors to a rail
fn driven_too_high(cx: &Ctx) -> BTreeSet<PinId> {
    let any = Relief {
        own_clamp: 0.0,
        clamp_ohms: f64::INFINITY,
    };
    links(cx)
        .into_iter()
        .filter(|link| too_high(cx, link, any).is_some())
        .map(|link| link.receiver)
        .collect()
}

/// Whether an amplifier, a converter or a switch on the network sets a level that is no logic level
fn driven_analog(cx: &Ctx, network: &Network) -> bool {
    let b = cx.board();
    network
        .nets
        .iter()
        .flat_map(|net| net_pins(b, *net))
        .filter(|pin| cx.fitted(b.pin(*pin).part))
        .any(|pin| {
            cx.classes().get(b.pin(pin).part) == PartClass::Opamp
                || matches!(
                    cx.pins().what(pin),
                    Some(
                        PinUse::AnalogOutput
                            | PinUse::PowerOutput
                            | PinUse::SwitchNode
                            | PinUse::Supply
                            | PinUse::InternalSupply
                            | PinUse::Reference
                            | PinUse::Channel
                    )
                )
        })
}

/// The resistors of a network that end at one of `rails`
fn resistors(cx: &Ctx, network: &Network, rails: &BTreeSet<NetId>) -> BTreeSet<PartId> {
    network
        .nets
        .iter()
        .flat_map(|net| {
            cx.conduction()
                .edges_at(*net)
                .filter(|edge| matches!(edge.element, Element::Resistor(_)))
                .filter(move |edge| rails.contains(&edge.far(*net)))
        })
        .map(|edge| edge.part)
        .collect()
}

/// Whether the vendor's data gives an MCU's pin an ADC input
fn has_adc(cx: &Ctx, pin: PinId) -> bool {
    cx.mcu_pins().pins.get(&pin).is_some_and(|m| {
        m.signals
            .iter()
            .any(|s| s.peripheral.starts_with("ADC") && s.signal.starts_with("IN"))
    })
}

/// A converter's enable, which `RAIL-15` judges
fn is_converter_enable(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    cx.pins().what(pin).is_some_and(PinUse::is_enable)
        && cx.power_tree().of_part(part).next().is_some()
}

/// The pins of a line whose level is wrong while only the resistors set it
fn judged(cx: &Ctx, network: &Network, line: &Line, rails: &BTreeSet<NetId>) -> Vec<(Wrong, Seen)> {
    let tree = cx.power_tree();
    let grounded = network.grounded(cx);
    let relief = Relief {
        own_clamp: 0.0,
        clamp_ohms: cx.param(&META, "clamp_resistor"),
    };
    let link = |pin: PinId| -> Option<(NetId, Link)> {
        let net = cx.board().pin(pin).net?;
        let (volts, ohms) = network.level_with(cx, None, net, &|n| tree.volts(n))?;
        let link = Link {
            driver: Driver::PullUp {
                rails: rails.clone(),
            },
            receiver: pin,
            receiver_rail: rail(cx, pin),
            volts,
            ohms,
            released: None,
        };
        Some((net, link))
    };
    let flows =
        |link: &Link, limit: f64| link.volts - limit >= cx.param(&META, "current_min") * link.ohms;
    let mut out = Vec::new();
    for &pin in line.inputs.iter().chain(&line.either) {
        if is_converter_enable(cx, pin) || (grounded && has_adc(cx, pin)) {
            continue;
        }
        let Some((net, link)) = link(pin) else {
            continue;
        };
        let undriven = line.outputs.is_empty() && line.either.is_empty();
        let found = if let Some(limit) = too_high(cx, &link, relief) {
            flows(&link, limit.volts).then_some((Wrong::AboveMaximum, limit))
        } else if let Some(limit) = above_inner_pull_up(cx, &link) {
            flows(&link, limit.volts).then_some((Wrong::AbovePullUp, limit))
        } else if undriven && !grounded {
            too_low(cx, &link, cx.param(&META, "ttl_high"))
                .map(|limit| (Wrong::BelowThreshold, limit))
        } else {
            None
        };
        out.extend(found.map(|(wrong, limit)| (wrong, seen(net, link, limit))));
    }
    for &pin in &line.outputs {
        if cx.pins().drive(pin) != Some(Drive::PushPull) {
            continue;
        }
        let Some((net, link)) = link(pin) else {
            continue;
        };
        let Some(supply) = link.receiver_rail.clone() else {
            continue;
        };
        let highest = supply.volts + cx.param(&META, "above_supply");
        if link.volts > highest && flows(&link, supply.volts) {
            let limit = Limit {
                volts: supply.volts,
                source: supply.source,
            };
            out.push((Wrong::AboveOutput, seen(net, link, limit)));
        }
    }
    out
}

/// The supply of a translator's pin with a pull-up inside, when the level goes above it: the pull-up carries current
/// back into that supply as long as the line is high
fn above_inner_pull_up(cx: &Ctx, link: &Link) -> Option<Limit> {
    let translator = cx
        .classes()
        .get(cx.board().pin(link.receiver).part)
        .is_translator();
    let pull = cx.pins().get(link.receiver)?.pull.as_ref()?;
    let supply = link.receiver_rail.as_ref()?;
    let highest = supply.volts + cx.param(&META, "above_supply");
    (translator && pull.value.side == PullSide::Up && link.volts > highest).then(|| Limit {
        volts: supply.volts,
        source: pull.source.clone(),
    })
}

fn seen(net: NetId, link: Link, limit: Limit) -> Seen {
    Seen {
        pin: link.receiver,
        net,
        supply: link.receiver_rail,
        volts: link.volts,
        limit,
    }
}

fn finding(
    cx: &Ctx,
    wrong: Wrong,
    rails: &BTreeSet<NetId>,
    part: PartId,
    cause: &Cause,
) -> Option<Finding> {
    let b = cx.board();
    let off = |s: &&Seen| (s.volts - s.limit.volts).abs();
    let worst = cause.seen.iter().max_by(|a, b| off(a).total_cmp(&off(b)))?;
    let pins: Vec<PinId> = cause.seen.iter().map(|s| s.pin).collect();
    let names: Vec<&str> = rails.iter().map(|net| b.net(*net).name.as_str()).collect();
    let limit = format_si(worst.limit.volts, Unit::Volt);
    let (name, consequence, fix) = match wrong {
        Wrong::AboveMaximum => (
            "absolute maximum",
            format!("above the absolute maximum of {limit}"),
            "the resistor to the rail that supplies the pin, or a divider sized for it",
        ),
        Wrong::AboveOutput => (
            "output supply",
            format!(
                "above the {limit} that supplies this output: while it is high, current flows back into its supply"
            ),
            "the resistor to the rail that supplies the output, an open-drain output, or a translator",
        ),
        Wrong::AbovePullUp => (
            "supply of the pull-up inside",
            format!(
                "above the {limit} behind the pull-up inside this pin: while the line is high, current flows back into that supply"
            ),
            "the resistor to the rail that supplies this side of the translator, or none beside the pull-up inside",
        ),
        Wrong::BelowThreshold => (
            "high threshold",
            format!("below the {limit} that the pin needs for a high"),
            "the resistor to the rail that supplies the pin",
        ),
    };
    let mut f = cx
        .finding(&META)
        .part(part)
        .nets(cause.seen.iter().map(|s| s.net))
        .related_parts(cause.resistors.iter().copied())
        .related_pins(pins.iter().copied())
        .related_nets(rails.iter().copied())
        .related_nets(
            cause
                .seen
                .iter()
                .filter_map(|s| s.supply.as_ref())
                .map(|r| r.net),
        )
        .message(format!(
            "{} to {} {} {} on {}, {consequence}",
            designators(cx, cause.resistors.iter().copied()),
            and_list(&names),
            if cause.resistors.len() == 1 {
                "puts"
            } else {
                "put"
            },
            format_si(worst.volts, Unit::Volt),
            pin_list(cx, &pins),
        ));
    if matches!(wrong, Wrong::AboveOutput | Wrong::AbovePullUp) {
        f = f.severity(Severity::Warning);
    }
    let mut sources: BTreeSet<NetId> = rails.clone();
    sources.extend(worst.supply.iter().map(|r| r.net));
    for net in sources {
        if let Some(voltage) = cx.power_tree().voltage(net) {
            f = f.fact(
                format!("{} voltage", b.net(net).name),
                format_si(voltage.value.0.nominal, Unit::Volt),
                voltage.source.clone(),
            );
        }
    }
    if let Some(supply) = &worst.supply {
        f = f.fact(
            format!("{} supply", b.pin_name(worst.pin)),
            &b.net(supply.net).name,
            supply.source.clone(),
        );
    }
    let source: Provenance = worst.limit.source.clone();
    if wrong != Wrong::AboveOutput {
        f = f.fact(format!("{} {name}", b.pin_name(worst.pin)), limit, source);
    }
    Some(
        f.input("level", worst.volts)
            .input(name, worst.limit.volts)
            .fix(fix)
            .build(),
    )
}

inventory::submit!(Registered(&Lvl1));

#[cfg(test)]
mod tests {
    #[test]
    fn resistors_to_another_voltage() {
        // On 3.3 V: the input U1 with a button pulled up to 5 V, U3 behind a divider that leaves 4.3 V, and the
        // output U4 pulled up to 5 V; the input U6 on 3.3 V with a button pulled up to 1.8 V. Right: U2 pulled up to
        // its own rail, U7 behind a divider to 3 V, U8 (takes 5 V), 1 MΩ before U9, and U10 behind 1 kΩ and a clamp
        // diode. U12, pulled up to 5 V by an open drain, is LVL-10's. U13 is a 1.8 V translator side with a pull-up inside, pulled up to 3.3 V; right: U14 to its own rail
        let found = crate::testing::fingerprints(&super::Lvl1, "lvl-1_foreign_pull_ups");
        assert_eq!(
            found,
            [
                "LVL-1:net /BUTTON_HIGH|part U1",
                "LVL-1:net /BUTTON_LOW|part U6",
                "LVL-1:net /DIVIDED_HIGH|part U3",
                "LVL-1:net /OD_A|part U13",
                "LVL-1:net /STATUS|part U4"
            ],
            "{found:?}"
        );
    }
}
