//! `GND` - grounds: the split grounds, chassis and shields of [`erc_analysis::power`] and the parts joining them

mod gnd_1;
mod gnd_2;
mod gnd_3;
mod gnd_4;
mod gnd_5;
mod gnd_6;
mod gnd_7;
mod iso_spans;
pub(crate) mod isolation;
mod regulator_ground;

pub(crate) use crate::text::designators;

use crate::Ctx;
use erc_analysis::graph::net_pins;
use erc_model::{NetId, PartId};

/// The fitted two-pin parts from `net` to another net that `to` accepts, with that net
pub(crate) fn links(cx: &Ctx, net: NetId, to: &dyn Fn(NetId) -> bool) -> Vec<(PartId, NetId)> {
    let b = cx.board();
    let mut out: Vec<(PartId, NetId)> = net_pins(b, net)
        .filter_map(|pin| {
            let part = b.pin(pin).part;
            if !cx.fitted(part) || b.part(part).pins.len() != 2 {
                return None;
            }
            let far = b
                .part(part)
                .pins
                .iter()
                .filter(|q| **q != pin)
                .find_map(|q| b.pin(*q).net)?;
            (far != net && to(far)).then_some((part, far))
        })
        .collect();
    out.sort();
    out.dedup();
    out
}
