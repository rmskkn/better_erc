//! The 3D model files behind the placed footprints, for the checks on them (`LIB-22`, `LIB-26`): what is wrong with a
//! file once, over every part that shows it

use crate::Ctx;
use crate::libraries::Model;
use erc_model::{PartId, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

/// The parts whose footprint shows a model that `judge` finds something wrong with, by its verdict, in natural order
/// of their designators
pub(super) fn parts_by<K: Ord>(
    cx: &Ctx,
    judge: impl Fn(&Model) -> Option<K>,
) -> BTreeMap<K, Vec<PartId>> {
    let b = cx.board();
    let components: BTreeSet<PartId> = cx.components().collect();
    let mut found: BTreeMap<K, Vec<PartId>> = BTreeMap::new();
    let footprints = b.layout.iter().flat_map(|l| &l.footprints);
    for (f, shown) in footprints.zip(cx.footprint_models()) {
        let Some(p) = f.part.filter(|p| components.contains(p)) else {
            continue;
        };
        for wrong in shown.models.iter().filter_map(&judge) {
            let parts = found.entry(wrong).or_default();
            if !parts.contains(&p) {
                parts.push(p);
            }
        }
    }
    for parts in found.values_mut() {
        parts.sort_by(|x, y| natural_cmp(&b.part(*x).designator, &b.part(*y).designator));
    }
    found
}

/// The designators of `parts`, joined
pub(super) fn refs(cx: &Ctx, parts: &[PartId]) -> String {
    let b = cx.board();
    let refs: Vec<&str> = parts
        .iter()
        .map(|p| b.part(*p).designator.as_str())
        .collect();
    refs.join(", ")
}
