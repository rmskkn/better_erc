//! `DRAW-52` Label island: a small part, or a few parts wired to each other, joined to the sheet by labels only

use super::links::{Placed, groups, label_names, placed, symbol_item};
use super::{location, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::Scene;
use erc_model::{LabelKind, NetId, PartId};
use std::collections::BTreeSet;

pub struct Draw52;

const PARTS_MAX: Param = Param {
    name: "parts_max",
    default: 3.0,
    unit: "",
    doc: "most parts wired to each other that still make an island; a larger group is a circuit of its own",
    choices: &[],
};

const PINS_MAX: Param = Param {
    name: "pins_max",
    default: 4.0,
    unit: "",
    doc: "most drawn pins a symbol of an island has: an IC with a label on every pin is a hub, not an island",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-52",
    category: "DRAW",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry, Need::PartClasses],
    overlaps: &[],
    params: &[PARTS_MAX, PINS_MAX],
};

/// The most parts wired to each other that still make a small group
pub(super) fn parts_max(cx: &Ctx) -> usize {
    cx.param(&META, PARTS_MAX.name) as usize
}

/// The most drawn pins a symbol of a small group has
pub(super) fn pins_max(cx: &Ctx) -> usize {
    cx.param(&META, PINS_MAX.name) as usize
}

/// The label ties of a group when it is an island: small parts, none a connector or test point, two labels or more
fn island(
    scene: &Scene,
    parts: &[Placed],
    group: &[usize],
    parts_max: usize,
    pins_max: usize,
) -> Option<BTreeSet<usize>> {
    let members = || group.iter().map(|i| &parts[*i]);
    let distinct: BTreeSet<PartId> = members().map(|p| p.part).collect();
    let small = members().all(|p| p.pins.len() <= pins_max && !p.expected);
    if distinct.len() > parts_max || !small {
        return None;
    }
    let labelled: BTreeSet<usize> = members()
        .flat_map(|p| &p.pins)
        .map(|(t, _)| *t)
        .filter(|t| !label_names(scene, *t).is_empty())
        .collect();
    (labelled.len() >= 2).then_some(labelled)
}

/// The nets of the local and global labels on these ties
fn label_nets(cx: &Ctx, scene: &Scene, ties: &BTreeSet<usize>) -> BTreeSet<NetId> {
    let g = scene.geometry;
    ties.iter()
        .flat_map(|t| &scene.ties[*t].labels)
        .map(|l| &g.labels[*l])
        .filter(|l| matches!(l.kind, LabelKind::Local | LabelKind::Global))
        .filter_map(|drawn| {
            let mut labels = cx.board().labels.iter();
            labels
                .find(|l| {
                    Some(l.sheet) == scene.sheet && l.kind == drawn.kind && l.at == Some(drawn.at)
                })?
                .net
        })
        .collect()
}

fn finding(
    cx: &Ctx,
    scene: &Scene,
    parts: &[&Placed],
    labels: &BTreeSet<usize>,
) -> Option<Finding> {
    let sheet = sheet_subject(cx, scene);
    let items: Vec<_> = parts
        .iter()
        .filter_map(|p| symbol_item(scene, p.symbol))
        .collect();
    let first = items.first()?;
    let mut names: Vec<String> = labels.iter().flat_map(|t| label_names(scene, *t)).collect();
    names.sort_by(|a, b| erc_model::natural_cmp(a, b));
    names.dedup();
    let ids: BTreeSet<PartId> = parts.iter().map(|p| p.part).collect();
    let who = crate::text::designators(cx, ids.iter().copied());
    let message = if ids.len() == 1 {
        format!(
            "{who} is joined to the sheet by labels only ({}): no wire to another part",
            names.join(", ")
        )
    } else {
        format!(
            "{who} are wired only to each other and joined to the sheet by labels only ({})",
            names.join(", ")
        )
    };
    let mut f = cx
        .finding(&META)
        .subject(sheet)
        .parts(ids.iter().copied())
        .related_nets(label_nets(cx, scene, labels))
        .location(location(scene, first, first.rect.center()));
    for i in &items {
        f = f.scene_item(sheet, i);
    }
    Some(
        f.message(message)
            .fix("draw the part wired into the circuit it serves; keep labels for links between sections and sheets")
            .build(),
    )
}

impl Check for Draw52 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet, groups of parts wired to each other (the units of one part count as one group) whose pins reach the
    /// rest of the sheet only through labels, two of them at least. A group holding a connector or a test point, a
    /// symbol with many pins, or more than a few parts is no island: labels are their job.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let (parts_max, pins_max) = (parts_max(cx), pins_max(cx));
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let parts = placed(cx, scene);
            for group in groups(&parts) {
                let Some(labels) = island(scene, &parts, &group, parts_max, pins_max) else {
                    continue;
                };
                let members: Vec<&Placed> = group.iter().map(|i| &parts[*i]).collect();
                out.extend(finding(cx, scene, &members, &labels));
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw52));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with};

    #[test]
    fn islands() {
        assert_eq!(
            fingerprints(&super::Draw52, "draw-52_label_islands"),
            [
                "DRAW-52:item C1 body|item R2 body|part C1|part R2|sheet /",
                "DRAW-52:item R1 body|part R1|sheet /",
            ]
        );
    }

    #[test]
    fn larger_groups_with_a_higher_limit() {
        let mut opts = crate::RunOptions::default();
        opts.config.set("DRAW-52.parts_max", 4.0).unwrap();
        let found = fingerprints_with(&super::Draw52, "draw-52_label_islands", &opts);
        assert!(
            found
                .iter()
                .any(|f| f.contains("part R6|part R7|part R8|part R9")),
            "{found:?}"
        );
    }

    #[test]
    fn wired_sheet_is_quiet() {
        assert!(fingerprints(&super::Draw52, "draw-29_pin_on_pin").is_empty());
    }
}
