//! `BKF-5` Backfeed through LDOs

use super::bkf_4_reverse::{backfed, finding, stated};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_model::Provenance;
use std::collections::BTreeSet;

pub struct Bkf5;

static META: CheckMeta = CheckMeta {
    id: "BKF-5",
    category: "BKF",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::PowerStates,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

const FIX: &str = "an LDO that blocks reverse current, a Schottky diode in series with its output, or a switch that takes the other source off together with the input";

impl Check for Bkf5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The linear regulators whose input is off in a power state that has their output on, with something else on the
    /// input rail. One that blocks reverse current by its part data is left out; one without data is taken to have a
    /// body diode, and the finding is an estimate.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power_tree()
            .converters
            .iter()
            .filter(|c| c.kind == ConverterKind::Linear)
            .filter_map(|c| through(cx, c))
            .collect()
    }
}

fn through(cx: &Ctx, c: &Converter) -> Option<Finding> {
    let (input, output) = (c.power_input?, c.output?);
    let data = cx
        .part_data()
        .get(c.part)
        .and_then(|entry| entry.data.reverse_blocked.as_ref());
    let source = match data {
        Some(blocked) if blocked.is => return None,
        Some(passes) => stated(passes),
        None => Provenance::Assumed {
            rule: "the pass transistor of an LDO has a body diode".to_owned(),
        },
    };
    let fed = backfed(cx, c.part, input, output)?;
    let way = format!(
        "the pass transistor of {}",
        cx.board().part(c.part).designator
    );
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

inventory::submit!(Registered(&Bkf5));

#[cfg(test)]
mod tests {
    #[test]
    fn regulators_with_a_live_output() {
        // D1 and D2 hold the outputs of U1 (its data says that it passes current back) and U2 (no data) up while the
        // connector at their input is absent. Right: U3 (no other source), U4 (nothing but U4 behind the diode at its
        // input), U5 (a diode at its output)
        let found = crate::testing::fingerprints(&super::Bkf5, "bkf-5_ldo_live_output");
        assert_eq!(
            found,
            [
                "BKF-5:net +3V3_A|net +5V_A|part U1",
                "BKF-5:net +3V3_B|net +5V_B|part U2",
            ],
            "{found:?}"
        );
    }
}
