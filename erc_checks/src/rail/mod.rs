//! `RAIL` - power rails: what feeds them and what they feed, on the rails of [`erc_analysis::power`] and the
//! sources and links of [`erc_analysis::feed`]

pub(crate) mod enable_net;
mod rail_1;
mod rail_10;
mod rail_11;
mod rail_12;
mod rail_13;
mod rail_14;
mod rail_15;
mod rail_16;
mod rail_17;
mod rail_18;
mod rail_19;
mod rail_2;
mod rail_20;
mod rail_21;
pub(crate) mod rail_22;
mod rail_23;
mod rail_24;
mod rail_25;
mod rail_26;
mod rail_3;
mod rail_4;
mod rail_5;
mod rail_6;
mod rail_7;
mod rail_8;
mod rail_9;
mod rail_input;
pub(crate) mod rail_switching;

use crate::Ctx;
use crate::meta::{CheckMeta, Param};
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS, SourceKind};
use erc_analysis::power::{NameRole, is_bootstrap_pin, read_name};
use erc_model::{NetId, PartId, PinId};
use std::collections::BTreeMap;

pub(crate) use crate::text::{designators, pin_list};

/// The threshold of what a rail check accepts as a feed
pub(crate) const MAX_FEED: Param = Param {
    name: "max_feed",
    default: MAX_FEED_OHMS,
    unit: "Ω",
    doc: "the largest series resistor that still feeds a rail (an RC filter, a shunt)",
    choices: &[],
};

/// Whether a link carries power for the rail checks: anything but a resistor above `max_feed` (or of unknown
/// value)
pub(crate) fn feeds_power(cx: &Ctx, meta: &CheckMeta) -> impl Fn(&Link) -> bool {
    let max = cx.param(meta, MAX_FEED.name);
    move |l: &Link| l.kind != LinkKind::Resistor || l.ohms.is_some_and(|r| r <= max)
}

/// The nets any source reaches, with the link parts on the way; a resistor of any value into a net a zener holds
/// to ground (a shunt regulator) feeds it. A diode whose anode sits on a rail with a voltage feeds its cathode's
/// net, whether or not a source reaches that rail (a reverse-protection or diode-OR feed): an unfed rail is its own
/// finding, and the nets behind it are not reported again. The cathode's net sits a diode drop below the rail and
/// keeps no voltage of its own.
pub(crate) fn fed(cx: &Ctx, meta: &CheckMeta) -> BTreeMap<NetId, Vec<PartId>> {
    let pass = feeds_power(cx, meta);
    let feeds = cx.feeds();
    let power = cx.power();
    let mut fed = feeds.fed_by(
        &[
            SourceKind::Regulator,
            SourceKind::LoadSwitch,
            SourceKind::PowerOut,
            SourceKind::Connector,
            SourceKind::Battery,
        ],
        &pass,
    );
    let from_rails: Vec<(NetId, PartId)> = feeds
        .links
        .iter()
        .filter(|l| l.kind == LinkKind::Diode && power.is_rail(l.a) && power.volts(l.a).is_some())
        .filter_map(|l| Some((l.other(l.a)?, l.part)))
        .filter(|(cathode, _)| !fed.contains_key(cathode))
        .collect();
    for (cathode, diode) in from_rails {
        for (n, rest) in feeds.reach([cathode], &pass) {
            fed.entry(n)
                .or_insert_with(|| std::iter::once(diode).chain(rest).collect());
        }
    }
    loop {
        let shunted: Vec<(NetId, Vec<PartId>)> = feeds
            .links
            .iter()
            .filter(|l| l.kind == LinkKind::Resistor)
            .flat_map(|l| [(l.a, l.b, l.part), (l.b, l.a, l.part)])
            .filter(|(from, to, _)| {
                fed.contains_key(from) && !fed.contains_key(to) && !feeds.shunts_on(*to).is_empty()
            })
            .map(|(from, to, r)| {
                let mut path = fed[&from].clone();
                path.push(r);
                (to, path)
            })
            .collect();
        if shunted.is_empty() {
            return fed;
        }
        for (net, path) in shunted {
            for (n, rest) in feeds.reach([net], &pass) {
                fed.entry(n)
                    .or_insert_with(|| path.iter().chain(&rest).copied().collect());
            }
        }
    }
}

/// Whether a pin is named like a ground (`GND`, `VSS`, `AGND`)
pub(crate) fn ground_named(cx: &Ctx, pin: PinId) -> bool {
    matches!(
        read_name(&cx.board().pin(pin).name, false).role,
        NameRole::Ground(_)
    )
}

/// Whether a pin is a regulator's bootstrap pin (`BST`, `CBOOT`): some libraries type it a power input, yet its net
/// is no rail
pub(crate) fn bootstrap(cx: &Ctx, pin: PinId) -> bool {
    let p = cx.board().pin(pin);
    cx.classes().get(p.part).is_regulator() && is_bootstrap_pin(&p.name)
}

/// Whether all component pins on a net belong to one part (a pin alone, or a part's pins joined to nothing else)
pub(crate) fn one_part(cx: &Ctx, net: NetId) -> Option<PartId> {
    let b = cx.board();
    let mut parts = erc_analysis::graph::net_pins(b, net).map(|p| b.pin(p).part);
    let first = parts.next()?;
    parts.all(|p| p == first).then_some(first)
}
