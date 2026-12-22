//! `DRV-20` RDS(on) only specified at a gate voltage above the drive available

use super::drv_1::too_low;
use super::drv_gate::{GateDrive, SAME_VOLTS, gate_drives, rated};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_analysis::value::format_si;
use erc_model::{PartClass, Unit};

pub struct Drv20;

static META: CheckMeta = CheckMeta {
    id: "DRV-20",
    category: "DRV",
    severity: Severity::Warning,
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
    overlaps: &["DRV-1"],
    params: &[
        Param {
            name: "drive_tolerance",
            default: 0.1,
            unit: "",
            doc: "how far the drive may be below the gate voltage RDS(on) is specified at, as a fraction of it",
            choices: &[],
        },
        Param {
            name: "load_ohms",
            default: 100.0,
            unit: "Ω",
            doc: "a resistor from the drain to a rail or ground of at least this limits the current so far that RDS(on) does not matter",
            choices: &[],
        },
    ],
};

impl Check for Drv20 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each MOSFET that switches a load, with its source on a rail or ground: the largest gate-source voltage its
    /// drivers give it, against the lowest one its on-resistance is specified at. One whose drive does not clear the
    /// threshold is `DRV-1`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let tolerance = cx.param(&META, "drive_tolerance");
        gate_drives(cx)
            .iter()
            .filter_map(|gate| {
                if !gate.complete
                    || !switches_load(cx, gate)
                    || too_low(cx, gate).is_some()
                    || gate.starved_high_side(cx).is_some()
                {
                    return None;
                }
                let on = gate.vgs(cx)?.on;
                let rated = rated(cx, gate.part, "rds_on_vgs")?;
                let specified = rated.figure.min?;
                if on <= SAME_VOLTS || on >= specified * (1.0 - tolerance) {
                    return None;
                }
                let b = cx.board();
                let name = &b.part(gate.part).designator;
                let drive = format_si(on, Unit::Volt);
                let f = gate
                    .subjects(cx, cx.finding(&META))
                    .message(format!(
                        "{name} switches {} with {drive} between gate and source from {}, but its RDS(on) is specified from {} up",
                        b.net(gate.drain).name,
                        gate.driven_by(cx),
                        format_si(specified, Unit::Volt)
                    ))
                    .input(format!("{name}.vgs_on"), drive);
                Some(
                    rated
                        .fact(f, &format!("{name} lowest VGS of RDS(on)"), specified)
                        .fix("a MOSFET with RDS(on) specified at this drive, or a higher gate voltage")
                        .build(),
                )
            })
            .collect()
    }
}

/// Whether the drain carries a load current: it is a rail, or has a winding, a fuse, an IC's supply pin, a load a
/// connector's internals state, or a small resistor to a rail or ground on it
fn switches_load(cx: &Ctx, gate: &GateDrive) -> bool {
    let b = cx.board();
    let power = cx.power();
    let load_ohms = cx.param(&META, "load_ohms");
    power.is_rail(gate.drain)
        || cx.conduction().edges_at(gate.drain).any(|e| {
            matches!(e.element, Element::Resistor(Some(ohms)) if ohms < load_ohms)
                && power.is_power_net(e.far(gate.drain))
        })
        || net_pins(b, gate.drain).any(|p| {
            let part = b.pin(p).part;
            let class = cx.classes().get(part);
            cx.fitted(part)
                && (class.is_fuse()
                    || matches!(
                        class,
                        PartClass::Relay
                            | PartClass::Motor
                            | PartClass::Solenoid
                            | PartClass::Inductor
                            | PartClass::FerriteBead
                            | PartClass::Transformer
                    )
                    || (class.is_ic() && cx.pins().what(p) == Some(PinUse::Supply))
                    || b.internals.role(p).is_some_and(|r| r.inductive))
        })
}

inventory::submit!(Registered(&Drv20));

#[cfg(test)]
mod tests {
    #[test]
    fn on_resistance_not_specified() {
        // Q1 a relay on a MOSFET specified at 10 V, driven with 3.3 V; Q4 a 4.5 V PMOS that switches 3.3 V. Right: Q2
        // (specified at 1.5 V), Q3 (the part of Q1, on a 10 kΩ pull-up), Q5 (does not reach its threshold: DRV-1)
        let found = crate::testing::fingerprints(&super::Drv20, "drv-20_on_resistance");
        assert_eq!(
            found,
            ["DRV-20:net /GATE1|part Q1", "DRV-20:net /GATE4|part Q4"],
            "{found:?}"
        );
    }
}
