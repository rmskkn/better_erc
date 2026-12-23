//! `WIRE-8` Unconnected pin without a no-connect flag

use super::pin_point::stacked;
use crate::meta::*;
use crate::text::pin_list;
use crate::{Availability, Ctx, Finding};
use erc_analysis::drawing::Drawing;
use erc_analysis::graph::net_pins;
use erc_model::{EcadPinType, NetKind, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Wire8;

static META: CheckMeta = CheckMeta {
    id: "WIRE-8",
    category: "WIRE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Drawing, Need::Geometry],
    overlaps: &["TEST-1"],
    params: &[],
};

/// Whether a pin reaches no other pin and no name, and nobody said so: no flag, and no pin type that leaves nothing
/// to decide. Pins stacked at one point are one pin here. A pin on a named net is WIRE-1's.
fn undecided(cx: &Ctx, pin: PinId) -> bool {
    let b = cx.board();
    let p = b.pin(pin);
    if p.no_connect
        || matches!(
            p.etype.get(),
            Some(EcadPinType::NoConnect | EcadPinType::Free)
        )
    {
        return false;
    }
    let Some(net) = p.net else { return false };
    if !matches!(b.net(net).kind, NetKind::Auto | NetKind::Unconnected) {
        return false;
    }
    let on_net: Vec<PinId> = net_pins(b, net).collect();
    on_net.len() == 1 || stacked(b, &on_net)
}

/// The inputs IO-1 reports as floating; none when it is disabled or does not run on this board
fn floating_inputs(cx: &Ctx) -> BTreeSet<PinId> {
    let disabled = cx.config().disabled.contains("IO-1");
    if disabled || matches!(cx.availability(Need::Rails), Availability::Missing { .. }) {
        return BTreeSet::new();
    }
    crate::io::undriven_inputs(cx)
        .into_values()
        .flatten()
        .collect()
}

/// The open pins without a flag that WIRE-8 reports, by fitted part, the inputs IO-1 reports left out; empty for a
/// board without a drawing, where WIRE-8 does not run. TEST-1 groups its pins by it, so that the two findings on a
/// part have the same subjects and fold.
pub(crate) fn undecided_pins(cx: &Ctx) -> BTreeMap<PartId, Vec<PinId>> {
    let b = cx.board();
    if !Drawing::available(b) || b.geometry.is_none() {
        return BTreeMap::new();
    }
    let floating = floating_inputs(cx);
    cx.view()
        .fitted_components()
        .map(|part| {
            let pins = b.part(part).pins.iter().copied();
            let open = pins.filter(|p| !floating.contains(p) && undecided(cx, *p));
            (part, open.collect::<Vec<PinId>>())
        })
        .filter(|(_, pins)| !pins.is_empty())
        .collect()
}

impl Check for Wire8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per fitted part, its open pins without a flag. The open inputs are left to IO-1.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for (part, pins) in undecided_pins(cx) {
            let has = if pins.len() == 1 { "has" } else { "have" };
            out.push(
                cx.finding(&META)
                    .part(part)
                    .message(format!(
                        "{} {has} no connection and no no-connect flag: left open on purpose, or forgotten",
                        pin_list(cx, &pins)
                    ))
                    .pins(pins)
                    .fix("connect the pin, or put a no-connect flag on it once the datasheet allows it to float")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Wire8));

#[cfg(test)]
mod tests {
    #[test]
    fn open_inputs_with_io_1_disabled() {
        let mut opts = crate::RunOptions::default();
        opts.config.disabled.insert("IO-1".to_owned());
        assert_eq!(
            crate::testing::fingerprints_with(&super::Wire8, "wire-8_open_pins", &opts),
            [
                "WIRE-8:part R1|pin R1.2",
                "WIRE-8:part U1|pin U1.1|pin U1.2|pin U1.3|pin U1.4",
            ]
        );
    }

    #[test]
    fn open_pins() {
        // U1's ground is two stacked pins; its open input is IO-1's and its N.C. pin decides nothing. Quiet: U2's
        // flagged output, R2.1 on a label (WIRE-1), R3 not fitted
        assert_eq!(
            crate::testing::fingerprints(&super::Wire8, "wire-8_open_pins"),
            [
                "WIRE-8:part R1|pin R1.2",
                "WIRE-8:part U1|pin U1.1|pin U1.2|pin U1.3",
            ]
        );
    }
}
