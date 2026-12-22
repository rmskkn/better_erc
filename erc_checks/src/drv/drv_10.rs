//! `DRV-10` Gate drive beyond VGS(max)

use super::drv_gate::{SAME_VOLTS, gate_drives, rated};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::Unit;

pub struct Drv10;

static META: CheckMeta = CheckMeta {
    id: "DRV-10",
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
    params: &[],
};

impl Check for Drv10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each MOSFET with its source on a rail or ground: the largest gate-source voltage of any known state, with
    /// the rails at their highest and a gate zener counted, against the rating in the part data
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        gate_drives(cx)
            .iter()
            .filter_map(|gate| {
                let peak = gate.vgs(cx)?.peak;
                let rated = rated(cx, gate.part, "vgs_max")?;
                let limit = rated.figure.max?;
                if peak <= limit + SAME_VOLTS {
                    return None;
                }
                let name = &cx.board().part(gate.part).designator;
                let reached = format_si(peak, Unit::Volt);
                let f = gate
                    .subjects(cx, cx.finding(&META))
                    .message(format!(
                        "{name} sees up to {reached} between gate and {} (gate set by {}), above its rating of ±{}",
                        cx.board().net(gate.source).name,
                        gate.driven_by(cx),
                        format_si(limit, Unit::Volt)
                    ))
                    .input(format!("{name}.vgs_peak"), reached);
                Some(
                    rated
                        .fact(f, &format!("{name} VGS(max)"), limit)
                        .fix("a zener from gate to source with a resistor in the gate drive, a divider in the gate drive, or a MOSFET with a higher gate rating")
                        .build(),
                )
            })
            .collect()
    }
}

inventory::submit!(Registered(&Drv10));

#[cfg(test)]
mod tests {
    #[test]
    fn gates_beyond_their_rating() {
        // Q1 a ±20 V PMOS on 24 V with its gate pulled to ground; Q7 an NMOS with its gate pulled to 24 V. Right: Q3
        // (a divider halves it), Q5 (a 12 V zener), Q2, Q4 and Q6, which pull the gates down
        let found = crate::testing::fingerprints(&super::Drv10, "drv-10_gate_rating");
        assert_eq!(
            found,
            ["DRV-10:net /GATE1|part Q1", "DRV-10:net /GATE7|part Q7"],
            "{found:?}"
        );
    }
}
