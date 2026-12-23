//! `BKF-4` Backfeed through MOSFETs in DC-DC converters

use super::bkf_4_reverse::{backfed, finding, stated};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_model::{NetId, PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Bkf4;

static META: CheckMeta = CheckMeta {
    id: "BKF-4",
    category: "BKF",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PowerStates,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

const FIX: &str = "an ideal diode or a Schottky diode in series with the output, a switch of two MOSFETs back to back, or a part that blocks reverse current";

impl Check for Bkf4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Three kinds of path from a rail that is on into one that is off, with something on the latter: the inductor and
    /// high-side switch of a buck converter, a load switch that passes current back by its part data, and the body
    /// diode of a MOSFET between two rails
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let converters = cx.power_tree().converters.iter();
        let mut out: Vec<Finding> = converters.filter_map(|c| through(cx, c)).collect();
        out.extend(
            switches(cx)
                .iter()
                .filter_map(|((on, off), parts)| through_switch(cx, *off, *on, parts)),
        );
        out
    }
}

fn through(cx: &Ctx, c: &Converter) -> Option<Finding> {
    let (input, output) = (c.power_input?, c.output?);
    let name = &cx.board().part(c.part).designator;
    let data = cx
        .part_data()
        .get(c.part)
        .and_then(|entry| entry.data.reverse_blocked.as_ref());
    let (way, source) = match (c.kind, data) {
        (_, Some(blocked)) if blocked.is => return None,
        (ConverterKind::Buck, data) => (
            format!("the inductor and the high-side switch of {name}"),
            data.map_or_else(
                || Provenance::Assumed {
                    rule: "the high-side switch of a buck converter has a body diode".to_owned(),
                },
                stated,
            ),
        ),
        (ConverterKind::LoadSwitch, Some(passes)) => (name.clone(), stated(passes)),
        _ => return None,
    };
    let fed = backfed(cx, c.part, input, output)?;
    let parts = BTreeSet::from([c.part]);
    Some(finding(
        cx,
        &META,
        &parts,
        &fed,
        (way.as_str(), source),
        FIX,
    ))
}

/// The MOSFETs between two rails, by the anode and the cathode net of their body diodes
fn switches(cx: &Ctx) -> BTreeMap<(NetId, NetId), BTreeSet<PartId>> {
    let mut out: BTreeMap<(NetId, NetId), BTreeSet<PartId>> = BTreeMap::new();
    for edge in &cx.conduction().edges {
        if edge.element == Element::BodyDiode
            && cx.power().is_rail(edge.a)
            && cx.power().is_rail(edge.b)
        {
            out.entry((edge.a, edge.b)).or_default().insert(edge.part);
        }
    }
    out
}

fn through_switch(cx: &Ctx, off: NetId, on: NetId, parts: &BTreeSet<PartId>) -> Option<Finding> {
    let fed = backfed(cx, *parts.first()?, off, on)?;
    let diode = if parts.len() == 1 {
        "the body diode"
    } else {
        "the body diodes"
    };
    let way = format!("{diode} of {}", designators(cx, parts.iter().copied()));
    let source = Provenance::Derived {
        rule: "the direction of the MOSFET".to_owned(),
    };
    Some(finding(cx, &META, parts, &fed, (way.as_str(), source), FIX))
}

inventory::submit!(Registered(&Bkf4));

#[cfg(test)]
mod tests {
    #[test]
    fn converters_and_switches_with_a_live_output() {
        // D1 holds the output of the buck U1 up while J1 is absent, D4 the output of the MOSFET Q1 while J3 is. Right:
        // U2 (only its own input behind the diode D2), U3 (a load switch that blocks reverse current)
        let found = crate::testing::fingerprints(&super::Bkf4, "bkf-4_live_output");
        assert_eq!(
            found,
            [
                "BKF-4:net +12V|net +5V|part U1",
                "BKF-4:net +3V3_IN|net +3V3_SW|part Q1",
            ],
            "{found:?}"
        );
    }
}
