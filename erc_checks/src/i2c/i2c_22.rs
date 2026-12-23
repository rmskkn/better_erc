//! `I2C-22` Several masters on one bus

use super::i2c_controllers::{bit_banged, controllers};
use super::{lines, names};
use crate::meta::*;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::i2c::BusIdx;
use erc_model::{PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct I2c22;

static META: CheckMeta = CheckMeta {
    id: "I2C-22",
    category: "I2C",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses],
    overlaps: &[],
    params: &[],
};

impl Check for I2c22 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The buses with two or more MCUs, SoCs or FPGAs, a bus behind translators counted with the one in front. One
    /// finding for each set of controllers, whatever the number of buses they share.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut shared: BTreeMap<BTreeSet<PartId>, Vec<&BTreeSet<BusIdx>>> = BTreeMap::new();
        for logical in &cx.i2c().same_bus_segments {
            let found = controllers(cx, logical);
            if found.len() > 1 {
                shared.entry(found).or_default().push(logical);
            }
        }
        shared
            .iter()
            .map(|(controllers, buses)| finding(cx, controllers, buses))
            .collect()
    }
}

fn finding(cx: &Ctx, controllers: &BTreeSet<PartId>, shared: &[&BTreeSet<BusIdx>]) -> Finding {
    let buses = &cx.i2c().buses;
    let named: Vec<String> = shared.iter().map(|logical| names(cx, logical)).collect();
    let by_firmware: BTreeSet<PinId> = shared
        .iter()
        .flat_map(|logical| logical.iter())
        .flat_map(|i| {
            controllers
                .iter()
                .filter_map(|part| bit_banged(cx, *part, &buses[*i]))
        })
        .flatten()
        .collect();
    let by_firmware: Vec<PinId> = by_firmware.into_iter().collect();
    let mut f = cx
        .finding(&META)
        .parts(controllers.iter().copied())
        .related_nets(
            shared
                .iter()
                .flat_map(|logical| logical.iter())
                .flat_map(|i| lines(&buses[*i])),
        )
        .related_pins(by_firmware.iter().copied())
        .fix("one controller for each bus, or multi-master arbitration in every one of them and firmware that handles a lost arbitration and a busy bus");
    for name in &named {
        f = f.input("bus", name);
    }
    let mut message = format!(
        "{} can each be a master of {}: transfers that start together only survive when every one of them arbitrates",
        designators(cx, controllers.iter().copied()),
        and_list(&named),
    );
    if !by_firmware.is_empty() {
        message.push_str(&format!(
            ", and {} have no I2C peripheral that does",
            pin_list(cx, &by_firmware)
        ));
        f = f.fact(
            "I2C function",
            format!("missing on {}", pin_list(cx, &by_firmware)),
            Provenance::Vendor {
                name: "MCU pin data".to_owned(),
            },
        );
    }
    f.message(message).build()
}

inventory::submit!(Registered(&I2c22));

#[cfg(test)]
mod tests {
    #[test]
    fn several_controllers() {
        // U1 and U2 share two buses, one of them behind the translator U4. Right: U3 alone on a bus of its own
        let found = crate::testing::fingerprints(&super::I2c22, "i2c-22_several_masters");
        assert_eq!(found, ["I2C-22:part U1|part U2"], "{found:?}");
    }
}
