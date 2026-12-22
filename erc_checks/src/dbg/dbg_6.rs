//! `DBG-6` Power rails not monitored by an ADC

use super::power_paths::{carries, supply};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element, Limits, Mode};
use erc_analysis::feed::{Link, LinkKind, SourceKind};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse};
use erc_analysis::power_tree::ConverterKind;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// The most parts between a rail and the pin that measures it: a switched divider, a series resistor and a mux
const MEASURE_PARTS_MAX: usize = 4;

/// The most parts between a controller's pin and the enable or gate it drives
const DRIVE_PARTS_MAX: usize = 3;

pub struct Dbg6;

static META: CheckMeta = CheckMeta {
    id: "DBG-6",
    category: "DBG",
    severity: Severity::Suggestion,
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
    params: &[],
};

impl Check for Dbg6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// On a board whose MCU has an ADC: each supply from outside the board that feeds a converter, and each rail that
    /// firmware switches onto a connector or selects from several rails, when no ADC, current monitor or amplifier
    /// input reads it. One finding per supply or rail.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let meters: BTreeSet<PartId> = cx
            .view()
            .fitted_components()
            .filter(|p| matches!(cx.classes().get(*p), PartClass::Mcu | PartClass::Soc))
            .filter(|p| {
                cx.board()
                    .part(*p)
                    .pins
                    .iter()
                    .any(|pin| converts(cx, *pin))
            })
            .collect();
        if meters.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<Finding> = inputs(cx, &meters)
            .iter()
            .map(|input| input_finding(cx, &meters, input))
            .collect();
        out.extend(
            switched(cx)
                .iter()
                .map(|(net, rail)| switched_finding(cx, &meters, *net, rail)),
        );
        out
    }
}

/// Whether an MCU's pin is an ADC input: by the vendor's pin data, else by the function chosen or the pin's name
fn converts(cx: &Ctx, pin: PinId) -> bool {
    if cx.pins().what(pin) == Some(PinUse::AnalogInput) {
        return true;
    }
    match cx.mcu_pins().pins.get(&pin) {
        Some(can) => can
            .signals
            .iter()
            .any(|s| s.peripheral.starts_with("ADC") && s.signal.starts_with("IN")),
        None => {
            cx.pins().what(pin) == Some(PinUse::Gpio)
                && cx.board().pin(pin).name.to_uppercase().contains("ADC")
        }
    }
}

fn programmable(cx: &Ctx, part: PartId) -> bool {
    cx.classes().get(part).is_programmable()
}

/// Whether a controller runs from one of `nets`: it then measures its supply against its internal reference, and
/// what holds it up needs no report
fn runs_controller(cx: &Ctx, nets: &BTreeSet<NetId>) -> bool {
    nets.iter()
        .flat_map(|net| net_pins(cx.board(), *net))
        .any(|pin| {
            let part = cx.board().pin(pin).part;
            cx.fitted(part) && programmable(cx, part) && cx.pins().what(pin) == Some(PinUse::Supply)
        })
}

/// Whether anything reads the voltage of one of `nets`
fn measured(cx: &Ctx, nets: &BTreeSet<NetId>) -> bool {
    let limits = Limits {
        parts_max: MEASURE_PARTS_MAX,
        stop_at_power: true,
    };
    nets.iter().any(|&net| {
        let paths = cx.conduction().reach(cx.power(), net, Mode::Logic, limits);
        let mut ends = paths
            .into_iter()
            .map(|path| path.end)
            .filter(|end| !cx.power().is_power_net(*end));
        net_pins(cx.board(), net).any(|pin| reads(cx, pin))
            || ends.any(|end| {
                net_pins(cx.board(), end)
                    .any(|pin| reads(cx, pin) && (dedicated(cx, pin) || for_measuring(cx, end)))
            })
    })
}

/// Whether a pin can read a voltage: an ADC input of an MCU, or an analog or sense input of another IC (an ADC, a
/// current monitor, a buffer amplifier, a comparator)
fn reads(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let class = cx.classes().get(part);
    if !cx.fitted(part) || !class.is_ic() {
        return false;
    }
    if class.is_programmable() {
        return converts(cx, pin);
    }
    !matches!(class, PartClass::Regulator { .. } | PartClass::LoadSwitch) && dedicated(cx, pin)
}

