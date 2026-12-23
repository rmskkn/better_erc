//! The parts around an Ethernet port: the nets that windings, beads and diodes join, and the pads of magnetics. What
//! `ETH-1`, `ETH-10` and `ETH-13` share.

use crate::Ctx;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

/// The nets that the channels `through` accepts join to `from`, which is one of them; `last` nets are reached but not
/// passed
pub(super) fn joined(
    cx: &Ctx,
    from: NetId,
    through: impl Fn(&Edge) -> bool,
    last: impl Fn(NetId) -> bool,
) -> BTreeSet<NetId> {
    let graph = cx.conduction();
    let mut found = BTreeSet::from([from]);
    let mut next = vec![from];
    while let Some(net) = next.pop() {
        if last(net) {
            continue;
        }
        for edge in graph.edges_at(net).filter(|e| through(e)) {
            let far = edge.far(net);
            if found.insert(far) {
                next.push(far);
            }
        }
    }
    found
}

/// A channel that passes a supply current either way: a winding, a bead, a tie or a fuse
pub(super) fn carries_supply(edge: &Edge) -> bool {
    matches!(
        edge.element,
        Element::Inductor | Element::Ferrite | Element::Short | Element::Fuse
    )
}

/// The pins of a part with these pad numbers
pub(super) fn pads(cx: &Ctx, part: PartId, numbers: &[String]) -> Vec<PinId> {
    let b = cx.board();
    let pins = b.part(part).pins.iter().copied();
    pins.filter(|p| numbers.contains(&b.pin(*p).number))
        .collect()
}

/// Whether a net has a pin of a fitted part that may drive it: any but `own`, passive parts and test points
pub(super) fn may_be_driven(cx: &Ctx, net: NetId, own: PartId) -> bool {
    let b = cx.board();
    net_pins(b, net).any(|p| {
        let part = b.pin(p).part;
        let class = cx.classes().get(part);
        let passive = class.is_resistor()
            || class.is_capacitor()
            || class.is_dc_tie()
            || class.is_fuse()
            || matches!(class, PartClass::Inductor | PartClass::TestPoint);
        part != own && cx.fitted(part) && !passive
    })
}
