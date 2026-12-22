//! `GND-2` Suggest a Y cap between isolated grounds

use super::designators;
use super::iso_spans::spanned_domains;
use super::isolation::Isolation;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::feed::MAX_FEED_OHMS;
use erc_analysis::graph::part_nets;
use erc_analysis::pins::PinUse;
use erc_model::{NetId, PartClass, PartId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Gnd2;

static META: CheckMeta = CheckMeta {
    id: "GND-2",
    category: "GND",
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

impl Check for Gnd2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The isolated converters and the transformers a converter switches, by the two grounds they stand between: a
    /// pair of grounds that no capacitor joins. A barrier with signal isolators alone has no switching noise to return.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let isolation = Isolation::of(cx);
        let mut by_pair: BTreeMap<(NetId, NetId), BTreeSet<PartId>> = BTreeMap::new();
        for part in cx.view().fitted_components() {
            let converts = cx.power_tree().of_part(part).next().is_some();
            if (converts || is_switched_transformer(cx, part))
                && let Some(pair) = spanned_domains(cx, &isolation, part)
            {
                by_pair.entry(pair).or_default().insert(part);
            }
        }
        by_pair
            .into_iter()
            .filter(|((a, b), _)| !coupled(cx, &isolation, *a, *b))
            .map(|((a, b), converters)| {
                finding(
                    cx,
                    [isolation.ground(cx, a), isolation.ground(cx, b)],
                    &converters,
                )
            })
            .collect()
    }
}

/// Whether a part is a transformer with a winding on a transistor or on the switching pin of an IC: one of a
/// converter, not of a data line
fn is_switched_transformer(cx: &Ctx, part: PartId) -> bool {
    if cx.classes().get(part) != PartClass::Transformer {
        return false;
    }
    let nets = part_nets(cx.board(), part);
    let by_transistor = |net: NetId| {
        cx.conduction()
            .edges_at(net)
            .any(|e| matches!(e.element, Element::Transistor { .. }))
    };
    let by_ic = || {
        cx.view().fitted_components().any(|p| {
            cx.classes().get(p).is_ic()
                && cx
                    .pins()
                    .of_part(cx.view(), p, |u| u == PinUse::SwitchNode)
                    .filter_map(|pin| cx.board().pin(pin).net)
                    .any(|net| nets.contains(&net))
        })
    };
    nets.iter()
        .any(|n| !cx.power().is_power_net(*n) && by_transistor(*n))
        || by_ic()
}

/// Whether capacitors lead from one domain to the other: one between the grounds, or two over the chassis, or one
/// from a rail; a small resistor in series does not count against it
fn coupled(cx: &Ctx, isolation: &Isolation, from: NetId, to: NetId) -> bool {
    let grounds = cx.power().grounds.keys().copied();
    let mut seen: BTreeSet<NetId> = grounds
        .filter(|g| isolation.domain(*g) == Some(from))
        .collect();
    let mut todo: Vec<NetId> = seen.iter().copied().collect();
    while let Some(net) = todo.pop() {
        for edge in cx.conduction().edges_at(net) {
            let far = edge.far(net);
            if isolation.is_barrier(edge.part) || !passes_noise(edge) || !seen.insert(far) {
                continue;
            }
            if isolation.domain(far) == Some(to) {
                return true;
            }
            todo.push(far);
        }
    }
    false
}

fn passes_noise(edge: &Edge) -> bool {
    match edge.element {
        Element::Capacitor(_) | Element::Short | Element::Ferrite | Element::Fuse => true,
        Element::Resistor(ohms) => ohms.is_some_and(|r| r <= MAX_FEED_OHMS),
        _ => false,
    }
}

fn finding(cx: &Ctx, grounds: [NetId; 2], converters: &BTreeSet<PartId>) -> Finding {
    let b = cx.board();
    let [one, two] = grounds.map(|g| &b.net(g).name);
    let who = designators(cx, converters.iter().copied());
    let carry = if converters.len() == 1 {
        "carries"
    } else {
        "carry"
    };
    cx.finding(&META)
        .nets(grounds)
        .related_parts(converters.iter().copied())
        .message(format!(
            "{who} {carry} power across the barrier between {one} and {two}, and no capacitor joins the two grounds: the switching noise returns through the cables"
        ))
        .input("converters", &who)
        .fix("a Y capacitor between the two grounds beside the converter, rated for the voltage the barrier must hold and small enough for the leakage current the application allows, or overlapping planes as the capacitor")
        .build()
}

inventory::submit!(Registered(&Gnd2));

#[cfg(test)]
mod tests {
    #[test]
    fn isolated_grounds_without_a_capacitor() {
        // U1 with nothing across, U4 with a bleed resistor only, the flyback of T1. Right: U2 (C1), U3 (C2 and C3 over
        // the chassis), U5 (a signal isolator with no converter)
        let found = crate::testing::fingerprints(&super::Gnd2, "gnd-2_isolated_converters");
        assert_eq!(
            found,
            [
                "GND-2:net /GND_A|net GND",
                "GND-2:net /GND_D|net GND",
                "GND-2:net /GND_F|net GND",
            ],
            "{found:?}"
        );
    }
}
