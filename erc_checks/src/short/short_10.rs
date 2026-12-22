//! `SHORT-10` Power to ground through a TVS or zener that conducts at the net's voltage

use crate::component::fitted_sorted;
use crate::meta::*;
use crate::pin::pin_8_standoff::{
    BREAKDOWN_RATIO, ClampKind, inputs, judge, placed, rail_range, rating,
};
use crate::pin::power_path;
use crate::{Ctx, Finding};
use erc_analysis::feed::SourceKind;

pub struct Short10;

static META: CheckMeta = CheckMeta {
    id: "SHORT-10",
    category: "SHORT",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
    ],
    overlaps: &[],
    params: &[BREAKDOWN_RATIO],
};

impl Check for Short10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted zener or TVS from a rail to ground: its zener or standoff voltage against the rail's highest
    /// voltage. A TVS on a power input is `PIN-8`'s. A zener on a net no source feeds but through a resistor is a
    /// shunt regulator, which conducts by design.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let inputs = inputs(cx);
        let fed = cx.feeds().fed_by(
            &[
                SourceKind::Regulator,
                SourceKind::LoadSwitch,
                SourceKind::PowerOut,
                SourceKind::Connector,
                SourceKind::Battery,
            ],
            &power_path,
        );
        let mut out = Vec::new();
        for p in fitted_sorted(cx) {
            let (Some(rated), Some(at)) = (rating(cx, p), placed(cx, p)) else {
                continue;
            };
            let elsewhere = match rated.kind {
                ClampKind::Tvs => inputs.contains_key(&at.rail),
                ClampKind::Zener => !fed.contains_key(&at.rail),
            };
            if elsewhere {
                continue;
            }
            let Some(range) = rail_range(cx, at.rail) else {
                continue;
            };
            out.extend(judge(
                cx,
                &META,
                p,
                &rated,
                &at,
                &range,
                "a standoff or zener voltage at or above the rail's highest voltage, with a clamping voltage the parts on the rail survive",
            ));
        }
        out
    }
}

inventory::submit!(Registered(&Short10));

#[cfg(test)]
mod tests {
    #[test]
    fn clamps_that_conduct() {
        let found = crate::testing::fingerprints(&super::Short10, "short-10_clamped_rails");
        assert_eq!(
            found,
            [
                "SHORT-10:net +12V|part D1",
                "SHORT-10:net +12V|part D3",
                "SHORT-10:net -12V|part D7",
            ],
            "{found:?}"
        );
    }
}
