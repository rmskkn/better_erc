//! The parts that stand between two isolated grounds, for `GND-2` and `GND-6`

use super::isolation::Isolation;
use crate::Ctx;
use erc_analysis::graph::part_nets;
use erc_model::{NetId, PartId};
use std::collections::BTreeSet;

/// The two domains that the nets of a part are in, the lower first, when barriers keep them apart. `None` for a part
/// inside one domain and for one that reaches into three.
pub(super) fn spanned_domains(
    cx: &Ctx,
    isolation: &Isolation,
    part: PartId,
) -> Option<(NetId, NetId)> {
    let domains: BTreeSet<NetId> = part_nets(cx.board(), part)
        .into_iter()
        .filter_map(|net| isolation.domain(net))
        .collect();
    let mut domains = domains.into_iter();
    match (domains.next(), domains.next(), domains.next()) {
        (Some(a), Some(b), None) if isolation.apart(a, b) => Some((a, b)),
        _ => None,
    }
}
