//! The `(model ...)` entries of the placed footprints, for the checks on them (`LIB-25`, `LIB-27`, `LIB-28`): what
//! the board file says of each model, never the model file itself

use crate::Ctx;
use erc_model::layout::{Footprint, ModelEntry, Xyz};
use erc_model::{PartId, Provenance, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

/// A library footprint with the same thing wrong on each of its placements
pub(super) struct Group {
    pub lib_id: String,
    /// What is wrong, as the check's judgement words it
    pub what: String,
    /// In natural order of their designators
    pub parts: Vec<PartId>,
    /// The designators of `parts`, joined
    pub refs: String,
}

/// The placed footprints of real components that `judge` finds something wrong with, one group per library
/// footprint and verdict
pub(super) fn groups(cx: &Ctx, judge: impl Fn(PartId, &Footprint) -> Option<String>) -> Vec<Group> {
    groups_by_index(cx, |_, p, f| judge(p, f))
}

/// [`groups`] with each footprint's place in the layout, for what the context keeps per footprint
pub(super) fn groups_by_index(
    cx: &Ctx,
    judge: impl Fn(usize, PartId, &Footprint) -> Option<String>,
) -> Vec<Group> {
    let b = cx.board();
    let Some(layout) = b.layout.as_ref() else {
        return Vec::new();
    };
    let components: BTreeSet<PartId> = cx.components().collect();
    let mut found: BTreeMap<(String, String), Vec<PartId>> = BTreeMap::new();
    for (i, f) in layout.footprints.iter().enumerate() {
        let Some(p) = f.part.filter(|p| components.contains(p)) else {
            continue;
        };
        if let Some(what) = judge(i, p, f) {
            found.entry((f.lib_id.clone(), what)).or_default().push(p);
        }
    }
    found
        .into_iter()
        .map(|((lib_id, what), mut parts)| {
            parts.sort_by(|x, y| natural_cmp(&b.part(*x).designator, &b.part(*y).designator));
            let refs: Vec<&str> = parts
                .iter()
                .map(|p| b.part(*p).designator.as_str())
                .collect();
            Group {
                lib_id,
                what,
                refs: refs.join(", "),
                parts,
            }
        })
        .collect()
}

/// The shown models of `f` that `wrong` picks, each as `NAME.step by x y z`; `None` when it picks none
pub(super) fn shown_models(
    f: &Footprint,
    value: impl Fn(&ModelEntry) -> Xyz,
    wrong: impl Fn(&ModelEntry) -> bool,
) -> Option<String> {
    let bad: Vec<String> = f
        .models
        .iter()
        .filter(|m| !m.hide && wrong(m))
        .map(|m| {
            let v = value(m);
            format!("{} by {} {} {}", file_name(&m.path), v.x, v.y, v.z)
        })
        .collect();
    (!bad.is_empty()).then(|| bad.join(", "))
}

/// The file name of a model's path, which may be written with either separator
pub(super) fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The board file, the source of every fact on a model entry
pub(super) fn board_file(cx: &Ctx) -> Provenance {
    Provenance::Board {
        file: cx
            .board()
            .layout
            .as_ref()
            .map(|l| l.file.clone())
            .unwrap_or_default(),
    }
}
