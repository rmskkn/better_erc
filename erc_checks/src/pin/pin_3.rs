//! `PIN-3` Power outputs on connectors from nets used on board

use super::{Port, Way, designators, input_kind, loads_on, pin_list, ports, power_path};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::feed::{LinkKind, SourceKind};
use erc_model::{NetId, PartId};
use std::collections::BTreeSet;

pub struct Pin3;

static META: CheckMeta = CheckMeta {
    id: "PIN-3",
    category: "PIN",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[],
};

/// The parts in series between the port and the supply it hands out, by the shortest way; a converter's own inductor
/// belongs to the supply. The supply is a regulator, load switch or power output, else the power connector or battery
/// whose rail is passed on. `None` when no supply reaches the port.
fn supply_path(cx: &Ctx, port: &Port) -> Option<Vec<PartId>> {
    let feeds = cx.feeds();
    let made = |net: NetId| {
        feeds.sources_on(net).iter().any(|s| {
            matches!(
                s.kind,
                SourceKind::Regulator | SourceKind::LoadSwitch | SourceKind::PowerOut
            )
        })
    };
    let brought_in = |net: NetId| {
        feeds
            .sources_on(net)
            .iter()
            .any(|s| s.part != port.part && input_kind(cx.classes().get(s.part)))
    };
    let shortest = |is_supply: &dyn Fn(NetId) -> bool| {
        feeds
            .sources
            .keys()
            .copied()
            .filter(|net| is_supply(*net))
            .filter_map(|net| feeds.reach([net], &power_path).remove(&port.net))
            .min_by_key(Vec::len)
    };
    let switching = &cx.power().switching_nodes;
    let own_inductor = |part: PartId| {
        feeds.links.iter().any(|l| {
            l.part == part
                && l.kind == LinkKind::Inductor
                && (switching.contains(&l.a) || switching.contains(&l.b))
        })
    };
    let mut path = shortest(&made).or_else(|| shortest(&brought_in))?;
    path.retain(|p| !own_inductor(*p));
    Some(path)
}

impl Check for Pin3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A connector pin that hands a rail out (a regulator feeds it) and reaches the power pins of on-board parts
    /// through nothing but passive links (ferrite, fuse, 0 Ω, diode, a discrete FET): no load switch or eFuse
    /// between. Through a fuse on every way to the loads it is a suggestion, one level lower.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let feeds = cx.feeds();
        let mut out = Vec::new();
        for (port, way) in ports(cx) {
            if way != Way::Out {
                continue;
            }
            let region = feeds.region([port.net], &power_path);
            let loads = loads_on(cx, region.keys().copied());
            if loads.is_empty() {
                continue;
            }
            let load_nets: BTreeSet<NetId> = loads.iter().filter_map(|p| b.pin(*p).net).collect();
            let fused = load_nets.iter().all(|n| {
                region[n].iter().any(|p| {
                    feeds
                        .links
                        .iter()
                        .any(|l| l.part == *p && l.kind == LinkKind::Fuse)
                })
            });
            let supply = supply_path(cx, &port);
            let path = match &supply {
                Some(parts) if parts.is_empty() => "directly".to_owned(),
                Some(parts) => format!("through {} only", designators(cx, parts.iter().copied())),
                None => "with no load switch".to_owned(),
            };
            let mut f = cx
                .finding(&META)
                .pins(port.pins.iter().copied())
                .net(port.net)
                .related_parts(supply.into_iter().flatten())
                .related_parts(loads.iter().map(|p| b.pin(*p).part))
                .message(format!(
                    "{} hands {} out to the connector {path}: a short there pulls down the rail {} run from",
                    pin_list(cx, &port.pins),
                    b.net(port.net).name,
                    designators(cx, loads.iter().map(|p| b.pin(*p).part)),
                ))
                .fix("a current-limited load switch or eFuse per output (TPS2553, TPS25947 class) with its fault output read by the MCU, or a separate regulator for the outputs");
            if fused {
                f = f.severity(Severity::Suggestion);
            }
            out.push(f.build());
        }
        out
    }
}

inventory::submit!(Registered(&Pin3));

#[cfg(test)]
mod tests {
    #[test]
    fn rail_handed_out() {
        let found = crate::testing::fingerprints(&super::Pin3, "pin-3_unprotected_outputs");
        assert_eq!(
            found,
            [
                "PIN-3:net +3V3_OUT|pin J2.1",
                "PIN-3:net +3V3|pin J3.1",
                "PIN-3:net +5V0_OUT|pin J2.2"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn the_parts_from_the_supply_to_the_port() {
        // The jack feeds the header through FB1 and the regulator through D1, which is not on the way to the header
        let report = crate::testing::report_with(
            &super::Pin3,
            "pin-3_series_parts",
            &crate::RunOptions::default(),
        );
        let messages: Vec<&str> = report.findings.iter().map(|f| f.message.as_str()).collect();
        assert!(
            matches!(messages[..], [m] if m.contains("connector through FB1 only")),
            "{messages:?}"
        );
    }
}
