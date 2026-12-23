//! `RAIL-11` Feedback divider sensing the wrong node

use super::{MAX_FEED, designators, feeds_power, pin_list};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::divider::Divider;
use erc_analysis::feed::{Link, LinkKind, SourceKind};
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::pins::{Drive, PinUse};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Rail11;

static META: CheckMeta = CheckMeta {
    id: "RAIL-11",
    category: "RAIL",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
    ],
    overlaps: &[],
    params: &[
        MAX_FEED,
        Param {
            name: "max_drop",
            default: 0.01,
            unit: "",
            doc: "the largest drop across a series resistor at the regulator's rated current, as a fraction of the rail's voltage",
            choices: &[],
        },
    ],
};

/// What a regulator holds at its set voltage
struct Sensed {
    net: NetId,
    /// The divider's resistors, none when the feedback pin sits on the rail itself
    divider: Vec<PartId>,
}

/// What a pin on the sensed node means for its load
enum At {
    /// Draws no load current
    Idle,
    /// The part carries the load current on to this net
    Exit(NetId),
}

/// The one way the load current leaves the sensed node
struct Exit {
    parts: BTreeSet<PartId>,
    far: NetId,
    loads: Vec<PinId>,
}

/// The drop across series resistors at the regulator's rated output current
struct Loss {
    ohms: f64,
    amps: f64,
    volts: f64,
    rail: f64,
    rating: Provenance,
    rail_source: Provenance,
}

impl Check for Rail11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The regulators whose divider's top (or feedback pin) sits on their output with the whole load behind one
    /// ferrite, inductor, resistor, transistor or load switch, and those whose divider's top sits on a rail another
    /// converter makes
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power_tree()
            .converters
            .iter()
            .filter_map(|c| {
                let (output, feedback) = (c.output?, c.feedback?);
                let sensed = sensed(cx, feedback)?;
                let node = node(cx, sensed.net);
                if node.contains(&output) || at_inductor(cx, c, &node) {
                    load_behind(cx, c, feedback, &sensed, &node)
                } else {
                    other_rail(cx, c, output, feedback, &sensed)
                }
            })
            .collect()
    }
}

/// The net at the top of the divider on a feedback pin, or the rail the pin sits on
fn sensed(cx: &Ctx, feedback: PinId) -> Option<Sensed> {
    let net = cx.board().pin(feedback).net?;
    if cx.power().is_rail(net) {
        return Some(Sensed {
            net,
            divider: Vec::new(),
        });
    }
    let d = Divider::at(cx.view(), cx.classes(), cx.values(), cx.power(), net)?;
    Some(Sensed {
        net: d.top.end,
        divider: d.parts(),
    })
}

/// The nets at the same DC voltage as `net`: joined by 0 Ω resistors, jumpers and net ties
fn node(cx: &Ctx, net: NetId) -> BTreeSet<NetId> {
    cx.feeds()
        .region([net], &|l: &Link| l.transparent())
        .into_keys()
        .collect()
}

/// Whether the output inductor of a buck converter ends on `node`. A net with no rail's name there is not the
/// converter's output in the power tree: the rail behind the ferrite is.
fn at_inductor(cx: &Ctx, c: &Converter, node: &BTreeSet<NetId>) -> bool {
    let Some(switch) = c.switch_node.filter(|_| c.kind == ConverterKind::Buck) else {
        return false;
    };
    cx.feeds()
        .links_at(switch)
        .filter(|l| l.kind == LinkKind::Inductor)
        .filter_map(|l| l.other(switch))
        .any(|n| node.contains(&n))
}

/// The finding on a regulator that senses in front of the part its whole load sits behind
fn load_behind(
    cx: &Ctx,
    c: &Converter,
    feedback: PinId,
    sensed: &Sensed,
    node: &BTreeSet<NetId>,
) -> Option<Finding> {
    let b = cx.board();
    let exit = exit(cx, c, node)?;
    let resistors = exit
        .parts
        .iter()
        .all(|p| cx.classes().get(*p).is_resistor());
    let drop = if resistors {
        let drop = resistor_drop(cx, c, sensed.net, &exit.parts)?;
        if drop.volts <= cx.param(&META, "max_drop") * drop.rail {
            return None;
        }
        Some(drop)
    } else {
        None
    };
    let regulator = &b.part(c.part).designator;
    let across = designators(cx, exit.parts.iter().copied());
    let lost = drop.as_ref().map_or_else(
        || "its drop is not regulated".to_owned(),
        |d| {
            format!(
                "it drops {} ({:.1} %) at the rated {} of {regulator}",
                format_si(d.volts, Unit::Volt),
                d.volts / d.rail * 100.0,
                format_si(d.amps, Unit::Ampere)
            )
        },
    );
    let mut f = cx
        .finding(&META)
        .net(sensed.net)
        .pin(feedback)
        .parts(exit.parts.iter().copied())
        .related_nets([exit.far])
        .related_pins(exit.loads.iter().copied())
        .related_parts(sensed.divider.iter().copied())
        .message(format!(
            "{regulator} regulates {}, but its whole load {} sits behind {across} on {}: {lost}",
            b.net(sensed.net).name,
            pin_list(cx, &exit.loads),
            b.net(exit.far).name
        ));
    if let Some(d) = drop {
        for p in &exit.parts {
            if let Some(source) = &cx.values().get(*p).source {
                f = f.fact(
                    &b.part(*p).designator,
                    cx.values().get(*p).text.clone(),
                    source.clone(),
                );
            }
        }
        f = f
            .fact(
                format!("{regulator} rated output current"),
                format_si(d.amps, Unit::Ampere),
                d.rating,
            )
            .fact(
                format!("{} voltage", b.net(sensed.net).name),
                format_si(d.rail, Unit::Volt),
                d.rail_source,
            )
            .input("resistance", d.ohms)
            .input("current", d.amps)
            .input("rail", d.rail);
    }
    Some(
        f.fix("take the feedback from the load side, with the datasheet's guidance for a filter or a switch inside the loop, or take the part out of the load's path")
            .build(),
    )
}

