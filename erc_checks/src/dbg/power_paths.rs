//! What `DBG-9` and `DBG-13` share: the nets that are one supply, joined by parts that carry it on

use crate::Ctx;
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS};
use erc_model::NetId;
use std::collections::BTreeSet;

/// Whether a link carries a supply on whatever the board does: a ferrite, inductor, fuse, net tie, jumper, or a
/// resistor small enough for a filter or a shunt. No diode, transistor or switch.
pub(super) fn carries(link: &Link) -> bool {
    match link.kind {
        LinkKind::Ferrite
        | LinkKind::Inductor
        | LinkKind::Fuse
        | LinkKind::NetTie
        | LinkKind::Internal
        | LinkKind::Jumper => true,
        LinkKind::Resistor => link.ohms.is_some_and(|r| r <= MAX_FEED_OHMS),
        LinkKind::Diode | LinkKind::Switch | LinkKind::Transistor => false,
    }
}

/// `nets` and the nets joined to them by parts that carry a supply on
pub(super) fn supply(cx: &Ctx, nets: impl IntoIterator<Item = NetId>) -> BTreeSet<NetId> {
    cx.feeds().region(nets, &carries).into_keys().collect()
}
