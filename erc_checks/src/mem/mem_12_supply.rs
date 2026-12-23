//! The supply of a memory card: the socket's supply pin and the nets that share its supply. What `MEM-12` and `SEQ-9`
//! share.

use crate::Ctx;
use crate::usb::connected;
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS};
use erc_model::{NetId, PartId, PinId};
use std::collections::BTreeSet;

/// The connected supply pin of a card socket with its net
pub(crate) fn card_supply(cx: &Ctx, socket: PartId) -> Option<(PinId, NetId)> {
    let b = cx.board();
    b.part(socket)
        .pins
        .iter()
        .filter(|pin| {
            let name = b.pin(**pin).name.to_uppercase();
            matches!(name.as_str(), "VDD" | "VDD1" | "VCC")
        })
        .find_map(|pin| Some((*pin, connected(cx, *pin)?)))
        .filter(|(_, net)| !cx.power().is_ground(*net))
}

/// The nets that come up and go down with `net`: those behind ferrites, inductors, fuses, net ties and resistors small
/// enough to feed a load. A jumper may be left open, so it joins nothing.
pub(crate) fn shared_supply(cx: &Ctx, net: NetId) -> BTreeSet<NetId> {
    let passes = |link: &Link| match link.kind {
        LinkKind::Ferrite
        | LinkKind::Inductor
        | LinkKind::Fuse
        | LinkKind::NetTie
        | LinkKind::Internal => true,
        LinkKind::Resistor => link.ohms.is_some_and(|ohms| ohms <= MAX_FEED_OHMS),
        LinkKind::Diode | LinkKind::Switch | LinkKind::Jumper | LinkKind::Transistor => false,
    };
    cx.feeds().region([net], &passes).into_keys().collect()
}