/// Whether a pin does nothing but read a voltage; an MCU's port may as well have a pull-up on it
fn dedicated(cx: &Ctx, pin: PinId) -> bool {
    matches!(
        cx.pins().what(pin),
        Some(PinUse::AnalogInput | PinUse::Sense)
    )
}

/// Whether the resistors on an MCU's port are there to measure: a divider to ground, or a series resistor to a port
/// that nothing else uses. Else they are a pull-up.
fn for_measuring(cx: &Ctx, net: NetId) -> bool {
    let divided = cx.conduction().edges_at(net).any(|edge| {
        matches!(edge.element, Element::Resistor(_)) && cx.power().is_ground(edge.far(net))
    });
    let users = net_pins(cx.board(), net)
        .map(|pin| cx.board().pin(pin).part)
        .filter(|part| {
            let class = cx.classes().get(*part);
            let passive =
                class.is_resistor() || class.is_capacitor() || class == PartClass::TestPoint;
            cx.fitted(*part) && !passive
        })
        .count();
    divided || users == 1
}

/// A supply from outside the board
struct Input {
    /// The rails the converters take it from
    rails: BTreeSet<NetId>,
    converters: BTreeSet<PartId>,
    /// The connectors and batteries it comes in by
    from: BTreeSet<PartId>,
}

/// The unmeasured supplies from outside that feed the converters of the board, on a ground of the `meters`
fn inputs(cx: &Ctx, meters: &BTreeSet<PartId>) -> Vec<Input> {
    let converters = &cx.power_tree().converters;
    let made: BTreeSet<NetId> = converters
        .iter()
        .filter(|c| c.kind != ConverterKind::LoadSwitch)
        .filter_map(|c| c.output)
        .collect();
    let mut done: BTreeSet<NetId> = BTreeSet::new();
    let mut out = Vec::new();
    for c in converters {
        let Some(input) = c.power_input.filter(|net| !done.contains(net)) else {
            continue;
        };
        let nets = whole_supply(cx, input);
        done.extend(&nets);
        let fed = converters
            .iter()
            .filter(|c| c.power_input.is_some_and(|net| nets.contains(&net)));
        let found = Input {
            rails: fed.clone().filter_map(|c| c.power_input).collect(),
            converters: fed.map(|c| c.part).collect(),
            from: nets
                .iter()
                .flat_map(|net| cx.feeds().sources_on(*net))
                .filter(|s| matches!(s.kind, SourceKind::Connector | SourceKind::Battery))
                .map(|s| s.part)
                .collect(),
        };
        let in_reach = found
            .converters
            .iter()
            .any(|part| meters.iter().any(|meter| share_ground(cx, *part, *meter)));
        if !found.from.is_empty()
            && nets.is_disjoint(&made)
            && in_reach
            && !runs_controller(cx, &nets)
            && !measured(cx, &nets)
        {
            out.push(found);
        }
    }
    out
}

/// The nets a supply is on, in front of its switches and diodes and behind them
fn whole_supply(cx: &Ctx, net: NetId) -> BTreeSet<NetId> {
    let pass = |l: &Link| {
        carries(l)
            || matches!(
                l.kind,
                LinkKind::Diode | LinkKind::Switch | LinkKind::Transistor
            )
    };
    let mut nets = BTreeSet::from([net]);
    loop {
        let mut wider: BTreeSet<NetId> = cx
            .feeds()
            .region(nets.iter().copied(), &pass)
            .into_keys()
            .collect();
        for c in &cx.power_tree().converters {
            if c.kind == ConverterKind::LoadSwitch
                && let (Some(from), Some(to)) = (c.power_input, c.output)
                && (wider.contains(&from) || wider.contains(&to))
            {
                wider.extend([from, to]);
            }
        }
        if wider.len() == nets.len() {
            return nets;
        }
        nets = wider;
    }
}

/// Whether two parts have a ground in common, or grounds joined at DC
fn share_ground(cx: &Ctx, a: PartId, b: PartId) -> bool {
    let grounds = |part: PartId| -> BTreeSet<NetId> {
        cx.pins()
            .of_part(cx.view(), part, |u| u == PinUse::Ground)
            .filter_map(|pin| cx.board().pin(pin).net)
            .filter(|net| cx.power().is_ground(*net))
            .collect()
    };
    let others = grounds(b);
    grounds(a).into_iter().any(|net| {
        others.contains(&net)
            || cx
                .power()
                .ground_group(net)
                .is_some_and(|group| !group.grounds.is_disjoint(&others))
    })
}

