//! `SER-19` SPI slave CS without a pull-up

use super::spi_lines::{Holder, holder, open_facts, reset_facts, spi_slaves};
use crate::meta::*;
use crate::text::pin_list;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_model::part_data::{PullSide, WhenOpen};
use erc_model::{NetId, PinId};
use std::collections::BTreeMap;

pub struct Ser19;

static META: CheckMeta = CheckMeta {
    id: "SER-19",
    category: "SER",
    severity: Severity::Warning,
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

impl Check for Ser19 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Chip selects that only a controller's GPIO sets, on a net without a resistor to a rail or ground. A pull-up
    /// inside the slave, or part data that allows the pin open, is enough; a select nothing drives is IO-1's.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut by_net: BTreeMap<NetId, (Vec<PinId>, Vec<PinId>)> = BTreeMap::new();
        for slave in spi_slaves(cx) {
            for select in slave.selects {
                if holds_itself(cx, select) {
                    continue;
                }
                if let (Some(net), Holder::Firmware(hosts)) =
                    (connected(cx, select), holder(cx, select))
                {
                    by_net
                        .entry(net)
                        .or_insert_with(|| (Vec::new(), hosts))
                        .0
                        .push(select);
                }
            }
        }
        by_net
            .into_iter()
            .map(|(net, (selects, hosts))| floating_select(cx, net, &selects, &hosts))
            .collect()
    }
}

/// Whether the part keeps itself deselected when nothing drives the pin
fn holds_itself(cx: &Ctx, select: PinId) -> bool {
    cx.pins().get(select).is_some_and(|p| {
        p.pull
            .as_ref()
            .is_some_and(|pull| pull.value.side == PullSide::Up)
            || p.when_open
                .as_ref()
                .is_some_and(|open| open.value == WhenOpen::Allowed)
    })
}

fn floating_select(cx: &Ctx, net: NetId, selects: &[PinId], hosts: &[PinId]) -> Finding {
    let b = cx.board();
    let f = cx
        .finding(&META)
        .net(net)
        .pins(selects.iter().copied())
        .related_pins(hosts.iter().copied())
        .message(format!(
            "{} on {} has no pull-up: only {} drives it, so it floats until firmware runs and the slave may take noise on the bus as commands",
            pin_list(cx, selects),
            b.net(net).name,
            pin_list(cx, hosts)
        ))
        .fix("a pull-up of 10-100 kΩ from the chip select to the slave's supply");
    let f = reset_facts(cx, f, hosts);
    open_facts(cx, f, selects).build()
}

inventory::submit!(Registered(&Ser19));

#[cfg(test)]
mod tests {
    #[test]
    fn chip_selects_without_a_pull_up() {
        // U3 is behind a series resistor, the pull-up of U6 is not fitted. Right: U4, and U5 with its pull-up on the
        // far side of a series resistor
        let found = crate::testing::fingerprints(&super::Ser19, "ser-19_chip_select_pull_up");
        assert_eq!(
            found,
            [
                "SER-19:net /CS_FLASH|pin U2.1",
                "SER-19:net /CS_NOT_FITTED|pin U6.1",
                "SER-19:net /CS_SENSOR|pin U3.1",
            ],
            "{found:?}"
        );
    }
}
