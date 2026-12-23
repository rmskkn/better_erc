//! `CONN-18` Power and ground on adjacent pins

use super::conn_18_rows::{Rows, is_unshrouded, own_pinout};
use super::{connectors, contacts};
use crate::meta::*;
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::connector::is_shell_pin;
use erc_analysis::power::RailKind;
use erc_model::NetId;

pub struct Conn18;

static META: CheckMeta = CheckMeta {
    id: "CONN-18",
    category: "CONN",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[],
};

impl Check for Conn18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Fitted pin headers and sockets with a pinout of the designer's own and at least one pin that is neither
    /// supply nor ground, so another order exists: a rail (no reference) next to a ground
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let supply = |net: NetId| {
            power
                .rails
                .get(&net)
                .is_some_and(|r| r.kind != RailKind::Reference)
        };
        let mut out = Vec::new();
        for part in connectors(cx) {
            if !is_unshrouded(cx, part) || !own_pinout(cx, part) {
                continue;
            }
            let Some(rows) = Rows::of(cx, part) else {
                continue;
            };
            let separable = b
                .part(part)
                .pins
                .iter()
                .filter(|p| !is_shell_pin(b.pin(**p)))
                .any(|p| connected(cx, *p).is_none_or(|n| !power.is_power_net(n)));
            if !separable {
                continue;
            }
            let shorts: Vec<_> = rows
                .neighbours(cx, &contacts(cx, part))
                .into_iter()
                .filter_map(|(x, y)| {
                    if supply(x.1) && power.is_ground(y.1) {
                        Some((x, y))
                    } else if supply(y.1) && power.is_ground(x.1) {
                        Some((y, x))
                    } else {
                        None
                    }
                })
                .collect();
            if shorts.is_empty() {
                continue;
            }
            let list: Vec<String> = shorts
                .iter()
                .map(|(rail, ground)| {
                    format!(
                        "{} on pin {} next to {} on pin {}",
                        b.net(rail.1).name,
                        b.pin(rail.0).number,
                        b.net(ground.1).name,
                        b.pin(ground.0).number
                    )
                })
                .collect();
            out.push(
                cx.finding(&META)
                    .part(part)
                    .related_pins(shorts.iter().flat_map(|(x, y)| [x.0, y.0]))
                    .related_nets(shorts.iter().flat_map(|(x, y)| [x.1, y.1]))
                    .message(format!(
                        "header {} has {}: a plug tilted or one pin off, or a probe that slips, shorts the supply",
                        b.part(part).designator,
                        list.join(", ")
                    ))
                    .fix("a signal or a spare pin between supply and ground, or a shrouded, keyed connector")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Conn18));

#[cfg(test)]
mod tests {
    #[test]
    fn supply_next_to_ground() {
        // J9 and J10 are the standard 20-pin JTAG connector, whose pinout has the 5 V supply next to a ground; the
        // VTref of J10 is on no rail. J12 is J8, the 10-pin debug connector, with 5 V on its key pin
        let found = crate::testing::fingerprints(&super::Conn18, "conn-18_supply_next_to_ground");
        assert_eq!(
            found,
            ["CONN-18:part J1", "CONN-18:part J12", "CONN-18:part J4"],
            "{found:?}"
        );
    }
}
