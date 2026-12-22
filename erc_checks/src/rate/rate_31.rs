//! `RATE-31` Capacitors in series without voltage balancing

use super::rate_17_capacitors::{rated_voltage, technology, volts};
use crate::component::{SAME_REL, fitted_sorted};
use crate::dec::dec_12::terminals;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_model::{NetId, PartClass, PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Rate31;

static META: CheckMeta = CheckMeta {
    id: "RATE-31",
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
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Rate31 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each series string of polarized capacitors or supercapacitors between two nets of known voltage, when that
    /// voltage is above the rating of one of them and a capacitor of the string has no resistor across it. A net
    /// between two capacitors that anything but resistors across them sits on is left out: a balancing IC, a
    /// clamp, a tap.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let caps = capacitors(cx);
        let mut middles: BTreeMap<NetId, (NetId, NetId)> = BTreeMap::new();
        for net in caps.keys() {
            if let Some(ends) = middle(cx, *net, &caps) {
                middles.insert(*net, ends);
            }
        }
        strings(&middles)
            .iter()
            .filter_map(|nets| judge(cx, nets, &caps))
            .collect()
    }
}

/// A capacitor between two nets
#[derive(Clone, Copy, PartialEq, Eq)]
struct Capacitor {
    part: PartId,
    plus: NetId,
    minus: NetId,
    /// The symbol says which end is `+`
    polarized: bool,
}

impl Capacitor {
    fn far(&self, net: NetId) -> NetId {
        if net == self.plus {
            self.minus
        } else {
            self.plus
        }
    }
}

/// The capacitors that need balancing in a string, by each net they are on
fn capacitors(cx: &Ctx) -> BTreeMap<NetId, Vec<Capacitor>> {
    let b = cx.board();
    let mut out: BTreeMap<NetId, Vec<Capacitor>> = BTreeMap::new();
    for part in fitted_sorted(cx) {
        let class = cx.classes().get(part);
        let polarized = class == PartClass::Capacitor { polarized: true };
        if !class.is_capacitor() || !(polarized || technology(cx, part).is_some()) {
            continue;
        }
        let Some((plus, minus)) = terminals(cx, part) else {
            continue;
        };
        if let (Some(plus), Some(minus)) = (b.pin(plus).net, b.pin(minus).net)
            && plus != minus
        {
            let cap = Capacitor {
                part,
                plus,
                minus,
                polarized,
            };
            out.entry(plus).or_default().push(cap);
            out.entry(minus).or_default().push(cap);
        }
    }
    out
}

/// The two nets on the other sides of the capacitors at `net`, when it is the middle of a string: neither a rail nor
/// a ground, with nothing on it but those capacitors, resistors across them, other capacitors and test points
fn middle(cx: &Ctx, net: NetId, caps: &BTreeMap<NetId, Vec<Capacitor>>) -> Option<(NetId, NetId)> {
    if cx.power().is_power_net(net) {
        return None;
    }
    let here = caps.get(&net)?;
    let far: Vec<NetId> = here
        .iter()
        .map(|c| c.far(net))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let [a, b] = far[..] else {
        return None;
    };
    // Two capacitors that meet with the same polarity are one bipolar capacitor
    let plus_here = |far: NetId| {
        here.iter()
            .filter(|c| c.polarized && c.far(net) == far)
            .map(|c| c.plus == net)
            .collect::<BTreeSet<bool>>()
    };
    let (to_a, to_b) = (plus_here(a), plus_here(b));
    if to_a.len() > 1 || to_b.len() > 1 || !to_a.is_disjoint(&to_b) {
        return None;
    }
    let board = cx.board();
    let passive = net_pins(board, net)
        .map(|p| board.pin(p).part)
        .filter(|p| cx.fitted(*p))
        .all(|p| {
            let class = cx.classes().get(p);
            class.is_capacitor() || class.is_resistor() || class == PartClass::TestPoint
        });
    let across = cx
        .conduction()
        .edges_at(net)
        .filter(|e| matches!(e.element, Element::Resistor(_)))
        .all(|e| e.far(net) == a || e.far(net) == b);
    (passive && across).then_some((a, b))
}

/// The strings the middle nets make: the nets of each from one end to the other
fn strings(middles: &BTreeMap<NetId, (NetId, NetId)>) -> Vec<Vec<NetId>> {
    let mut seen: BTreeSet<NetId> = BTreeSet::new();
    let mut out = Vec::new();
    for (start, (a, b)) in middles {
        if !seen.insert(*start) {
            continue;
        }
        let mut walk = |first: NetId| {
            let mut nets = vec![first];
            let mut before = *start;
            let mut at = first;
            while let Some((x, y)) = middles.get(&at) {
                if !seen.insert(at) {
                    break;
                }
                let next = if *x == before { *y } else { *x };
                before = at;
                at = next;
                nets.push(at);
            }
            nets
        };
        let mut nets = walk(*a);
        let rest = walk(*b);
        nets.reverse();
        nets.push(*start);
        nets.extend(rest);
        out.push(nets);
    }
    out
}

