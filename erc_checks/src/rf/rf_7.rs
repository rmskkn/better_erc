//! `RF-7` Module ANT pin wired to an external antenna while the module's onboard antenna is selected (or both)

use super::rf_ports::{PARTS_MAX, Radio, SERIES_MAX, Walk, radios};
use crate::meta::*;
use crate::package_pins::from_entry;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_model::part_data::ModuleAntenna;
use erc_model::{PartId, PinId};
use std::collections::BTreeSet;

pub struct Rf7;

static META: CheckMeta = CheckMeta {
    id: "RF-7",
    category: "RF",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[SERIES_MAX, PARTS_MAX],
};

impl Check for Rf7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The modules whose data states an antenna or a connector on the module, with an RF pin that reaches an antenna
    /// or a coaxial connector of the board
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        radios(cx).iter().filter_map(|r| judge(cx, r)).collect()
    }
}

fn judge(cx: &Ctx, radio: &Radio) -> Option<Finding> {
    let (entry, data) = radio.data?;
    let own = match data.antenna {
        ModuleAntenna::Onboard => "an antenna",
        ModuleAntenna::Connector => "an antenna connector",
        ModuleAntenna::Pin => return None,
    };
    let b = cx.board();
    let series_max = cx.param(&META, "series_max");
    let parts_max = cx.param(&META, "parts_max");
    let mut pins: Vec<PinId> = Vec::new();
    let mut outside: BTreeSet<PartId> = BTreeSet::new();
    for port in &radio.ports {
        let Some(net) = b.pin(*port).net.filter(|n| !cx.power().is_power_net(*n)) else {
            continue;
        };
        let ends = Walk::from(cx, net, series_max, parts_max).ends(cx, radio.part, series_max);
        let feeds: Vec<PartId> = ends
            .iter()
            .filter(|e| e.is_feed())
            .map(|e| e.part)
            .collect();
        if !feeds.is_empty() {
            pins.push(*port);
            outside.extend(feeds);
        }
    }
    if pins.is_empty() {
        return None;
    }
    let names = pin_list(cx, &pins);
    Some(
        cx.finding(&META)
            .pins(pins)
            .parts(outside.iter().copied())
            .related_parts([radio.part])
            .message(format!(
                "{names} goes to {}, but {} is {}, which has {own} on the module: the RF pin is not for an external antenna",
                designators(cx, outside.iter().copied()),
                b.part(radio.part).designator,
                entry.entry
            ))
            .fact(
                "antenna",
                format!("on the module ({})", data.doc),
                from_entry(entry),
            )
            .input("antenna", "on the module")
            .fix("the variant of the module with an RF pin, or no external antenna and the RF pin wired as the datasheet says")
            .build(),
    )
}

inventory::submit!(Registered(&Rf7));

#[cfg(test)]
mod tests {
    #[test]
    fn onboard_antenna_and_an_external_one() {
        // U1 (onboard antenna) to a coaxial connector, U5 (onboard antenna) to a chip antenna. Right: U2 (the variant
        // with an RF pin), U3 (pin on ground), U4 (pin open)
        let found = crate::testing::fingerprints(&super::Rf7, "rf-7_module_antenna");
        assert_eq!(
            found,
            ["RF-7:part AE2|pin U5.4", "RF-7:part J2|pin U1.3"],
            "{found:?}"
        );
    }
}
