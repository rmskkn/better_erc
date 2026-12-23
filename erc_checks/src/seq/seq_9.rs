//! `SEQ-9` Output capacitors not discharged at power-off for a part that needs a full power-on reset

use crate::mem::card_parts;
use crate::mem::mem_12_supply::{card_supply, shared_supply};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element, Limits, Mode};
use erc_analysis::pins::PinUse;
use erc_analysis::power_states::{Control, Feed};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Seq9;

/// The figure with the voltage a part's supply has to fall below
const OFF_VOLTS: &str = "power_off_volts";

/// The figure with the resistance a switch or regulator puts on its output while it is off
const DISCHARGE: &str = "output_discharge";

static META: CheckMeta = CheckMeta {
    id: "SEQ-9",
    category: "SEQ",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PartDb,
        Need::Conduction,
        Need::PowerStates,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "card_off_volts",
            default: 0.5,
            unit: "V",
            doc: "the voltage the supply of an SD card has to fall below in a power cycle (SD Physical Layer Simplified Specification 9.10 section 6.4.1.3)",
            choices: &[],
        },
        Param {
            name: "off_time",
            default: 0.1,
            unit: "s",
            doc: "how long firmware is taken to keep a supply off in a power cycle",
            choices: &[],
        },
    ],
};

/// A part that starts anew only once its supply has fallen far enough
struct Load {
    part: PartId,
    pins: Vec<PinId>,
    net: NetId,
    volts: f64,
    source: Provenance,
}

/// A resistance from a rail to ground while its switch is off
struct Leak {
    ohms: f64,
    parts: Vec<PartId>,
    source: Provenance,
}

/// How a rail falls once it is off
struct Fall {
    farads: f64,
    capacitors: BTreeSet<PartId>,
    leaks: Vec<Leak>,
    /// Seconds to the lowest voltage a load asks for; `None` with nothing but the loads to discharge it
    seconds: Option<f64>,
}

impl Check for Seq9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The rails that firmware switches, with an SD card or a part whose data gives the voltage its supply has to fall
    /// below, and capacitors that the switch and the resistors to ground do not discharge that far in time. A load
    /// switch or regulator whose data says nothing of a discharge is left out; a transistor has none.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut rails: BTreeMap<(PartId, NetId), (&Feed, Vec<Load>)> = BTreeMap::new();
        for load in loads(cx) {
            if let Some(feed) = switch(cx, load.net) {
                let (_, on) = rails
                    .entry((feed.part, feed.to))
                    .or_insert_with(|| (feed, Vec::new()));
                on.push(load);
            }
        }
        rails
            .into_values()
            .filter_map(|(feed, loads)| {
                let fall = fall(cx, feed, &loads)?;
                let slow = fall
                    .seconds
                    .is_none_or(|seconds| seconds > cx.param(&META, "off_time"));
                slow.then(|| finding(cx, feed, &loads, &fall))
            })
            .collect()
    }
}

/// The cards in sockets, and the parts with [`OFF_VOLTS`] in the part database, once for each supply
fn loads(cx: &Ctx) -> Vec<Load> {
    let b = cx.board();
    let mut out: Vec<Load> = card_parts(cx)
        .into_iter()
        .filter(|part| cx.classes().get(*part).is_connector())
        .filter_map(|part| {
            let (pin, net) = card_supply(cx, part)?;
            Some(Load {
                part,
                pins: vec![pin],
                net,
                volts: cx.param(&META, "card_off_volts"),
                source: cx.param_source(&META, "card_off_volts"),
            })
        })
        .collect();
    for (part, entry) in &cx.part_data().entries {
        let figure = entry.data.figures.get(OFF_VOLTS).and_then(|f| f.max);
        let Some(volts) = figure.filter(|_| cx.fitted(*part)) else {
            continue;
        };
        let mut supplies: BTreeMap<NetId, Vec<PinId>> = BTreeMap::new();
        for pin in cx
            .pins()
            .of_part(cx.view(), *part, |what| what == PinUse::Supply)
        {
            if let Some(net) = b.pin(pin).net {
                supplies.entry(net).or_default().push(pin);
            }
        }
        out.extend(supplies.into_iter().map(|(net, pins)| Load {
            part: *part,
            pins,
            net,
            volts,
            source: Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            },
        }));
    }
    out
}

