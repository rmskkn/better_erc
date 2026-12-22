//! The nets a drawn symbol reaches, by the pins it draws: read by the checks that measure how far a part stands from
//! what it serves (`DRAW-14`, `DRAW-15`)

use crate::Ctx;
use erc_model::geometry::DrawnSymbol;
use erc_model::{NetId, PartId, PinId};
use std::collections::BTreeSet;

/// The pins of `part` that its symbol `s` draws, with their nets; hidden pins and pins on no net are left out
pub(super) fn drawn_pins(cx: &Ctx, s: &DrawnSymbol, part: PartId) -> Vec<(PinId, NetId)> {
    let b = cx.board();
    let drawn: BTreeSet<String> = s
        .pins
        .iter()
        .filter(|p| !p.hidden)
        .flat_map(|p| p.numbers())
        .collect();
    b.part(part)
        .pins
        .iter()
        .filter(|q| drawn.contains(&b.pin(**q).number))
        .filter_map(|q| Some((*q, b.pin(*q).net?)))
        .collect()
}
