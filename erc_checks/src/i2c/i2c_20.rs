//! `I2C-20` Clock-stretching device on a master that cannot stretch

use super::i2c_controllers::controllers;
use super::{lines, names};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::i2c::{BusIdx, Node};
use erc_model::part_data::Behaviour;
use erc_model::{PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct I2c20;

static META: CheckMeta = CheckMeta {
    id: "I2C-20",
    category: "I2C",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::PartDb],
    overlaps: &[],
    params: &[],
};

/// The parts with a stated behaviour, and where each is stated
type Known<'c> = BTreeMap<PartId, &'c Behaviour>;

/// The controllers of a bus whose data says that they do not wait for a target
fn impatient<'c>(cx: &'c Ctx, buses: &BTreeSet<BusIdx>) -> Known<'c> {
    controllers(cx, buses)
        .into_iter()
        .filter_map(|part| {
            let data = &cx.part_data().get(part)?.data;
            Some((part, data.i2c_stretch_unsupported.as_ref()?))
        })
        .filter(|(_, b)| b.is)
        .collect()
}

/// The targets of a bus that hold the clock
fn stretching<'c>(cx: &'c Ctx, buses: &BTreeSet<BusIdx>) -> Known<'c> {
    buses
        .iter()
        .flat_map(|i| &cx.i2c().buses[*i].nodes)
        .filter_map(|node| match node {
            Node::Device(part) => Some(*part),
            _ => None,
        })
        .filter_map(|part| {
            let i2c = cx.part_data().get(part)?.data.i2c.as_ref()?;
            Some((part, i2c.stretches.as_ref()?))
        })
        .filter(|(_, b)| b.is)
        .collect()
}

impl Check for I2c20 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The buses, one behind a translator counted with the one in front, that join a controller whose data says it
    /// does not wait for a target to a target whose data says it holds the clock
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for logical in &cx.i2c().same_bus_segments {
            let (masters, targets) = (impatient(cx, logical), stretching(cx, logical));
            if masters.is_empty() || targets.is_empty() {
                continue;
            }
            let bus = names(cx, logical);
            let who = designators(cx, targets.keys().copied());
            let master = designators(cx, masters.keys().copied());
            let mut f = cx
                .finding(&META)
                .parts(targets.keys().copied())
                .related_parts(masters.keys().copied())
                .related_nets(
                    logical
                        .iter()
                        .flat_map(|i| lines(&cx.i2c().buses[*i])),
                )
                .message(format!(
                    "{who} may hold the clock of {}, and {master} does not wait for it correctly: a transfer fails now and then",
                    bus
                ));
            let facts = targets
                .iter()
                .map(|(part, b)| (part, b, "holds the clock"))
                .chain(
                    masters
                        .iter()
                        .map(|(part, b)| (part, b, "does not wait for a held clock")),
                );
            for (part, behaviour, what) in facts {
                f = f.fact(
                    &cx.board().part(*part).designator,
                    what,
                    Provenance::Datasheet {
                        doc: behaviour.doc.clone(),
                    },
                );
            }
            out.push(
                f.fix("another controller or a software I2C that waits, a lower clock, or the device's interrupt line or UART in place of the wait")
                    .candidate()
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&I2c20));

#[cfg(test)]
mod tests {
    #[test]
    fn stretching_targets() {
        // Right: U3 on the same controller does not stretch, U5 stretches on a controller that waits
        let found = crate::testing::fingerprints(&super::I2c20, "i2c-20_clock_stretching");
        assert_eq!(found, ["I2C-20:part U2"], "{found:?}");
    }
}
