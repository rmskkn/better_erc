//! `RF-1` RF port without tuning network

use super::rf_ports::{Build, PARTS_MAX, Radio, SERIES_MAX, Walk, radios};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_model::{PartId, PinId};
use std::collections::BTreeMap;

pub struct Rf1;

static META: CheckMeta = CheckMeta {
    id: "RF-1",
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

impl Check for Rf1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The RF pins of radio chips that reach an antenna or a coaxial connector with no capacitor, inductor or 0 Ω
    /// footprint on the way, one finding for each antenna. A radio that may be a module is left out: a module has
    /// the network inside.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        radios(cx)
            .iter()
            .filter(|r| r.build == Build::Chip)
            .flat_map(|r| bare_feeds(cx, r))
            .collect()
    }
}

fn bare_feeds(cx: &Ctx, radio: &Radio) -> Vec<Finding> {
    let series_max = cx.param(&META, "series_max");
    let parts_max = cx.param(&META, "parts_max");
    let mut bare: BTreeMap<PartId, Vec<PinId>> = BTreeMap::new();
    for port in &radio.ports {
        let Some(net) = cx.board().pin(*port).net else {
            continue;
        };
        let walk = Walk::from(cx, net, series_max, parts_max);
        for end in walk.ends(cx, radio.part, series_max) {
            if end.is_feed() && walk.matching(cx, &end.path).parts.is_empty() {
                let ports = bare.entry(end.part).or_default();
                if !ports.contains(port) {
                    ports.push(*port);
                }
            }
        }
    }
    bare.into_iter()
        .map(|(antenna, ports)| {
            let names = pin_list(cx, &ports);
            cx.finding(&META)
                .pins(ports)
                .part(antenna)
                .message(format!(
                    "{names} of the radio chip goes straight to {}: no footprint of a matching network is between them",
                    designators(cx, [antenna])
                ))
                .fact("RF port", names, radio.source())
                .fix("the matching network of the vendor's reference design next to the pin, with footprints to tune it")
                .build()
        })
        .collect()
}

inventory::submit!(Registered(&Rf1));

#[cfg(test)]
mod tests {
    #[test]
    fn ports_without_a_network() {
        // U1 straight to an antenna, U2 straight to a coaxial connector. Right or not judged: U3 (π network), U4
        // (0 Ω and two empty shunt footprints), U5 (a module), U6 (into a balun), U11 (into a filter whose text names
        // the antenna). U8 has a split input and output, U9 and U10 are radio MCUs known by the text and the pin.
        let found = crate::testing::fingerprints(&super::Rf1, "rf-1_tuning_network");
        assert_eq!(
            found,
            [
                "RF-1:part AE1|pin U1.4",
                "RF-1:part AE6|pin U8.3|pin U8.4",
                "RF-1:part AE7|pin U9.3",
                "RF-1:part AE8|pin U10.3",
                "RF-1:part J2|pin U2.4"
            ],
            "{found:?}"
        );
    }
}
