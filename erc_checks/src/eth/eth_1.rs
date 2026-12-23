//! `ETH-1` Magnetics centre taps terminated for the wrong PHY type

use super::eth_5::tap_of;
use super::eth_ports::{carries_supply, joined, may_be_driven, pads};
use super::eth_straps::datasheet;
use crate::mem::line_nets;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_model::part_data::{CentreTaps, EthernetPhy};
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Eth1;

static META: CheckMeta = CheckMeta {
    id: "ETH-1",
    category: "ETH",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// A PHY and a transformer, or a jack with one inside, on its line pins
struct Port<'c> {
    phy: PartId,
    data: &'c EthernetPhy,
    magnetics: PartId,
    /// The centre taps on the side of the PHY
    taps: Vec<PinId>,
    /// The place in the datasheet of the magnetics that names them
    taps_doc: Option<&'c str>,
}

impl Check for Eth1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The PHY-side centre taps of the magnetics on the line pins of each PHY with part data, against where the
    /// PHY's datasheet connects them. A tap on a net that another active part may drive is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        ports(cx)
            .iter()
            .flat_map(|port| match port.data.centre_taps {
                CentreTaps::Supply => Vec::from_iter(without_supply(cx, port)),
                CentreTaps::Capacitors => not_on_capacitors(cx, port),
            })
            .collect()
    }
}

fn ports<'c>(cx: &'c Ctx<'_>) -> Vec<Port<'c>> {
    let b = cx.board();
    let mut out = Vec::new();
    for (phy, entry) in &cx.part_data().entries {
        let Some(data) = &entry.data.ethernet_phy else {
            continue;
        };
        if !cx.fitted(*phy) {
            continue;
        }
        let lines: BTreeSet<NetId> = data
            .lines
            .iter()
            .flat_map(|name| named_pins(cx.view(), *phy, std::slice::from_ref(name)))
            .filter_map(|pin| connected(cx, pin))
            .filter(|net| !cx.power().is_power_net(*net))
            .flat_map(|net| line_nets(cx, net))
            .collect();
        let on_lines: BTreeSet<PartId> = lines
            .iter()
            .flat_map(|net| net_pins(b, *net))
            .map(|p| b.pin(p).part)
            .filter(|p| p != phy && cx.fitted(*p))
            .collect();
        for magnetics in on_lines {
            let (taps, taps_doc) = taps(cx, magnetics, &lines);
            if !taps.is_empty() {
                out.push(Port {
                    phy: *phy,
                    data,
                    magnetics,
                    taps,
                    taps_doc,
                });
            }
        }
    }
    out
}

/// The centre taps of a part on the side of the PHY: by the part database, else by the names of a transformer or
/// jack whose windings of that name are all on the PHY's lines
fn taps<'c>(
    cx: &'c Ctx<'_>,
    part: PartId,
    lines: &BTreeSet<NetId>,
) -> (Vec<PinId>, Option<&'c str>) {
    let entry = cx.part_data().get(part);
    if let Some(data) = entry.and_then(|e| e.data.magnetics.as_ref()) {
        return (pads(cx, part, &data.phy_taps), Some(data.doc.as_str()));
    }
    let class = cx.classes().get(part);
    if class != PartClass::Transformer && !class.is_connector() {
        return (Vec::new(), None);
    }
    let b = cx.board();
    let pins = &b.part(part).pins;
    let on_phy_side = |tap: &str| {
        let mut ends = pins
            .iter()
            .map(|p| b.pin(*p))
            .filter(|p| {
                let name = p.name.to_uppercase();
                name.starts_with(tap) && name.ends_with(['+', '-'])
            })
            .peekable();
        ends.peek().is_some() && ends.all(|p| p.net.is_some_and(|n| lines.contains(&n)))
    };
    let taps = pins
        .iter()
        .copied()
        .filter(|p| tap_of(&b.pin(*p).name).is_some_and(|tap| on_phy_side(&tap)));
    (taps.collect(), None)
}

/// The nets a direct current reaches from a tap through passive parts other than the magnetics, up to the rails and
/// grounds
fn reached(cx: &Ctx, port: &Port, net: NetId) -> BTreeSet<NetId> {
    joined(
        cx,
        net,
        |e| {
            e.part != port.magnetics
                && (carries_supply(e) || matches!(e.element, Element::Resistor(_)))
        },
        |n| cx.power().is_power_net(n),
    )
}

/// Whether another part than the magnetics may drive one of the nets that are no rail or ground
fn unclear(cx: &Ctx, port: &Port, nets: &BTreeSet<NetId>) -> bool {
    nets.iter()
        .any(|n| !cx.power().is_power_net(*n) && may_be_driven(cx, *n, port.magnetics))
}

