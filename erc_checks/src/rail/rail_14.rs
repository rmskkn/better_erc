//! `RAIL-14` PGOOD output without a pull-up, or pulled to a rail that is not up

use super::{MAX_FEED, feeds_power, pin_list};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_analysis::power_tree::Converter;
use erc_model::part_data::{PullSide, ResetState, WhenOpen};
use erc_model::{NetId, NetKind, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Rail14;

static META: CheckMeta = CheckMeta {
    id: "RAIL-14",
    category: "RAIL",
    severity: Severity::Warning,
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
    overlaps: &[],
    params: &[MAX_FEED],
};

/// What could set the level of a power-good line, and what reads it
#[derive(Default)]
struct Line {
    /// The line's net and the nets joined to it by parts that pass a level
    nets: BTreeSet<NetId>,
    /// The rails those parts lead to
    rails: BTreeSet<NetId>,
    readers: Vec<PinId>,
}

/// What a pin on a power-good line does to its level
enum At {
    /// Neither holds the line high nor reads it
    Idle,
    /// Reads it and is known not to pull it up
    Reads,
    /// Holds it high, or may
    Holds,
}

impl Check for Rail14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The lines of open-drain power-good outputs that something reads and nothing pulls up, and those pulled up
    /// only to rails that come up after the converter the line enables
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut lines: BTreeMap<NetId, Vec<PinId>> = BTreeMap::new();
        for part in cx.view().fitted_components() {
            for pin in cx
                .pins()
                .of_part(cx.view(), part, |u| u == PinUse::PowerGood)
            {
                if let Some(net) = b.pin(pin).net
                    && b.net(net).kind != NetKind::Unconnected
                    && !cx.power().is_power_net(net)
                    && open_drain(cx, pin).is_some()
                {
                    lines.entry(net).or_default().push(pin);
                }
            }
        }
        lines
            .into_iter()
            .filter_map(|(net, outputs)| {
                let line = line(cx, net)?;
                if line.readers.is_empty() {
                    None
                } else if line.rails.is_empty() {
                    Some(no_pull_up(cx, net, &outputs, &line))
                } else {
                    locked(cx, net, &outputs, &line)
                }
            })
            .collect()
    }
}

/// Where it is from that a power-good output is open-drain: its pin type, else assumed for a converter's pin that the
/// symbol draws passive or as an open emitter. `None` for any other output.
fn open_drain(cx: &Ctx, pin: PinId) -> Option<Provenance> {
    let part = cx.board().pin(pin).part;
    let drive = cx.pins().get(pin)?.drive.as_ref();
    match drive.map(|d| d.value) {
        Some(Drive::OpenDrain) => drive.map(|d| d.source.clone()),
        Some(Drive::OpenSource) | None if cx.power_tree().of_part(part).next().is_some() => {
            Some(Provenance::Assumed {
                rule: "a converter's power-good output is open-drain".into(),
            })
        }
        _ => None,
    }
}

/// The line a net is part of; `None` when a pin on it holds it high, or may
fn line(cx: &Ctx, net: NetId) -> Option<Line> {
    let b = cx.board();
    let power = cx.power();
    let mut line = Line::default();
    let mut next = vec![net];
    while let Some(net) = next.pop() {
        if power.is_ground(net) {
            continue;
        }
        if power.is_rail(net) {
            line.rails.insert(net);
            continue;
        }
        if !line.nets.insert(net) {
            continue;
        }
        for pin in net_pins(b, net) {
            if !cx.fitted(b.pin(pin).part) {
                continue;
            }
            match at(cx, pin) {
                At::Idle => {}
                At::Reads => line.readers.push(pin),
                At::Holds => return None,
            }
        }
        next.extend(
            cx.conduction()
                .edges_at(net)
                .filter(|e| {
                    !matches!(
                        e.element,
                        Element::Capacitor(_)
                            | Element::Coupled
                            | Element::Isolated
                            | Element::Buffered
                            | Element::Clamp
                    )
                })
                .map(|e| e.far(net)),
        );
    }
    line.readers.sort();
    Some(line)
}

fn at(cx: &Ctx, pin: PinId) -> At {
    let class = cx.classes().get(cx.board().pin(pin).part);
    if class.is_resistor()
        || class.is_thermistor()
        || class.is_capacitor()
        || class.is_diode()
        || class.is_fuse()
        || class.is_switch()
        || class.is_mechanical()
        || matches!(
            class,
            PartClass::Inductor
                | PartClass::FerriteBead
                | PartClass::NetTie
                | PartClass::Jumper
                | PartClass::TestPoint
        )
    {
        return At::Idle;
    }
    let Some(model) = cx.pins().get(pin) else {
        return At::Holds;
    };
    let what = model.what.as_ref().map(|f| f.value);
    let drive = model.drive.as_ref().map(|f| f.value);
    if class.is_transistor() {
        return match what {
            Some(PinUse::Gate | PinUse::Base) => At::Reads,
            Some(PinUse::Drain | PinUse::Source | PinUse::Collector | PinUse::Emitter) => At::Idle,
            _ => At::Holds,
        };
    }
    let pulls_up = model
        .pull
        .as_ref()
        .is_some_and(|p| p.value.side == PullSide::Up)
        || model
            .reset
            .as_ref()
            .is_some_and(|r| matches!(r.value, ResetState::High | ResetState::PullUp));
    if pulls_up {
        return At::Holds;
    }
    if what == Some(PinUse::PowerGood) {
        return if open_drain(cx, pin).is_some() {
            At::Idle
        } else {
            At::Holds
        };
    }
    let no_pull = model
        .when_open
        .as_ref()
        .is_some_and(|w| w.value == WhenOpen::Forbidden);
    let gate_input = matches!(class, PartClass::Logic { .. }) && drive == Some(Drive::Input);
    let port = class.is_programmable() && what == Some(PinUse::Gpio);
    if port || gate_input || (no_pull && drive == Some(Drive::Input)) {
        At::Reads
    } else if drive == Some(Drive::OpenDrain) {
        At::Idle
    } else {
        At::Holds
    }
}

