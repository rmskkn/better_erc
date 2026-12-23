//! `RATE-4` MOSFET Vds rating

use super::rate_11_supply::{database, part_number};
use crate::component::{SAME_REL, fitted_sorted};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Mode};
use erc_analysis::pins::TransistorPins;
use erc_analysis::power_tree::{Span, VoltageBy};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Rate4;

static META: CheckMeta = CheckMeta {
    id: "RATE-4",
    category: "RATE",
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
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// The derating key of the rating
const DERATING: &str = "mosfet_vds";

impl Check for Rate4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each transistor of a fitted part with a drain-source rating in the part database: what it blocks when it is
    /// off, times the derating factor, against the rating
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let factor = cx
            .derating()
            .get(DERATING)
            .expect("mosfet_vds is a derating key");
        let mut out = Vec::new();
        for part in fitted_sorted(cx) {
            let Some(entry) = cx.part_data().get(part) else {
                continue;
            };
            let Some(figure) = entry.data.figures.get("vds_max") else {
                continue;
            };
            let Some(volts) = figure.max else {
                continue;
            };
            let rated = Rated {
                volts,
                doc: &figure.doc,
                source: database(entry),
                factor,
            };
            // The two halves of a dual on one net are one finding
            let mut worst: BTreeMap<NetId, Blocked> = BTreeMap::new();
            for t in cx.pins().transistors(cx.view(), part) {
                let Some(blocked) = blocked(cx, part, &t) else {
                    continue;
                };
                if blocked.volts * factor > volts * (1.0 + SAME_REL)
                    && worst
                        .get(&blocked.net)
                        .is_none_or(|w| w.volts < blocked.volts)
                {
                    worst.insert(blocked.net, blocked);
                }
            }
            out.extend(worst.values().map(|b| finding(cx, part, &rated, b)));
        }
        out
    }
}

/// A drain-source rating with the margin asked of it
struct Rated<'a> {
    volts: f64,
    /// Document and page
    doc: &'a str,
    source: Provenance,
    /// The rating over the blocked voltage
    factor: f64,
}

/// The voltages one end of a channel can be at while the transistor is off
#[derive(Clone, Copy)]
struct End {
    net: NetId,
    min: f64,
    max: f64,
    /// The rail that sets it: the net itself, or the one behind a load or pull-up
    rail: Option<NetId>,
}

impl End {
    fn peak(&self) -> f64 {
        self.min.abs().max(self.max.abs())
    }
}

/// What a transistor blocks
struct Blocked {
    volts: f64,
    /// The end furthest from ground
    net: NetId,
    /// The rails the voltage comes from
    rails: BTreeSet<NetId>,
}

/// The largest voltage between drain and source. Either end may also be at 0 V: the load behind a switch that is
/// off, or a rail that is not up yet.
fn blocked(cx: &Ctx, part: PartId, t: &TransistorPins) -> Option<Blocked> {
    let source = single_net(cx, &t.source)?;
    let drain = single_net(cx, &t.drain)?;
    if source == drain {
        return None;
    }
    let ends: Vec<End> = [(source, drain), (drain, source)]
        .into_iter()
        .filter_map(|(net, other)| end(cx, part, net, other))
        .collect();
    let high = ends.iter().map(|e| e.max).fold(0.0, f64::max);
    let low = ends.iter().map(|e| e.min).fold(0.0, f64::min);
    let furthest = ends
        .iter()
        .max_by(|a, b| a.peak().total_cmp(&b.peak()))
        .filter(|e| e.peak() > 0.0)?;
    Some(Blocked {
        volts: high - low,
        net: furthest.net,
        rails: ends.iter().filter_map(|e| e.rail).collect(),
    })
}

/// The one net some pins are on
fn single_net(cx: &Ctx, pins: &[PinId]) -> Option<NetId> {
    let nets: BTreeSet<NetId> = pins.iter().filter_map(|p| cx.board().pin(*p).net).collect();
    nets.first().copied().filter(|_| nets.len() == 1)
}

/// The voltages of one end of the channel of `part`; `other` is its other end
fn end(cx: &Ctx, part: PartId, net: NetId, other: NetId) -> Option<End> {
    if cx.power().is_ground(net) {
        return Some(End {
            net,
            min: 0.0,
            max: 0.0,
            rail: None,
        });
    }
    let switched = switched_to(cx, net, other);
    // A switching node has the voltage of its rail through the inductor only on average
    let passes_higher = |voltage: &(Span, VoltageBy)| {
        matches!(voltage.1, VoltageBy::Passed(_))
            && switched.is_some_and(|(_, volts)| volts > voltage.0.max)
    };
    if let Some(voltage) = cx.power_tree().voltage(net)
        && !passes_higher(&voltage.value)
    {
        let span = voltage.value.0;
        return Some(End {
            net,
            min: span.min,
            max: span.max,
            rail: Some(net),
        });
    }
    if cx.power().is_rail(net) {
        return None;
    }
    let (rail, volts) = [switched, pulled_to(cx, part, net)]
        .into_iter()
        .flatten()
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    Some(End {
        net,
        min: 0.0,
        max: volts,
        rail: Some(rail),
    })
}

