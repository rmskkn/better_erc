//! Voltages passed on from the rail in front: through links without a drop and through load switches, away from what
//! makes the rail.

use super::voltages::state;
use super::{Converter, ConverterKind, Sources, Span, VoltageBy, Voltages};
use crate::feed::{Link, SourceKind};
use erc_model::{Fact, NetId, PartId, Provenance, Rank};
use std::cmp::Ordering;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// One part that passes a voltage from the rail in front to the next
#[derive(Clone, Copy)]
struct Step {
    from: NetId,
    to: NetId,
    part: PartId,
}

/// Adds to every rail the voltage of the rails in front of it
pub(super) fn pass(src: Sources, converters: &[Converter], voltages: &mut Voltages) {
    let mut waiting = steps(src, converters, voltages);
    // Two rails that feed each other have none in front; without circles some step is always ready
    let all = waiting.clone();
    waiting.retain(|s| !leads(&all, s.to, s.from));
    while !waiting.is_empty() {
        let unsettled: BTreeSet<NetId> = waiting.iter().map(|s| s.to).collect();
        let (blocked, ready): (Vec<Step>, Vec<Step>) = waiting
            .into_iter()
            .partition(|s| unsettled.contains(&s.from));
        for step in ready {
            if let Some(fact) = passed(src, step, voltages) {
                state(voltages, step.to, fact);
            }
        }
        waiting = blocked;
    }
}

/// The best statement of the rail in front, as a statement of the next one
fn passed(src: Sources, step: Step, voltages: &Voltages) -> Option<Fact<(Span, VoltageBy)>> {
    let b = src.view.board;
    let front = voltages.get(&step.from)?.resolve()?;
    let rule = format!(
        "{} through {}",
        b.net(step.from).name,
        b.part(step.part).designator
    );
    let source = if front.source.is_estimate() {
        Provenance::Assumed { rule }
    } else {
        Provenance::Derived { rule }
    };
    let mut fact = Fact::new((front.value.0, VoltageBy::Passed(step.from)), source)
        .with_rank(Rank(front.rank.0.saturating_sub(1)));
    fact.at = front.at;
    Some(fact)
}

/// Every step, one per pair of rails. A link passes away from the regulator or load switch that feeds it, without one
/// from the connector or battery, without one from the rails with a voltage of their own. Between two rails equally
/// far from a source, only one with a voltage passes it to one without.
fn steps(src: Sources, converters: &[Converter], voltages: &Voltages) -> Vec<Step> {
    let nodes: BTreeSet<NetId> = converters.iter().filter_map(|c| c.switch_node).collect();
    let links: Vec<&Link> = src
        .feeds
        .links
        .iter()
        .filter(|l| src.passes(l) && !nodes.contains(&l.a) && !nodes.contains(&l.b))
        .collect();
    let distance = distances(src, converters, voltages, &links);
    let mut out: BTreeMap<(NetId, NetId), PartId> = BTreeMap::new();
    for link in links {
        let forward = match distance.get(&link.a).cmp(&distance.get(&link.b)) {
            Ordering::Less => true,
            Ordering::Greater => false,
            Ordering::Equal => {
                let has = |n: &NetId| voltages.contains_key(n);
                match (has(&link.a), has(&link.b)) {
                    (true, false) => true,
                    (false, true) => false,
                    _ => continue,
                }
            }
        };
        let ends = if forward {
            (link.a, link.b)
        } else {
            (link.b, link.a)
        };
        out.entry(ends).or_insert(link.part);
    }
    for c in converters {
        if c.kind == ConverterKind::LoadSwitch
            && let (Some(from), Some(to)) = (c.power_input, c.output)
        {
            out.entry((from, to)).or_insert(c.part);
        }
    }
    out.into_iter()
        .map(|((from, to), part)| Step { from, to, part })
        .collect()
}

/// How many links each net is from what feeds it. The links join nets both ways, so the first kind of source that is
/// in a group of joined nets reaches all of it.
fn distances(
    src: Sources,
    converters: &[Converter],
    voltages: &Voltages,
    links: &[&Link],
) -> BTreeMap<NetId, usize> {
    let of_kind = |wanted: &[SourceKind]| -> Vec<NetId> {
        src.feeds
            .sources
            .iter()
            .filter(|(_, sources)| sources.iter().any(|s| wanted.contains(&s.kind)))
            .map(|(net, _)| *net)
            .collect()
    };
    let mut made = of_kind(&[SourceKind::Regulator, SourceKind::LoadSwitch]);
    made.extend(converters.iter().filter_map(|c| c.output));
    let fed = of_kind(&[
        SourceKind::PowerOut,
        SourceKind::Connector,
        SourceKind::Battery,
    ]);
    let stated: Vec<NetId> = voltages.keys().copied().collect();

    let mut neighbours: BTreeMap<NetId, Vec<NetId>> = BTreeMap::new();
    for l in links {
        neighbours.entry(l.a).or_default().push(l.b);
        neighbours.entry(l.b).or_default().push(l.a);
    }
    let mut distance: BTreeMap<NetId, usize> = BTreeMap::new();
    for roots in [made, fed, stated] {
        let roots: BTreeSet<NetId> = roots
            .into_iter()
            .filter(|n| !distance.contains_key(n))
            .collect();
        distance.extend(roots.iter().map(|n| (*n, 0)));
        let mut queue: VecDeque<(NetId, usize)> = roots.into_iter().map(|n| (n, 0)).collect();
        while let Some((net, d)) = queue.pop_front() {
            for next in neighbours.get(&net).into_iter().flatten() {
                if let Entry::Vacant(entry) = distance.entry(*next) {
                    entry.insert(d + 1);
                    queue.push_back((*next, d + 1));
                }
            }
        }
    }
    distance
}

/// Whether the steps lead from one net to another
fn leads(steps: &[Step], from: NetId, to: NetId) -> bool {
    let mut seen = BTreeSet::from([from]);
    let mut open = vec![from];
    while let Some(net) = open.pop() {
        if net == to {
            return true;
        }
        for s in steps.iter().filter(|s| s.from == net) {
            if seen.insert(s.to) {
                open.push(s.to);
            }
        }
    }
    false
}
