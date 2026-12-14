//! `DRAW-39` Nets that travel together between blocks drawn as single labels, not as a bus

use super::arrange::{self, SheetPlan};
use super::{MM, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding, Location};

pub struct Draw39;

static META: CheckMeta = CheckMeta {
    id: "DRAW-39",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry, Need::PartClasses],
    overlaps: &[],
    params: &arrange::PARAMS,
};

impl Check for Draw39 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet, each bundle of the arrangement (`TOOL-22`): `bus_members` nets or more with related names (an
    /// index, a shared prefix or suffix, one interface) between a pair of blocks, joined by labels and on no drawn
    /// bus, of which the proposed placement wires `bus_members` or more. Members on pins scattered around an IC keep
    /// their labels.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let bus_members = cx.param(&META, arrange::BUS_MEMBERS.name).max(2.0) as usize;
        let mut out = Vec::new();
        for (plan, scene) in cx.arranged().iter().zip(cx.scenes()) {
            for bundle in &plan.bundles {
                // A bus needs its members to leave each block together; the proposal wires those that do
                let wired = bundle
                    .nets
                    .iter()
                    .filter(|i| plan.proposal.nets[**i].joins < plan.nets[**i].joins)
                    .count();
                if bundle.on_bus || wired < bus_members {
                    continue;
                }
                let names: Vec<&str> = bundle
                    .nets
                    .iter()
                    .map(|i| plan.nets[*i].name.as_str())
                    .collect();
                let sheet = sheet_subject(cx, scene);
                let at = bundle
                    .nets
                    .iter()
                    .find_map(|i| plan.nets[*i].label)
                    .map(|l| scene.geometry.labels[l].at);
                out.push(
                    cx.finding(&META)
                        .subject(sheet)
                        .item(sheet, format!("bus {}", bundle.name))
                        .related_parts(named_parts(cx, plan, &bundle.blocks))
                        .location(Location {
                            file: scene.geometry.file.clone(),
                            what: format!("label {}", names[0]),
                            line: None,
                            at: at.map(|p| (p.x as f64 / MM, p.y as f64 / MM)),
                            related: None,
                        })
                        .message(format!(
                            "{} nets run together between {} as single labels: {}",
                            names.len(),
                            places(plan, &bundle.blocks, bundle.ports),
                            names.join(", ")
                        ))
                        .fix(format!(
                            "draw them as the bus {} between those blocks, or as wires where the blocks sit side by side",
                            bundle.name
                        ))
                        .build(),
                );
            }
        }
        out
    }
}

/// The part each of `blocks` is named after, where it is named after a part
pub(super) fn named_parts(cx: &Ctx, plan: &SheetPlan, blocks: &[usize]) -> Vec<erc_model::PartId> {
    let parts = &cx.board().parts;
    blocks
        .iter()
        .filter_map(|b| {
            let block = &plan.blocks[*b];
            block
                .parts
                .iter()
                .copied()
                .find(|p| parts[p.index()].designator == block.name)
        })
        .collect()
}

/// `U1001 and U1002`, `the sheet's ports, U1101 and U1102`
pub(super) fn places(plan: &SheetPlan, blocks: &[usize], ports: bool) -> String {
    let mut names: Vec<String> = Vec::new();
    if ports {
        names.push("the sheet's ports".to_owned());
    }
    names.extend(blocks.iter().map(|b| plan.blocks[*b].name.clone()));
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.join(""),
    }
}

inventory::submit!(Registered(&Draw39));

#[cfg(test)]
mod tests {
    /// The sheet's nets on a bus named by a bus alias are a bus already
    #[test]
    fn a_bus_alias_counts_as_the_bus() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../test_schematics/sources/draw-39_bundle_as_labels.kicad_sch"
        );
        let sheet = std::fs::read_to_string(path).expect("the test schematic is in the repo");
        let plain = crate::testing::fingerprints_of(&super::Draw39, &sheet);
        assert_eq!(plain, ["DRAW-39:item bus D[0..3]|sheet /"]);
        let bus = "(bus_alias \"DATA\" (members \"D[0..3]\"))\n\
             (bus (pts (xy 20.32 180.34) (xy 40.64 180.34)) (stroke (width 0) (type default)) \
             (uuid \"d3900000-0000-4000-8000-0000000009a0\"))\n\
             (label \"{DATA}\" (at 20.32 180.34 0) (effects (font (size 1.27 1.27)) (justify left bottom)) \
             (uuid \"d3900000-0000-4000-8000-0000000009a1\"))\n(wire";
        let named = sheet.replacen("(wire", bus, 1);
        assert_eq!(
            crate::testing::fingerprints_of(&super::Draw39, &named),
            Vec::<String>::new()
        );
    }
}
