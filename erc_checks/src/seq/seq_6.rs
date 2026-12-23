//! `SEQ-6` Power switch turning hard on into a capacitive load

use super::gate_ramp::{PARAMS, Switch, switches};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct Seq6;

static META: CheckMeta = CheckMeta {
    id: "SEQ-6",
    category: "SEQ",
    severity: Severity::Warning,
    tier: Tier::Hard,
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
    params: PARAMS,
};

impl Check for Seq6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The P-channel MOSFETs between a supply that a converter on the board makes and a load, with no capacitor at
    /// the gate: those that charge the load faster than the supply follows, by more than its capacitors can give
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        switches(cx)
            .iter()
            .filter(|switch| !switch.is_slowed())
            .filter_map(|switch| judge(cx, switch))
            .collect()
    }
}

fn judge(cx: &Ctx, switch: &Switch) -> Option<Finding> {
    let inrush = switch.inrush(cx, &META)?;
    let f = cx.finding(&META).message(format!(
        "{} turns on with nothing to slow its gate: {}",
        cx.board().part(switch.fet.part).designator,
        switch.consequence(cx, &inrush),
    ));
    Some(
        switch
            .state_inrush(cx, &META, &inrush, f)
            .fix("a larger resistor to the gate with a capacitor from gate to drain, and a diode across the resistor for a fast turn-off; or a load switch with a set rise time")
            .build(),
    )
}

inventory::submit!(Registered(&Seq6));

#[cfg(test)]
mod tests {
    #[test]
    fn hard_turn_on() {
        // Q1 puts 100 µF on a rail with 47 µF; Q2 feeds a connector from one with 22 µF. Right or not judged: Q3 with
        // 1 µF behind it, Q4 with 100 kΩ to the gate, Q5 with a gate capacitor (SEQ-4), Q6 on a supply from a
        // connector
        let found = crate::testing::fingerprints(&super::Seq6, "seq-6_hard_turn_on");
        assert_eq!(
            found,
            ["SEQ-6:net /LOAD_1|part Q1", "SEQ-6:net /LOAD_2|part Q2"],
            "{found:?}"
        );
    }
}
