//! `RF-2` RF net to connector without PI network

use super::rf_ports::{
    EndKind, Matching, PARTS_MAX, SERIES_MAX, Source, Walk, feeds, signal_nets, sources,
};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_model::{NetId, PartId, Provenance};
use std::collections::BTreeMap;

pub struct Rf2;

static META: CheckMeta = CheckMeta {
    id: "RF-2",
    category: "RF",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[SERIES_MAX, PARTS_MAX],
};

impl Check for Rf2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The antennas and coaxial connectors fed by a radio or an RF front-end part over a path without a π or T of
    /// matching footprints. A radio chip with none at all on the way is `RF-1`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let sources = sources(cx);
        feeds(cx)
            .into_iter()
            .filter_map(|(part, kind)| {
                signal_nets(cx, part)
                    .into_iter()
                    .find_map(|net| judge(cx, &sources, part, kind, net))
            })
            .collect()
    }
}

fn judge(
    cx: &Ctx,
    sources: &BTreeMap<NetId, Vec<Source>>,
    feed: PartId,
    kind: EndKind,
    net: NetId,
) -> Option<Finding> {
    let walk = Walk::from(
        cx,
        net,
        cx.param(&META, "series_max"),
        cx.param(&META, "parts_max"),
    );
    let mut fed: Vec<(Source, Matching)> = Vec::new();
    for (reached, path) in walk.nets() {
        for source in sources.get(&reached).into_iter().flatten() {
            fed.push((*source, walk.matching(cx, path)));
        }
    }
    let settled = fed
        .iter()
        .any(|(source, m)| m.complete || (source.chip && m.parts.is_empty()));
    // An active antenna on a cable has an amplifier of its own to drive the line
    let cabled_receiver = kind == EndKind::Coax && fed.iter().all(|(s, _)| s.receive_only);
    if settled || cabled_receiver {
        return None;
    }
    let (source, matching) = fed.first()?;
    let (from, to) = (pin_list(cx, &[source.pin]), designators(cx, [feed]));
    let message = if matching.parts.is_empty() {
        format!("{from} goes straight to {to}: no footprints to match the antenna on this board")
    } else {
        format!(
            "between {from} and {to} there is only {}: too few footprints to match the antenna on this board",
            designators(cx, matching.parts.iter().copied())
        )
    };
    Some(
        cx.finding(&META)
            .part(feed)
            .related_pins([source.pin])
            .related_parts(matching.parts.iter().copied())
            .message(message)
            .fact(
                "RF source",
                from,
                Provenance::Derived {
                    rule: "RF pin by its name on a radio or an RF front-end part".into(),
                },
            )
            .fix("a shunt, a series and a shunt footprint next to the feed point, the series one fitted with 0 Ω or a DC-block capacitor until the board is measured")
            .build(),
    )
}

inventory::submit!(Registered(&Rf2));

#[cfg(test)]
mod tests {
    #[test]
    fn feeds_without_a_pi_network() {
        // AE1 straight from a module, J2 behind a capacitor alone, AE3 behind an inductor and one shunt. Right or not
        // judged: AE2 (0 Ω and two empty shunts), J3 (a GNSS receiver's cable), J4 (T network), AE4 (nothing at all
        // on a chip's path: RF-1), AE5 (π whose shunts are traps of two parts), D1 (a diode for antenna lines)
        let found = crate::testing::fingerprints(&super::Rf2, "rf-2_pi_network");
        assert_eq!(
            found,
            ["RF-2:part AE1", "RF-2:part AE3", "RF-2:part J2"],
            "{found:?}"
        );
    }
}