/// A rail that firmware switches
#[derive(Default)]
struct Switched {
    /// The load switches, regulators, transistors and analog switches that pass it
    by: BTreeSet<PartId>,
    /// The rails it comes from
    from: BTreeSet<NetId>,
    /// The connectors it leaves the board by
    to: BTreeSet<PartId>,
}

/// The unmeasured rails that firmware switches onto a connector or selects from several rails
fn switched(cx: &Ctx) -> BTreeMap<NetId, Switched> {
    let b = cx.board();
    let power = cx.power();
    let converters = &cx.power_tree().converters;
    let mut found: BTreeMap<NetId, Switched> = BTreeMap::new();
    for c in converters {
        let Some(output) = c.output else { continue };
        let enable = c.enable.and_then(|pin| b.pin(pin).net);
        if enable.is_some_and(|net| driven(cx, net, DRIVE_PARTS_MAX)) && !flagged(cx, c.part) {
            let rail = found.entry(output).or_default();
            rail.by.insert(c.part);
            rail.from.extend(c.power_input);
        }
    }
    let made: BTreeSet<NetId> = converters.iter().filter_map(|c| c.output).collect();
    for net in power.rails.keys().filter(|net| !made.contains(net)) {
        for (part, from) in switches_onto(cx, *net) {
            let rail = found.entry(*net).or_default();
            rail.by.insert(part);
            rail.from.insert(from);
        }
    }
    let mut done: BTreeSet<NetId> = BTreeSet::new();
    found.retain(|net, rail| {
        let nets = supply(cx, [*net]);
        rail.to = nets
            .iter()
            .flat_map(|n| cx.feeds().sources_on(*n))
            .filter(|s| s.kind == SourceKind::Connector)
            .map(|s| s.part)
            .collect();
        let new = done.is_disjoint(&nets);
        done.extend(&nets);
        new && (!rail.to.is_empty() || rail.from.len() > 1)
            && !feeds_converter(cx, &nets)
            && !runs_controller(cx, &nets)
            && !measured(cx, &nets)
    });
    found
}

/// The transistors and analog switches that firmware turns on to pass another rail to `net`, with that rail. Two
/// transistors in series, back to back, count as one.
fn switches_onto(cx: &Ctx, net: NetId) -> Vec<(PartId, NetId)> {
    let power = cx.power();
    let mut out = Vec::new();
    for edge in cx.conduction().edges_at(net) {
        let far = edge.far(net);
        let firmware = match edge.element {
            Element::Transistor { control } => {
                control.is_some_and(|gate| driven(cx, gate, DRIVE_PARTS_MAX))
            }
            Element::PassGate => selected(cx, edge.part),
            _ => false,
        };
        if !firmware || power.is_ground(far) {
            continue;
        }
        if power.is_rail(far) {
            out.push((edge.part, far));
            continue;
        }
        let behind = cx
            .conduction()
            .edges_at(far)
            .filter(|next: &&Edge| matches!(next.element, Element::Transistor { .. }))
            .map(|next| next.far(far))
            .find(|rail| *rail != net && power.is_rail(*rail));
        out.extend(behind.map(|rail| (edge.part, rail)));
    }
    out
}

/// Whether firmware drives a select or enable input of an analog switch
fn selected(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    b.part(part)
        .pins
        .iter()
        .filter(|pin| cx.pins().drive(**pin) == Some(Drive::Input))
        .filter_map(|pin| b.pin(*pin).net)
        .any(|net| driven(cx, net, DRIVE_PARTS_MAX))
}

/// Whether a port of a controller or an I/O expander, or a logic output, drives `net`, directly, through resistors, or by the gate of
/// a transistor that pulls it to ground
fn driven(cx: &Ctx, net: NetId, parts_left: usize) -> bool {
    let b = cx.board();
    if cx.power().is_power_net(net) {
        return false;
    }
    let port = net_pins(b, net).any(|pin| {
        let part = b.pin(pin).part;
        let class = cx.classes().get(part);
        let expands = matches!(class, PartClass::Logic { .. })
            && cx
                .pins()
                .drive(pin)
                .is_some_and(|d| !matches!(d, Drive::Input | Drive::OpenSource));
        cx.fitted(part) && class.is_ic() && (expands || cx.pins().what(pin) == Some(PinUse::Gpio))
    });
    if port {
        return true;
    }
    if parts_left == 0 {
        return false;
    }
    cx.conduction().edges_at(net).any(|edge| {
        let far = edge.far(net);
        match edge.element {
            Element::Resistor(_) => driven(cx, far, parts_left - 1),
            Element::Transistor {
                control: Some(gate),
            } => gate != net && cx.power().is_ground(far) && driven(cx, gate, parts_left - 1),
            _ => false,
        }
    })
}

