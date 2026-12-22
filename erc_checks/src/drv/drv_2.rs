//! `DRV-2` High-side MOSFETs driven incorrectly

use super::drv_gate::{GateDrive, SAME_VOLTS, gate_drives, rated};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::Unit;
use erc_model::class::Channel;

pub struct Drv2;

static META: CheckMeta = CheckMeta {
    id: "DRV-2",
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
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Drv2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// P-channel MOSFETs with their source on a rail that no state of the drivers turns off, and N-channel ones
    /// between a rail and a load whose gate never rises above the rail
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        gate_drives(cx)
            .iter()
            .filter_map(|gate| match gate.channel {
                Channel::P => never_off(cx, gate),
                Channel::N => follower(cx, gate),
            })
            .collect()
    }
}

/// A P-channel MOSFET that its drivers leave above its lowest threshold in every state. One that they hold at a
/// single level is not switched at all (an open drain without a pull-up, `IO-11`'s).
pub(super) fn never_off(cx: &Ctx, gate: &GateDrive) -> Option<Finding> {
    let vgs = gate.vgs(cx).filter(|_| gate.complete)?;
    let rated = rated(cx, gate.part, "vgs_th")?;
    let threshold = rated.figure.min?;
    if vgs.off <= threshold + SAME_VOLTS || vgs.off >= vgs.on - SAME_VOLTS {
        return None;
    }
    let b = cx.board();
    let name = &b.part(gate.part).designator;
    let left = format_si(vgs.off, Unit::Volt);
    let f = gate
        .subjects(cx, cx.finding(&META))
        .message(format!(
            "{name} never turns off: with its gate at its highest from {}, {left} remain between {} and the gate, and it conducts from {}",
            gate.driven_by(cx),
            b.net(gate.source).name,
            format_si(threshold, Unit::Volt)
        ))
        .input(format!("{name}.vgs_off"), left);
    Some(
        rated
            .fact(f, &format!("{name} VGS(th) min"), threshold)
            .fix("a small N-channel MOSFET or NPN transistor that pulls the gate down, and a pull-up from gate to source")
            .build(),
    )
}

/// An N-channel MOSFET on the high side without a gate voltage above its rail
fn follower(cx: &Ctx, gate: &GateDrive) -> Option<Finding> {
    let (highest, rail, rail_volts) = gate.starved_high_side(cx)?;
    let b = cx.board();
    let name = &b.part(gate.part).designator;
    let (highest, rail_volts) = (
        format_si(highest, Unit::Volt),
        format_si(rail_volts, Unit::Volt),
    );
    let mut f = gate
        .subjects(cx, cx.finding(&META))
        .message(format!(
            "{name} switches {} ({rail_volts}) on the high side, but {} drives its gate to {highest} at most: its source stays a threshold below the gate",
            b.net(rail).name,
            gate.driven_by(cx),
        ))
        .input(format!("{name}.gate"), highest)
        .input(format!("{name}.rail"), rail_volts);
    if let Some(rated) = rated(cx, gate.part, "vgs_th")
        && let Some(threshold) = rated.figure.max
    {
        f = rated.fact(f, &format!("{name} VGS(th) max"), threshold);
    }
    Some(
        f.fix("a P-channel MOSFET, or a gate driver with a bootstrap or charge pump")
            .build(),
    )
}

inventory::submit!(Registered(&Drv2));

#[cfg(test)]
mod tests {
    #[test]
    fn high_side_gates() {
        // Q1 a PMOS on 12 V and Q4 an NMOS on 12 V, both on a 3.3 V pin. Right: Q2 (level shifted by Q3), Q3, Q5 (a
        // PMOS on 3.3 V), Q6 (its gate pulled to 24 V)
        let found = crate::testing::fingerprints(&super::Drv2, "drv-2_high_side_gates");
        assert_eq!(
            found,
            ["DRV-2:net /GATE1|part Q1", "DRV-2:net /GATE4|part Q4"],
            "{found:?}"
        );
    }
}