/// The highest voltage of an end of a string and where it is from; a ground is 0 V
fn end_volts(cx: &Ctx, net: NetId) -> Option<(f64, Provenance)> {
    if cx.power().is_ground(net) {
        return Some((
            0.0,
            Provenance::Derived {
                rule: "a ground is 0 V".to_owned(),
            },
        ));
    }
    let voltage = cx.power_tree().voltage(net)?;
    let span = voltage.value.0;
    let peak = if span.max.abs() >= span.min.abs() {
        span.max
    } else {
        span.min
    };
    Some((peak, voltage.source.clone()))
}

fn judge(cx: &Ctx, nets: &[NetId], caps: &BTreeMap<NetId, Vec<Capacitor>>) -> Option<Finding> {
    let b = cx.board();
    let (first, last) = (*nets.first()?, *nets.last()?);
    let (one, one_source) = end_volts(cx, first)?;
    let (other, other_source) = end_volts(cx, last)?;
    let total = (one - other).abs();
    let mut parts: Vec<PartId> = Vec::new();
    let mut bare: Vec<PartId> = Vec::new();
    let mut resistors: Vec<PartId> = Vec::new();
    for pair in nets.windows(2) {
        let (x, y) = (pair[0], pair[1]);
        let cell = caps
            .get(&x)
            .into_iter()
            .flatten()
            .filter(|c| c.far(x) == y)
            .map(|c| c.part);
        let across: Vec<PartId> = cx
            .conduction()
            .edges_at(x)
            .filter(|e| e.far(x) == y && matches!(e.element, Element::Resistor(_)))
            .map(|e| e.part)
            .collect();
        for part in cell {
            parts.push(part);
            if across.is_empty() {
                bare.push(part);
            }
        }
        resistors.extend(across);
    }
    if bare.is_empty() {
        return None;
    }
    let (weakest, rated) = parts
        .iter()
        .filter_map(|p| Some((*p, rated_voltage(cx, *p)?)))
        .min_by(|x, y| x.1.volts.total_cmp(&y.1.volts))?;
    if total <= rated.volts * (1.0 + SAME_REL) {
        return None;
    }
    let (from, to) = (&b.net(first).name, &b.net(last).name);
    let across = if resistors.is_empty() {
        "without balancing resistors".to_owned()
    } else {
        format!(
            "without a balancing resistor across {}",
            designators(cx, bare.iter().copied())
        )
    };
    let reference = &b.part(weakest).designator;
    let mut f = cx
        .finding(&META)
        .parts(parts.iter().copied())
        .related_nets(nets.iter().copied())
        .related_parts(resistors)
        .message(format!(
            "{} are in series across {} ({from} to {to}) {across}: their leakage decides how they share it, and \
             {reference}, rated {}, can see more than its rating",
            designators(cx, parts.iter().copied()),
            volts(total),
            volts(rated.volts),
        ));
    for (name, value, source) in [(from, one, one_source), (to, other, other_source)] {
        f = f
            .fact(format!("{name} voltage"), volts(value), source)
            .input(format!("net {name}"), value);
    }
    Some(
        f.fact(
            format!("{reference} {}", rated.name),
            volts(rated.volts),
            rated.source,
        )
        .input(format!("{reference}.{}", rated.name), rated.volts)
        .input("unbalanced", designators(cx, bare))
        .fix(
            "a resistor across each capacitor that draws at least 50 times its leakage, an active balancer, or one \
             capacitor rated for the whole voltage",
        )
        .build(),
    )
}

inventory::submit!(Registered(&Rate31));

#[cfg(test)]
mod tests {
    #[test]
    fn strings_without_balancing() {
        // C1 and C2, 2.7 V each on +5V; C5 to C7 with a resistor across C5 and C6 only. Right: C3 and C4 with a
        // resistor across each, C8 and C9 rated for the whole voltage, C10 and C11 back to back, C12 and C13 with a
        // balancing IC on the middle
        let found = crate::testing::fingerprints(&super::Rate31, "rate-31_series_capacitors");
        assert_eq!(
            found,
            ["RATE-31:part C1|part C2", "RATE-31:part C5|part C6|part C7"],
            "{found:?}"
        );
    }
}