/// Whether a power-good or fault output of a switch tells a controller about its output
fn flagged(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    cx.pins()
        .of_part(cx.view(), part, |u| {
            matches!(u, PinUse::PowerGood | PinUse::Interrupt)
        })
        .filter_map(|pin| b.pin(pin).net)
        .any(|net| {
            net_pins(b, net).any(|pin| {
                let reader = b.pin(pin).part;
                cx.fitted(reader) && programmable(cx, reader)
            })
        })
}

/// Whether a converter takes its power from one of `nets` or behind a diode on them: a supply rather than an output
fn feeds_converter(cx: &Ctx, nets: &BTreeSet<NetId>) -> bool {
    let behind = cx.feeds().reach(nets.iter().copied(), &|l: &Link| {
        carries(l) || l.kind == LinkKind::Diode
    });
    cx.power_tree()
        .converters
        .iter()
        .filter_map(|c| c.power_input)
        .any(|net| behind.contains_key(&net))
}

fn names(cx: &Ctx, nets: &BTreeSet<NetId>) -> String {
    let names: Vec<&str> = nets
        .iter()
        .map(|net| cx.board().net(*net).name.as_str())
        .collect();
    and_list(&names)
}

fn input_finding(cx: &Ctx, meters: &BTreeSet<PartId>, input: &Input) -> Finding {
    let feeds = if input.rails.len() == 1 {
        "feeds"
    } else {
        "feed"
    };
    cx.finding(&META)
        .nets(input.rails.iter().copied())
        .related_parts(input.converters.iter().copied())
        .related_parts(input.from.iter().copied())
        .related_parts(meters.iter().copied())
        .message(format!(
            "{} {feeds} {} from {}, and no ADC input measures it: {} cannot tell a weak supply from a good one",
            names(cx, &input.rails),
            designators(cx, input.converters.iter().copied()),
            designators(cx, input.from.iter().copied()),
            designators(cx, meters.iter().copied())
        ))
        .fix("a divider from the input to a free ADC pin, with a small capacitor at the pin; or a supply monitor on I2C where the current matters too")
        .build()
}

fn switched_finding(cx: &Ctx, meters: &BTreeSet<PartId>, net: NetId, rail: &Switched) -> Finding {
    let name = &cx.board().net(net).name;
    let by = designators(cx, rail.by.iter().copied());
    let what = if rail.from.len() > 1 {
        format!("{by} connects {name} to {}", names(cx, &rail.from))
    } else {
        format!(
            "{by} switches {name}, which leaves the board on {}",
            designators(cx, rail.to.iter().copied())
        )
    };
    cx.finding(&META)
        .net(net)
        .related_parts(rail.by.iter().copied())
        .related_nets(rail.from.iter().copied())
        .related_parts(rail.to.iter().copied())
        .related_parts(meters.iter().copied())
        .message(format!(
            "{what}, and no ADC input measures it: {} cannot tell what voltage is really there",
            designators(cx, meters.iter().copied())
        ))
        .fix("a divider from the rail to a free ADC pin, with a small capacitor at the pin; or a supply monitor on I2C where the current matters too")
        .build()
}

inventory::submit!(Registered(&Dbg6));

#[cfg(test)]
mod tests {
    #[test]
    fn rails_nothing_measures() {
        // +VIN_A from J1 feeds U2, and only a pull-up goes from it to U1; U5 switches +5V_EXT onto J3; U6 selects
        // +VREF_IO. Right: +VIN_B has a divider, U7's output +5V_AUX too, U8 reports its fault, +3V3_SENS stays on
        // the board
        let found = crate::testing::fingerprints(&super::Dbg6, "dbg-6_unmeasured_rails");
        assert_eq!(
            found,
            [
                "DBG-6:net /+5V_EXT",
                "DBG-6:net /+VIN_A",
                "DBG-6:net /+VREF_IO"
            ],
            "{found:?}"
        );
    }
}