/// The highest rail that another MOSFET connects `net` to, the high side of a half-bridge for one: the net gets there
/// whatever else is on it. A source follower, whose gate a zener holds, stays below its rail.
fn switched_to(cx: &Ctx, net: NetId, other: NetId) -> Option<(NetId, f64)> {
    let graph = cx.conduction();
    let power = cx.power();
    graph
        .edges_at(net)
        .filter(|e| cx.classes().get(e.part).is_mosfet())
        .filter(|e| match e.element {
            Element::Transistor {
                control: Some(gate),
            } => !graph
                .edges_at(gate)
                .any(|g| g.element == Element::Zener && power.is_ground(g.far(gate))),
            _ => false,
        })
        .map(|e| e.far(net))
        .filter(|far| *far != other && !power.is_ground(*far))
        .filter_map(|far| Some((far, cx.power_tree().volts_max(far)?)))
        .filter(|(_, volts)| *volts > 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

/// The highest rail that a load, a pull-up or a diode ties `net` to, which is where the net goes when the transistor
/// is off. `None` when something may hold it lower: a way to a ground or to a lower rail, or a clamp.
fn pulled_to(cx: &Ctx, part: PartId, net: NetId) -> Option<(NetId, f64)> {
    let power = cx.power();
    let graph = cx.conduction();
    let mut seen = BTreeSet::from([net]);
    let mut open = vec![net];
    let mut highest: Option<(NetId, f64)> = None;
    // The lowest rail the net can feed
    let mut held = f64::INFINITY;
    while let Some(at) = open.pop() {
        for edge in graph.edges_at(at).filter(|e| e.part != part) {
            if matches!(edge.element, Element::Zener | Element::Clamp) {
                return None;
            }
            let far = edge.far(at);
            let feeds = edge.passes(at, Mode::Dc);
            let fed = edge.passes(far, Mode::Dc);
            if power.is_ground(far) {
                if feeds {
                    return None;
                }
            } else if let Some(volts) = cx.power_tree().volts_max(far) {
                if feeds {
                    held = held.min(volts);
                }
                if fed && highest.is_none_or(|(_, v)| volts > v) {
                    highest = Some((far, volts));
                }
            } else if power.is_rail(far) {
                if feeds {
                    return None;
                }
            } else if (feeds || fed) && seen.insert(far) {
                open.push(far);
            }
        }
    }
    highest.filter(|(_, volts)| *volts > 0.0 && held >= volts * (1.0 - SAME_REL))
}

fn finding(cx: &Ctx, part: PartId, rated: &Rated, blocked: &Blocked) -> Finding {
    let b = cx.board();
    let volts = |v: f64| format_si(v, Unit::Volt);
    let reference = &b.part(part).designator;
    let head = format!(
        "{reference} ({}) blocks up to {} at {} when it is off",
        part_number(cx, part),
        volts(blocked.volts),
        b.net(blocked.net).name
    );
    let message = if blocked.volts > rated.volts * (1.0 + SAME_REL) {
        format!(
            "{head}, above its drain-source rating of {}",
            volts(rated.volts)
        )
    } else {
        format!(
            "{head}: its drain-source rating of {} is below {} times that",
            volts(rated.volts),
            rated.factor
        )
    };
    let mut f = cx
        .finding(&META)
        .part(part)
        .net(blocked.net)
        .related_nets(blocked.rails.iter().copied())
        .message(message);
    for rail in &blocked.rails {
        if let Some(voltage) = cx.power_tree().voltage(*rail) {
            let name = &b.net(*rail).name;
            let span = voltage.value.0;
            f = f
                .fact(
                    format!("{name} voltage"),
                    volts(if span.max > 0.0 { span.max } else { span.min }),
                    voltage.source.clone(),
                )
                .input(format!("net {name}"), format!("{}..{}", span.min, span.max));
        }
    }
    f.fact(
        "drain-source rating",
        format!("{} ({})", volts(rated.volts), rated.doc),
        rated.source.clone(),
    )
    .fact(
        "derating.mosfet_vds",
        rated.factor,
        cx.derating().source(DERATING),
    )
    .input(format!("{reference}.vds_max"), rated.volts)
    .input("derating.mosfet_vds", rated.factor)
    .fix("a MOSFET with a higher drain-source rating; an inductive load needs a clamp as well")
    .build()
}

inventory::submit!(Registered(&Rate4));

#[cfg(test)]
mod tests {
    use super::Rate4;

    #[test]
    fn ratings_below_the_blocked_voltage() {
        // Q1 20 V behind a load on +24V; Q8 20 V under the high side of a 24 V half-bridge; Q3 30 V on +28V, short of
        // the margin. Right or not judged: Q2 (60 V), Q4 (30 V on +12V), Q5 (a divider sets its drain), Q6 (a zener
        // clamps its drain), Q7 (60 V), Q9 and Q10 (as Q7 and Q8 on +12V)
        let found = crate::testing::fingerprints(&Rate4, "rate-4_mosfet_vds");
        assert_eq!(
            found,
            [
                "RATE-4:net +28V|part Q3",
                "RATE-4:net /LOAD1|part Q1",
                "RATE-4:net /SW7|part Q8",
            ],
            "{found:?}"
        );
    }
}
