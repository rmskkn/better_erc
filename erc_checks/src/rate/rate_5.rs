//! `RATE-5` Heat in a MOSFET that carries a stated current

use super::rate_11_supply::part_number;
use crate::drv::drv_gate::{GateDrive, SAME_VOLTS, gate_drives};
use crate::losses::{
    Stated, about, assumed, datasheet, hottest_ambient, net_current, switched_current,
};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::value::format_si;
use erc_model::Unit;
use erc_model::part_data::{Figure, PartEntry};

pub struct Rate5;

static META: CheckMeta = CheckMeta {
    id: "RATE-5",
    category: "RATE",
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
        Need::Project("nets.current"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "ambient",
            default: 25.0,
            unit: "°C",
            doc: "the ambient temperature when the project file states none",
            choices: &[],
        },
        Param {
            name: "hot_ohms",
            default: 1.5,
            unit: "",
            doc: "the on-resistance of a MOSFET with a hot junction over the one at 25 °C",
            choices: &[],
        },
    ],
};

impl Check for Rate5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each MOSFET whose gate voltage is known and that carries a stated current while it is on: the junction
    /// temperature that the current gives in its on-resistance against the highest one the datasheet allows
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        gate_drives(cx)
            .iter()
            .filter(|gate| gate.complete)
            .filter_map(|gate| too_hot(cx, gate))
            .collect()
    }
}

/// The current through the channel: that of the supply it switches, or of the load it switches to ground
fn channel_current(cx: &Ctx, gate: &GateDrive) -> Option<Stated> {
    let power = cx.power();
    if power.switching_nodes.contains(&gate.drain) || power.switching_nodes.contains(&gate.source) {
        return None;
    }
    if power.is_ground(gate.source) {
        // Two MOSFETs on one load share its current in an unknown ratio, or take turns
        let shared = cx.conduction().edges_at(gate.drain).any(|e| {
            matches!(e.element, Element::Transistor { .. })
                && e.part != gate.part
                && power.is_ground(e.far(gate.drain))
        });
        if shared {
            return None;
        }
        return net_current(cx, gate.drain);
    }
    Some(switched_current(cx, gate.part)?.stated)
}

/// The on-resistance the datasheet guarantees at the highest gate voltage that the drive reaches, with that voltage
fn on_resistance(entry: &PartEntry, drive: f64) -> Option<(f64, f64, &Figure)> {
    let figures = &entry.data.figures;
    let lowest = figures.get("rds_on_vgs").and_then(|f| f.min);
    [
        ("rds_on", lowest),
        ("rds_on_4v5", Some(4.5)),
        ("rds_on_10v", Some(10.0)),
    ]
    .into_iter()
    .filter_map(|(key, at)| Some((at?, figures.get(key)?)))
    .filter(|(at, _)| *at <= drive + SAME_VOLTS)
    .filter_map(|(at, figure)| Some((figure.max?, at, figure)))
    .max_by(|a, b| a.1.total_cmp(&b.1))
}

fn too_hot(cx: &Ctx, gate: &GateDrive) -> Option<Finding> {
    let entry = cx.part_data().get(gate.part)?;
    let figures = &entry.data.figures;
    let (theta, junction) = (figures.get("theta_ja")?, figures.get("junction_max")?);
    let (theta_max, junction_max) = (theta.max?, junction.max?);
    let drive = gate.vgs(cx)?.on;
    let (ohms, at, figure) = on_resistance(entry, drive)?;
    let current = channel_current(cx, gate)?;
    let hot = cx.param(&META, "hot_ohms");
    let watts = current.amperes * current.amperes * ohms * hot;
    let (ambient, ambient_source) = hottest_ambient(cx)
        .unwrap_or_else(|| (cx.param(&META, "ambient"), assumed(cx, &META, "ambient")));
    let reached = ambient + watts * theta_max;
    if reached <= junction_max {
        return None;
    }
    let who = &cx.board().part(gate.part).designator;
    let resistance = format_si(ohms, Unit::Ohm);
    let finding = gate
        .subjects(cx, cx.finding(&META))
        .message(format!(
            "{who} ({}) carries the {} with {} at its gate: up to {resistance}, {hot} times that when hot, turn into {}, and at {ambient} °C ambient that puts its junction at about {reached:.0} °C, above the {junction_max} °C it may reach",
            part_number(cx, gate.part),
            current.describe(cx),
            about(drive, Unit::Volt),
            about(watts, Unit::Watt),
        ))
        .fact(
            format!(
                "{who} on-resistance from {} at the gate",
                format_si(at, Unit::Volt)
            ),
            resistance,
            datasheet(figure),
        )
        .fact("on-resistance when hot", hot, assumed(cx, &META, "hot_ohms"))
        .fact(
            format!("{who} thermal resistance"),
            format!("{theta_max} °C/W"),
            datasheet(theta),
        )
        .fact(
            format!("{who} highest junction temperature"),
            format!("{junction_max} °C"),
            datasheet(junction),
        )
        .fact("ambient", format!("{ambient} °C"), ambient_source)
        .input(format!("{who}.vgs_on"), about(drive, Unit::Volt))
        .input("rds_on", ohms)
        .input("hot_ohms", hot)
        .input("theta_ja", theta_max)
        .input("junction_max", junction_max)
        .input("ambient", ambient);
    Some(
        current
            .state(cx, finding)
            .fix("a MOSFET with less on-resistance at this gate drive, more gate drive, or a larger package with copper under it")
            .build(),
    )
}

inventory::submit!(Registered(&Rate5));

#[cfg(test)]
mod tests {
    use super::Rate5;
    use crate::testing::{fingerprints, fingerprints_with, with_project};

    const SCH: &str = "rate-5_mosfet_heat";

    #[test]
    fn junctions_above_their_limit() {
        // At 60 °C ambient: Q1 switches 3 A of a 5 V rail with 60 mΩ, Q3 4 A to ground with 48 mΩ on a 3.3 V gate.
        // Right or not judged: Q2 (as Q1, 1.5 A), Q4 (as Q3, 2 A), Q5 (no stated current), Q6 (no thermal data),
        // Q7 and Q8 (they share 4 A)
        let found = fingerprints(&Rate5, SCH);
        assert_eq!(
            found,
            ["RATE-5:net /GATE1|part Q1", "RATE-5:net /GATE3|part Q3"],
            "{found:?}"
        );
    }

    #[test]
    fn room_temperature_without_an_ambient() {
        let mut opts = with_project(SCH);
        opts.config.intent.ambient = None;
        let found = fingerprints_with(&Rate5, SCH, &opts);
        assert_eq!(found, ["RATE-5:net /GATE3|part Q3"], "{found:?}");
    }
}