/// The part that takes a load's supply off when a pin of a programmable part tells it to. A switch that a person works
/// stays off for longer.
fn switch<'c>(cx: &'c Ctx, net: NetId) -> Option<&'c Feed> {
    let nets = shared_supply(cx, net);
    let programmed = |pin: PinId| {
        let part = cx.board().pin(pin).part;
        cx.classes().get(part).is_programmable()
    };
    cx.power_states().switches(net).into_iter().find(|feed| {
        nets.contains(&feed.to)
            && !nets.contains(&feed.from)
            && matches!(&feed.control.value, Control::Driven { driver, .. } if programmed(*driver))
    })
}

/// `None` without capacitors, when something else may discharge the rail, or when a value is not known
fn fall(cx: &Ctx, feed: &Feed, loads: &[Load]) -> Option<Fall> {
    let nets = shared_supply(cx, feed.to);
    let mut leaks: Vec<Leak> = Vec::new();
    if !cx.classes().get(feed.part).is_transistor() {
        leaks.push(own_discharge(cx, feed.part)?);
    }
    let mut farads = 0.0;
    let mut capacitors: BTreeSet<PartId> = BTreeSet::new();
    for net in &nets {
        for edge in cx.conduction().edges_at(*net) {
            let far = edge.far(*net);
            let ground = cx.power().is_ground(far);
            match edge.element {
                Element::Capacitor(Some(value)) if ground => {
                    farads += value;
                    capacitors.insert(edge.part);
                }
                Element::Capacitor(None) if ground => return None,
                Element::Resistor(_) if !nets.contains(&far) => {
                    leaks.extend(leak(cx, edge, far)?);
                }
                Element::Transistor { .. } | Element::PassGate | Element::Switch if ground => {
                    return None;
                }
                _ => {}
            }
        }
    }
    if capacitors.is_empty() {
        return None;
    }
    let conductance: f64 = leaks.iter().map(|leak| 1.0 / leak.ohms).sum();
    let seconds = if leaks.is_empty() {
        None
    } else {
        let tree = cx.power_tree();
        let from = tree.volts(feed.to).or_else(|| tree.volts(feed.from))?;
        let to = loads.iter().map(|load| load.volts).reduce(f64::min)?;
        Some(farads / conductance * (from / to).max(1.0).ln())
    };
    Some(Fall {
        farads,
        capacitors,
        leaks,
        seconds,
    })
}

/// What the part data says a switch or regulator does to its output while it is off
fn own_discharge(cx: &Ctx, part: PartId) -> Option<Leak> {
    let entry = cx.part_data().get(part)?;
    let figure = entry.data.figures.get(DISCHARGE)?;
    Some(Leak {
        ohms: figure.max.or(figure.typ).filter(|ohms| *ohms > 0.0)?,
        parts: vec![part],
        source: Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        },
    })
}

/// The way to ground through a resistor on the rail that leads to `far`: nothing inside for one that ends elsewhere,
/// such as a pull-up. `None` when a value does not read.
fn leak(cx: &Ctx, edge: &Edge, far: NetId) -> Option<Option<Leak>> {
    let Element::Resistor(first) = edge.element else {
        return Some(None);
    };
    let mut ohms = first?;
    let mut parts = vec![edge.part];
    if !cx.power().is_ground(far) {
        if cx.power().is_power_net(far) {
            return Some(None);
        }
        let graph = cx.conduction();
        let on = graph
            .reach(cx.power(), far, Mode::Dc, Limits::default())
            .into_iter()
            .find(|path| {
                cx.power().is_ground(path.end)
                    && path.edges.iter().all(|i| {
                        let next = &graph.edges[*i];
                        next.part != edge.part && matches!(next.element, Element::Resistor(_))
                    })
            });
        let Some(path) = on else {
            return Some(None);
        };
        ohms += path.ohms?;
        parts.extend(graph.parts(&path));
    }
    let source = Provenance::Derived {
        rule: "the resistors from the rail to ground".to_owned(),
    };
    Some((ohms > 0.0).then_some(Leak {
        ohms,
        parts,
        source,
    }))
}

