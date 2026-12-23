//! `ETH-11` RGMII, RMII and MII lines without the series resistors the PHY's datasheet asks for

use super::eth_straps::datasheet;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::EthernetPhy;
use erc_model::{PartId, PinId, Unit};
use std::collections::BTreeSet;

pub struct Eth11;

static META: CheckMeta = CheckMeta {
    id: "ETH-11",
    category: "ETH",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails, Need::PartDb],
    overlaps: &[],
    params: &[],
};

impl Check for Eth11 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The outputs to the MAC of the PHYs whose datasheet asks for a series resistor there: those on one net with a
    /// pin of another IC, one finding for each PHY
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let entries = cx.part_data().entries.iter();
        entries
            .filter(|(phy, _)| cx.fitted(**phy))
            .filter_map(|(phy, entry)| judged(cx, *phy, entry.data.ethernet_phy.as_ref()?))
            .collect()
    }
}

fn judged(cx: &Ctx, phy: PartId, data: &EthernetPhy) -> Option<Finding> {
    let wanted = data.series_resistor.as_ref()?;
    let ohms = format_si(wanted.typ.or(wanted.min).or(wanted.max)?, Unit::Ohm);
    let mut outputs: Vec<PinId> = Vec::new();
    let mut inputs: BTreeSet<PinId> = BTreeSet::new();
    for name in &data.series_outputs {
        for pin in named_pins(cx.view(), phy, std::slice::from_ref(name)) {
            let straight = straight_to(cx, phy, pin);
            if !straight.is_empty() && !outputs.contains(&pin) {
                outputs.push(pin);
                inputs.extend(straight);
            }
        }
    }
    if outputs.is_empty() {
        return None;
    }
    let macs: BTreeSet<PartId> = inputs.iter().map(|p| cx.board().pin(*p).part).collect();
    Some(
        cx.finding(&META)
            .part(phy)
            .pins(outputs.iter().copied())
            .related_pins(inputs)
            .related_parts(macs.iter().copied())
            .message(format!(
                "Ethernet PHY {}: {} go straight to {}, and the datasheet recommends {ohms} in series at each of these outputs",
                designators(cx, [phy]),
                pin_list(cx, &outputs),
                designators(cx, macs.iter().copied())
            ))
            .fact("series resistor", &ohms, datasheet(&wanted.doc))
            .fix(format!(
                "a resistor of about {ohms} in series at each output, next to the PHY"
            ))
            .build(),
    )
}

/// The pins of other fitted ICs on the pin's own net
fn straight_to(cx: &Ctx, phy: PartId, pin: PinId) -> Vec<PinId> {
    let b = cx.board();
    let Some(net) = connected(cx, pin).filter(|n| !cx.power().is_power_net(*n)) else {
        return Vec::new();
    };
    net_pins(b, net)
        .filter(|p| {
            let part = b.pin(*p).part;
            part != phy && cx.fitted(part) && cx.classes().get(part).is_ic()
        })
        .collect()
}

inventory::submit!(Registered(&Eth11));

#[cfg(test)]
mod tests {
    #[test]
    fn series_resistors() {
        // Right: U3 with a resistor at each output in use; U5, whose datasheet asks for none
        let found = crate::testing::fingerprints(&super::Eth11, "eth-11_series_resistors");
        assert_eq!(found, ["ETH-11:part U1|pin U1.38|pin U1.43"], "{found:?}");
    }
}
