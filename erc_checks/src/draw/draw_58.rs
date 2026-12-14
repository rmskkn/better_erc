//! `DRAW-58` Blocks of a sheet joined by labels where a placement would wire them

use super::arrange::{self, SheetPlan};
use super::sheet_subject;
use crate::meta::*;
use crate::{Ctx, Finding};
use std::collections::BTreeMap;

pub struct Draw58;

const SAVED_MIN: Param = Param {
    name: "saved_min",
    default: 3.0,
    unit: "",
    doc: "fewest joins by label between blocks that the proposed placement must turn into wires or buses",
    choices: &[],
};

const SHARE_MIN: Param = Param {
    name: "share_min",
    default: 0.3,
    unit: "",
    doc: "smallest share of a sheet's joins by label between blocks that the proposed placement must save",
    choices: &[],
};

/// Block pairs the finding names
const CHANGES_SHOWN: usize = 3;

static META: CheckMeta = CheckMeta {
    id: "DRAW-58",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry, Need::PartClasses],
    overlaps: &[],
    params: &[
        arrange::PLACES_MAX,
        arrange::BUS_MEMBERS,
        arrange::STARTS,
        arrange::PASSES,
        SAVED_MIN,
        SHARE_MIN,
    ],
};

/// The check's settings, which the arrangement reads its own from
pub(super) fn meta() -> &'static CheckMeta {
    &META
}

impl Check for Draw58 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet, the joins by label between blocks as drawn against those the arrangement (`TOOL-22`) leaves: a
    /// finding when it saves `saved_min` of them or more, and at least `share_min` of the sheet's.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let saved_min = cx.param(&META, SAVED_MIN.name).max(1.0) as usize;
        let share_min = cx.param(&META, SHARE_MIN.name);
        let mut out = Vec::new();
        for (plan, scene) in cx.arranged().iter().zip(cx.scenes()) {
            let after = plan.proposal.joins;
            let saved = plan.joins.saturating_sub(after);
            if saved < saved_min || (saved as f64) < share_min * plan.joins as f64 {
                continue;
            }
            let sheet = sheet_subject(cx, scene);
            let (text, shown) = changes(plan);
            out.push(
                cx.finding(&META)
                    .subject(sheet)
                    .related_parts(super::draw_39::named_parts(cx, plan, &shown))
                    .message(format!(
                        "{} joins by label between blocks; placed as proposed, {after} are left: {}",
                        plan.joins,
                        text
                    ))
                    .fix(format!(
                        "place the blocks side by side as `berc arrange {}` proposes and wire them",
                        plan.file
                    ))
                    .input("joins", plan.joins)
                    .input("after", after)
                    .build(),
            );
        }
        out
    }
}

/// The block sets with the most nets the proposal wires, `U1001 and U1002 (MUX_S0, MUX_S1, MUX_OUT)`, and the
/// blocks they name
fn changes(plan: &SheetPlan) -> (String, Vec<usize>) {
    let mut by_blocks: BTreeMap<&[usize], Vec<&str>> = BTreeMap::new();
    for d in &plan.proposal.nets {
        let n = &plan.nets[d.net];
        if d.joins < n.joins {
            by_blocks
                .entry(&n.blocks)
                .or_default()
                .push(n.name.as_str());
        }
    }
    let mut ranked: Vec<(String, &[usize], Vec<&str>)> = by_blocks
        .into_iter()
        .map(|(blocks, nets)| (super::draw_39::places(plan, blocks, false), blocks, nets))
        .collect();
    ranked.sort_by(|a, b| b.2.len().cmp(&a.2.len()).then_with(|| a.0.cmp(&b.0)));
    let shown: Vec<String> = ranked
        .iter()
        .take(CHANGES_SHOWN)
        .map(|(at, _, nets)| format!("{at} ({})", nets.join(", ")))
        .collect();
    let mut blocks: Vec<usize> = ranked
        .iter()
        .take(CHANGES_SHOWN)
        .flat_map(|r| r.1.iter().copied())
        .collect();
    blocks.sort_unstable();
    blocks.dedup();
    let more = ranked.len().saturating_sub(CHANGES_SHOWN);
    let tail = if more > 0 {
        format!(", and {more} more")
    } else {
        String::new()
    };
    (format!("{}{tail}", shown.join("; ")), blocks)
}

inventory::submit!(Registered(&Draw58));