/// The finding on taps that reach no supply where the PHY's drivers are biased through them
fn without_supply(cx: &Ctx, port: &Port) -> Option<Finding> {
    let unbiased: Vec<PinId> = port
        .taps
        .iter()
        .copied()
        .filter(|tap| {
            let Some(net) = connected(cx, *tap) else {
                return true;
            };
            let nets = reached(cx, port, net);
            !nets.iter().any(|n| cx.power().is_rail(*n)) && !unclear(cx, port, &nets)
        })
        .collect();
    (!unbiased.is_empty()).then(|| {
        finding(
            cx,
            port,
            &unbiased,
            "without a supply, and the line drivers get their bias through the centre taps",
            "to the analog supply",
            BTreeSet::new(),
        )
    })
}

/// The findings on taps that are not each on a capacitor of its own to ground, one for each way they are not
fn not_on_capacitors(cx: &Ctx, port: &Port) -> Vec<Finding> {
    let mut fed = (Vec::new(), BTreeSet::new());
    let mut grounded = (Vec::new(), BTreeSet::new());
    let mut single = Vec::new();
    let mut bare = Vec::new();
    for tap in port.taps.iter().copied() {
        let Some(net) = connected(cx, tap) else {
            bare.push(tap);
            continue;
        };
        let nets = reached(cx, port, net);
        let rail = nets.iter().copied().find(|n| cx.power().is_rail(*n));
        let ground = nets.iter().copied().find(|n| cx.power().is_ground(*n));
        if let Some(rail) = rail {
            fed.0.push(tap);
            fed.1.insert(rail);
        } else if let Some(ground) = ground {
            grounded.0.push(tap);
            grounded.1.insert(ground);
        } else if !unclear(cx, port, &nets) {
            single.push((tap, nets));
        }
    }
    let mut tied = Vec::new();
    for (tap, nets) in &single {
        let shared = single
            .iter()
            .any(|(other, theirs)| other != tap && !nets.is_disjoint(theirs));
        if shared {
            tied.push(*tap);
        } else if !nets.iter().any(|n| has_capacitor(cx, *n)) {
            bare.push(*tap);
        }
    }
    let wanted = "each through a capacitor of its own to ground";
    [
        (
            fed.0,
            "on a supply, and the voltage-mode drivers set the common-mode voltage of each pair themselves",
            fed.1,
        ),
        (
            grounded.0,
            "straight on ground, which shorts the common-mode voltage that the voltage-mode drivers set",
            grounded.1,
        ),
        (
            tied,
            "tied together, and the pairs can be at different common-mode voltages",
            BTreeSet::new(),
        ),
        (bare, "without a capacitor to ground", BTreeSet::new()),
    ]
    .into_iter()
    .filter(|(taps, _, _)| !taps.is_empty())
    .map(|(taps, what, nets)| finding(cx, port, &taps, what, wanted, nets))
    .collect()
}

/// Whether a capacitor leads from a net to a ground
fn has_capacitor(cx: &Ctx, net: NetId) -> bool {
    cx.conduction()
        .edges_at(net)
        .any(|e| matches!(e.element, Element::Capacitor(_)) && cx.power().is_ground(e.far(net)))
}

fn finding(
    cx: &Ctx,
    port: &Port,
    taps: &[PinId],
    what: &str,
    wanted: &str,
    nets: BTreeSet<NetId>,
) -> Finding {
    let phy = designators(cx, [port.phy]);
    let on = if nets.is_empty() {
        String::new()
    } else {
        let names: Vec<&str> = nets
            .iter()
            .map(|n| cx.board().net(*n).name.as_str())
            .collect();
        format!(" ({})", names.join(", "))
    };
    let mut f = cx
        .finding(&META)
        .part(port.phy)
        .pins(taps.iter().copied())
        .related_parts([port.magnetics])
        .related_nets(nets)
        .message(format!(
            "centre taps of the magnetics {} on the side of the Ethernet PHY {phy}: {} {what}{on}",
            designators(cx, [port.magnetics]),
            pin_list(cx, taps)
        ))
        .fact(
            format!("centre taps for {phy}"),
            wanted,
            datasheet(&port.data.doc),
        );
    if let Some(doc) = port.taps_doc {
        f = f.fact("centre tap pins", pin_list(cx, &port.taps), datasheet(doc));
    }
    f.related_pins(port.taps.iter().copied())
        .fix(format!(
            "the centre taps on the side of the PHY {wanted}, as the datasheet of {phy} shows"
        ))
        .build()
}

inventory::submit!(Registered(&Eth1));

#[cfg(test)]
mod tests {
    #[test]
    fn centre_taps() {
        // Right: U1 with T1 on the supply through a bead; U3 with T3, a capacitor on each tap
        let found = crate::testing::fingerprints(&super::Eth1, "eth-1_centre_taps");
        assert_eq!(
            found,
            [
                "ETH-1:part U2|pin T2.2|pin T2.7",
                "ETH-1:part U4|pin T4.1|pin T4.10|pin T4.4|pin T4.7",
                "ETH-1:part U5|pin T5.10|pin T5.7",
                "ETH-1:part U5|pin T5.1|pin T5.4",
            ],
            "{found:?}"
        );
    }
}