fn no_pull_up(cx: &Ctx, net: NetId, outputs: &[PinId], line: &Line) -> Finding {
    let b = cx.board();
    let f = cx
        .finding(&META)
        .net(net)
        .pins(outputs.iter().copied())
        .related_pins(line.readers.iter().copied())
        .message(format!(
            "{} on {} is open-drain with no pull-up, and {} reads it: nothing on the board drives it high",
            pin_list(cx, outputs),
            b.net(net).name,
            pin_list(cx, &line.readers)
        ));
    with_drive(cx, f, outputs)
        .fix("a pull-up (10 to 100 kΩ) to a rail that is up before the line is read")
        .build()
}

/// The finding on a line that enables a converter and is pulled up only to rails that need this converter
fn locked(cx: &Ctx, net: NetId, outputs: &[PinId], line: &Line) -> Option<Finding> {
    let b = cx.board();
    // A controller on the line may drive it high by itself
    let driven = line
        .readers
        .iter()
        .any(|p| cx.classes().get(b.pin(*p).part).is_programmable());
    if driven {
        return None;
    }
    let (held, enable) = cx.power_tree().converters.iter().find_map(|c| {
        let enable = c.enable?;
        let on_line = b.pin(enable).net.is_some_and(|n| line.nets.contains(&n));
        let high = cx.pins().what(enable)?.runs_high()?;
        let after = on_line && high && line.rails.iter().all(|r| needs(cx, *r, c));
        after.then_some((c, enable))
    })?;
    let rails: Vec<&str> = line.rails.iter().map(|r| b.net(*r).name.as_str()).collect();
    let converter = &b.part(held.part).designator;
    let f = cx
        .finding(&META)
        .net(net)
        .pins(outputs.iter().copied())
        .pin(enable)
        .related_nets(line.rails.iter().copied())
        .message(format!(
            "{} on {} enables {converter} and is pulled up only to {}, which needs {converter}: the line never goes high and {converter} never starts",
            pin_list(cx, outputs),
            b.net(net).name,
            and_list(&rails)
        ));
    Some(
        with_drive(cx, f, outputs)
            .fix(format!(
                "pull the line up to a rail that is up before {converter}, such as its input"
            ))
            .build(),
    )
}

/// Adds where it is from that each output is open-drain
fn with_drive<'c, 'a>(
    cx: &Ctx,
    f: crate::finding::FindingBuilder<'c, 'a>,
    outputs: &[PinId],
) -> crate::finding::FindingBuilder<'c, 'a> {
    outputs.iter().fold(f, |f, p| match open_drain(cx, *p) {
        Some(source) => f.fact(cx.board().pin_name(*p), "open-drain", source),
        None => f,
    })
}

/// Whether a rail is up only while `converter` runs: following it back through the one part that makes each rail
/// leads there. A rail with a connector or a second source on it needs none for certain.
fn needs(cx: &Ctx, rail: NetId, converter: &Converter) -> bool {
    let tree = cx.power_tree();
    let pass = feeds_power(cx, &META);
    let mut seen = BTreeSet::new();
    let mut net = rail;
    while seen.insert(net) {
        let region = cx.feeds().region([net], &pass);
        let made_here = |c: &&Converter| c.output.is_some_and(|n| region.contains_key(&n));
        let mut makers: BTreeSet<PartId> = tree
            .converters
            .iter()
            .filter(made_here)
            .map(|c| c.part)
            .collect();
        makers.extend(
            region
                .keys()
                .flat_map(|n| cx.feeds().sources_on(*n))
                .map(|s| s.part),
        );
        let (Some(maker), 1) = (makers.first().copied(), makers.len()) else {
            return false;
        };
        let Some(made) = tree.of_part(maker).find(made_here) else {
            return false;
        };
        if maker == converter.part {
            return made.output == converter.output;
        }
        let Some(input) = made.power_input else {
            return false;
        };
        net = input;
    }
    false
}

inventory::submit!(Registered(&Rail14));

#[cfg(test)]
mod tests {
    #[test]
    fn power_good_lines() {
        // U1: read by the MCU with no pull-up. U2: pulled up to the output of U3, which it enables. U4: enables U5
        // with no pull-up. Right: U6 pulled up to the input, U7 to its own output, U8 unused, U9 to a connector
        let found = crate::testing::fingerprints(&super::Rail14, "rail-14_power_good_pull_ups");
        assert_eq!(
            found,
            [
                "RAIL-14:net /PG1|pin U1.6",
                "RAIL-14:net /PG2|pin U2.6|pin U3.5",
                "RAIL-14:net /PG4|pin U4.6",
            ],
            "{found:?}"
        );
    }
}