/// The part that carries the whole load current away from the sensed node; `None` when something on the node takes
/// current itself or may do so, when the load is only another converter, which regulates again, and when the far side
/// has another source
fn exit(cx: &Ctx, c: &Converter, node: &BTreeSet<NetId>) -> Option<Exit> {
    let b = cx.board();
    let mut exits: BTreeMap<NetId, BTreeSet<PartId>> = BTreeMap::new();
    for net in node {
        for pin in net_pins(b, *net) {
            let part = b.pin(pin).part;
            if part == c.part || !cx.fitted(part) {
                continue;
            }
            if let At::Exit(far) = at(cx, c, node, pin)? {
                exits.entry(far).or_default().insert(part);
            }
        }
    }
    let through: BTreeSet<PartId> = exits.values().flatten().copied().collect();
    let carries = feeds_power(cx, &META);
    let pass = |l: &Link| carries(l) && !through.contains(&l.part);
    let mut away = exits
        .into_iter()
        .map(|(far, parts)| {
            let region: BTreeSet<NetId> = cx.feeds().region([far], &pass).into_keys().collect();
            (far, parts, region)
        })
        // A current-sense resistor between the inductor and the output is the way in
        .filter(|(_, _, region)| c.switch_node.is_none_or(|sw| !region.contains(&sw)));
    let (Some((far, parts, region)), None) = (away.next(), away.next()) else {
        return None;
    };
    if !region.is_disjoint(node)
        || other_source(cx, c, &parts, &region)
        || senses(cx, c.part, &region)
    {
        return None;
    }
    let tree = cx.power_tree();
    let loads: Vec<PinId> = region
        .iter()
        .filter_map(|n| tree.loads.get(n))
        .flatten()
        .copied()
        .filter(|p| tree.of_part(b.pin(*p).part).next().is_none())
        .collect();
    (!loads.is_empty()).then_some(Exit { parts, far, loads })
}

/// What a pin on the sensed node is to the load current; `None` when it takes current itself, or may
fn at(cx: &Ctx, c: &Converter, node: &BTreeSet<NetId>, pin: PinId) -> Option<At> {
    let b = cx.board();
    let part = b.pin(pin).part;
    let class = cx.classes().get(part);
    let what = cx.pins().what(pin);
    if class.is_led()
        || class == PartClass::TestPoint
        || class.is_mechanical()
        || matches!(what, Some(PinUse::Gate | PinUse::Base))
    {
        return Some(At::Idle);
    }
    let held = |n: &NetId| node.contains(n) || cx.power().is_ground(*n);
    if (class.is_capacitor() || class.is_diode()) && part_nets(b, part).iter().all(held) {
        return Some(At::Idle);
    }
    if class.is_resistor() {
        let ohms = cx.values().get(part).value?;
        if ohms > cx.param(&META, MAX_FEED.name) {
            return Some(At::Idle);
        }
    }
    if class.is_ic() {
        return ic_at(cx, node, part, pin);
    }
    let link = cx.feeds().links.iter().find(|l| l.part == part)?;
    let far = match (node.contains(&link.a), node.contains(&link.b)) {
        (true, true) => return Some(At::Idle),
        (true, false) => link.b,
        (false, true) => link.a,
        (false, false) => return None,
    };
    let own_switch_node = cx.power().switching_nodes.contains(&far)
        && net_pins(b, far).any(|p| b.pin(p).part == c.part);
    if own_switch_node {
        return Some(At::Idle);
    }
    match link.kind {
        LinkKind::Ferrite | LinkKind::Inductor | LinkKind::Resistor => Some(At::Exit(far)),
        LinkKind::Transistor if cx.pins().transistors(cx.view(), part).len() == 1 => {
            Some(At::Exit(far))
        }
        _ => None,
    }
}

