//! `DRV-1` MOSFET gate threshold vs driving level

use super::drv_gate::{GateDrive, SAME_VOLTS, gate_drives, rated};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::Unit;

pub struct Drv1;

static META: CheckMeta = CheckMeta {
    id: "DRV-1",
    category: "DRV",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "threshold_margin",
        default: 0.2,
        unit: "V",
        doc: "how far above the maximum VGS(th) the gate drive has to be, for the threshold's rise in the cold",
        choices: &[],
    }],
};

/// The gate-source voltage that is to turn a transistor on and its highest threshold, when the first does not reach
/// above the second by the margin. `None` for a gate that is never driven on, one with a state that is not known, and
/// a high-side transistor of `DRV-2`.
pub(super) fn too_low(cx: &Ctx, gate: &GateDrive) -> Option<(f64, f64)> {
    if !gate.complete || gate.starved_high_side(cx).is_some() {
        return None;
    }
    let on = gate.vgs(cx)?.on;
    let threshold = rated(cx, gate.part, "vgs_th")?.figure.max?;
    (on > SAME_VOLTS && on < threshold + cx.param(&META, "threshold_margin"))
        .then_some((on, threshold))
}

impl Check for Drv1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each MOSFET with its source on a rail or ground: the largest gate-source voltage its drivers, pulls and
    /// dividers give it, against the highest threshold in the part data
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        gate_drives(cx)
            .iter()
            .filter_map(|gate| {
                let (on, threshold) = too_low(cx, gate)?;
                let rated = rated(cx, gate.part, "vgs_th")?;
                let name = &cx.board().part(gate.part).designator;
                let drive = format_si(on, Unit::Volt);
                let f = gate
                    .subjects(cx, cx.finding(&META))
                    .message(format!(
                        "{name} gets {drive} between gate and source from {}, and its threshold is up to {}: it may not turn on",
                        gate.driven_by(cx),
                        format_si(threshold, Unit::Volt)
                    ))
                    .input(format!("{name}.vgs_on"), drive);
                Some(
                    rated
                        .fact(f, &format!("{name} VGS(th) max"), threshold)
                        .fix("a logic-level MOSFET specified at this drive, or a higher gate voltage")
                        .build(),
                )
            })
            .collect()
    }
}

inventory::submit!(Registered(&Drv1));

#[cfg(test)]
mod tests {
    #[test]
    fn drive_below_the_threshold() {
        // Q1 a 4 V threshold on a 3.3 V pin; Q5 a PMOS whose divider leaves it 0.88 V. Right: Q2 (logic level), Q3
        // (its gate pulled to 12 V, Q4 pulls it down), Q4, Q6 (drives Q5), Q7 (its gate on a connector)
        let found = crate::testing::fingerprints(&super::Drv1, "drv-1_gate_threshold");
        assert_eq!(
            found,
            ["DRV-1:net /GATE1|part Q1", "DRV-1:net /GATE5|part Q5"],
            "{found:?}"
        );
    }
}