fn finding(cx: &Ctx, feed: &Feed, loads: &[Load], fall: &Fall) -> Finding {
    let b = cx.board();
    let rail = &b.net(feed.to).name;
    let switch = &b.part(feed.part).designator;
    let held = format!(
        "{rail} keeps the charge of {} ({}) when {switch} switches it off",
        designators(cx, fall.capacitors.iter().copied()),
        format_si(fall.farads, Unit::Farad),
    );
    let how = match fall.seconds {
        None => "nothing but its loads discharges it".to_owned(),
        Some(seconds) => format!(
            "it takes {:.0} ms to discharge through {}",
            seconds * 1e3,
            designators(cx, fall.leaks.iter().flat_map(|leak| leak.parts.clone())),
        ),
    };
    let wants: Vec<String> = loads
        .iter()
        .map(|load| {
            format!(
                "{} has to fall below {}",
                pin_list(cx, &load.pins),
                format_si(load.volts, Unit::Volt)
            )
        })
        .collect();
    let mut f = cx
        .finding(&META)
        .part(feed.part)
        .net(feed.to)
        .related_parts(loads.iter().map(|load| load.part))
        .related_pins(loads.iter().flat_map(|load| load.pins.clone()))
        .related_parts(fall.capacitors.iter().copied())
        .related_parts(fall.leaks.iter().flat_map(|leak| leak.parts.clone()))
        .candidate()
        .message(format!(
            "{held}, and {how}: {} for a full power-on reset, which a short off time may not reach",
            wants.join(", ")
        ))
        .fact(
            format!("{switch} switches {rail}"),
            "by a pin",
            feed.control.source.clone(),
        );
    for load in loads {
        f = f.fact(
            format!("{} off voltage", b.part(load.part).designator),
            format_si(load.volts, Unit::Volt),
            load.source.clone(),
        );
    }
    for leak in &fall.leaks {
        f = f.fact(
            format!(
                "discharge by {}",
                designators(cx, leak.parts.iter().copied())
            ),
            format_si(leak.ohms, Unit::Ohm),
            leak.source.clone(),
        );
    }
    if fall.seconds.is_some() {
        f = f.fact(
            "off_time",
            format!("{:.0} ms", cx.param(&META, "off_time") * 1e3),
            cx.param_source(&META, "off_time"),
        );
    }
    f.fix(
        "a load switch with output discharge, a transistor that discharges the rail while the switch is off, or a \
         resistor to ground sized for the off time",
    )
    .build()
}

inventory::submit!(Registered(&Seq9));

#[cfg(test)]
mod tests {
    #[test]
    fn rails_that_keep_their_charge() {
        // Q1 switches the card in J1 and Q2 the expander U2 with nothing to discharge the rail, Q3 the card in J3 with
        // 100 kΩ. Right: Q4 with 1 kΩ, U5 (a load switch with a discharge of its own), U3 that is always on
        let found = crate::testing::fingerprints(&super::Seq9, "seq-9_switched_supplies");
        assert_eq!(
            found,
            [
                "SEQ-9:net /VDD_CARD1|part Q1",
                "SEQ-9:net /VDD_CARD3|part Q3",
                "SEQ-9:net /VDD_EXP|part Q2",
            ],
            "{found:?}"
        );
    }
}