/// [`at`] for an IC's pin: a load switch passes the current on, an input takes none
fn ic_at(cx: &Ctx, node: &BTreeSet<NetId>, part: PartId, pin: PinId) -> Option<At> {
    let pins = cx.pins();
    if pins.what(pin) != Some(PinUse::Supply) {
        return (pins.drive(pin) == Some(Drive::Input)).then_some(At::Idle);
    }
    let mut outputs = cx.power_tree().of_part(part);
    let (Some(switch), None) = (outputs.next(), outputs.next()) else {
        return None;
    };
    let switched = switch.kind == ConverterKind::LoadSwitch
        && switch.power_input.is_some_and(|n| node.contains(&n));
    switched.then_some(At::Exit(switch.output?))
}

/// Whether a part other than the regulator and the parts in the way gives power to one of `nets`
fn other_source(
    cx: &Ctx,
    c: &Converter,
    through: &BTreeSet<PartId>,
    nets: &BTreeSet<NetId>,
) -> bool {
    let other = |part: PartId| part != c.part && !through.contains(&part);
    nets.iter().any(|n| {
        cx.feeds()
            .sources_on(*n)
            .iter()
            .any(|s| s.kind != SourceKind::Connector && other(s.part))
    }) || cx
        .power_tree()
        .converters
        .iter()
        .any(|o| other(o.part) && o.output.is_some_and(|n| nets.contains(&n)))
}

/// Whether the regulator has a sense or feedback pin on one of `nets`
fn senses(cx: &Ctx, part: PartId, nets: &BTreeSet<NetId>) -> bool {
    cx.pins()
        .of_part(cx.view(), part, |u| {
            matches!(u, PinUse::Sense | PinUse::Feedback)
        })
        .filter_map(|p| cx.board().pin(p).net)
        .any(|n| nets.contains(&n))
}

/// The drop across resistors in parallel at the regulator's rated current; `None` without a rating, a value or the
/// rail's voltage
fn resistor_drop(
    cx: &Ctx,
    c: &Converter,
    rail: NetId,
    resistors: &BTreeSet<PartId>,
) -> Option<Loss> {
    let entry = cx.part_data().get(c.part)?;
    let amps = entry.data.figures.get("iout_max")?.max?;
    let voltage = cx.power_tree().voltage(rail)?;
    let mut siemens = 0.0;
    for r in resistors {
        siemens += 1.0 / cx.values().get(*r).value?;
    }
    let ohms = 1.0 / siemens;
    Some(Loss {
        ohms,
        amps,
        volts: ohms * amps,
        rail: voltage.value.0.nominal.abs(),
        rating: Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        },
        rail_source: voltage.source.clone(),
    })
}

/// The finding on a regulator whose divider hangs on a rail that another converter makes and its own output does not
/// reach
fn other_rail(
    cx: &Ctx,
    c: &Converter,
    output: NetId,
    feedback: PinId,
    sensed: &Sensed,
) -> Option<Finding> {
    let b = cx.board();
    if sensed.divider.is_empty() || !cx.power().is_rail(sensed.net) {
        return None;
    }
    let pass = feeds_power(cx, &META);
    let own = cx.feeds().region([output], &pass);
    if own.contains_key(&sensed.net) {
        return None;
    }
    let there = cx.feeds().region([sensed.net], &pass);
    let maker = cx.power_tree().converters.iter().find(|m| {
        m.part != c.part
            && m.kind != ConverterKind::LoadSwitch
            && m.output.is_some_and(|n| there.contains_key(&n))
    })?;
    // A pre-regulator may follow the rail behind the regulator it feeds
    if maker.inputs.iter().any(|n| own.contains_key(n)) {
        return None;
    }
    let regulator = &b.part(c.part).designator;
    let (made, watched) = (&b.net(output).name, &b.net(sensed.net).name);
    Some(
        cx.finding(&META)
            .nets([output, sensed.net])
            .pin(feedback)
            .related_parts(sensed.divider.iter().copied().chain([maker.part]))
            .message(format!(
                "{regulator} makes {made}, but its feedback divider {} senses {watched}, which {} makes",
                designators(cx, sensed.divider.iter().copied()),
                b.part(maker.part).designator
            ))
            .fix(format!("connect the top of the divider to {made}"))
            .build(),
    )
}

inventory::submit!(Registered(&Rail11));

#[cfg(test)]
mod tests {
    #[test]
    fn sensing_in_front_of_the_load_path() {
        // The whole load behind the ferrite FB1, the 50 mΩ shunt R20 and the P-MOSFET Q1; U4 senses the rail of U1.
        // U21 senses a net without a rail's name in front of FB21. Right: U5 senses behind its ferrite, U6 feeds one
        // of two loads through one, U7 feeds a linear regulator through one, R21 is 10 mΩ, U22 senses behind FB22
        let found = crate::testing::fingerprints(&super::Rail11, "rail-11_feedback_sense_point");
        assert_eq!(
            found,
            [
                "RAIL-11:net +1V8_D|net +3V3_A|pin U4.4",
                "RAIL-11:net +3V3_A|part FB1|pin U1.4",
                "RAIL-11:net +3V3_B|part R20|pin U2.4",
                "RAIL-11:net +3V3_C|part Q1|pin U3.4",
                "RAIL-11:net /VOUT_J|part FB21|pin U21.4",
            ],
            "{found:?}"
        );
    }
}
