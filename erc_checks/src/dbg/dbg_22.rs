//! `DBG-22` SWDIO without a pull-up or SWCLK without a pull-down (10k-100k)

use super::debug_pins::{DebugLine, DebugPort, Held, floating_pins, floats_inside};
use super::programmable;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_degree;
use erc_model::PinId;
use erc_model::part_data::PullSide;

pub struct Dbg22;

static META: CheckMeta = CheckMeta {
    id: "DBG-22",
    category: "DBG",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &["DBG-2"],
    params: &[],
};

impl Check for Dbg22 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The connected SWD pins that float at reset by the part's data, SWDIO without an external pull-up and SWCLK
    /// without an external pull either way. A line another IC drives is left out, and so is a pin on no net with
    /// other parts, which is `DBG-1`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for part in programmable(cx) {
            let Some(port) = DebugPort::of(cx, part).filter(|port| port.swd) else {
                continue;
            };
            let connected = |pin: PinId| b.pin(pin).net.is_some_and(|net| net_degree(b, net) > 1);
            let bare = |line: DebugLine, side: Option<PullSide>| -> Vec<PinId> {
                port.of_line(line)
                    .filter(|pin| connected(*pin) && floats_inside(cx, *pin).is_some())
                    .filter(|pin| !Held::of(cx, *pin).has_level(side))
                    .collect()
            };
            let data = bare(DebugLine::Data, Some(PullSide::Up));
            let clock = bare(DebugLine::Clock, None);
            out.extend(floating_pins(
                cx,
                &META,
                part,
                &data,
                &clock,
                "the debug port sees noise while no probe is connected",
            ));
        }
        out
    }
}

inventory::submit!(Registered(&Dbg22));

#[cfg(test)]
mod tests {
    #[test]
    fn floating_swd_pins() {
        // U1 has no pulls, U2 a pull-down on SWDIO. Right or not judged: U3 (pulls, that of SWCLK behind a series
        // resistor), U4 (no data on its pins)
        let found = crate::testing::fingerprints(&super::Dbg22, "dbg-22_swd_pulls");
        assert_eq!(
            found,
            [
                "DBG-22:part U1|pin U1.57|pin U1.63",
                "DBG-22:part U2|pin U2.57"
            ],
            "{found:?}"
        );
    }
}
