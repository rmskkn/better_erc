//! `SEQ-4` Soft start of a MOSFET switch: too fast for its supply, or too slow for the MOSFET

use super::gate_ramp::{PARAMS, Switch, switches, time};
use crate::losses::{about, datasheet, switched_current};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_model::{Provenance, Unit};

pub struct Seq4;

static META: CheckMeta = CheckMeta {
    id: "SEQ-4",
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

impl Check for Seq4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The P-channel MOSFETs between a supply that a converter on the board makes and a load, with a capacitor at the
    /// gate: those that still charge the load faster than the supply follows, then those with a capacitor to the
    /// load whose ramp under the stated current is more than the MOSFET stands in one pulse
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        switches(cx)
            .iter()
            .filter(|switch| switch.is_slowed())
            .filter_map(|switch| too_fast(cx, switch).or_else(|| too_slow(cx, switch)))
            .collect()
    }
}

fn too_fast(cx: &Ctx, switch: &Switch) -> Option<Finding> {
    let inrush = switch.inrush(cx, &META)?;
    let f = cx.finding(&META).message(format!(
        "the soft start of {} with {} is too fast for its load: {}",
        cx.board().part(switch.fet.part).designator,
        designators(cx, switch.gate_capacitors()),
        switch.consequence(cx, &inrush),
    ));
    Some(
        switch
            .state_inrush(cx, &META, &inrush, f)
            .fix("a larger resistor or capacitor at the gate")
            .build(),
    )
}

/// The heat of the ramp. A capacitor from gate to load makes the output rise at a steady rate, which the gate current
/// above the threshold sets: the least time is the one at the lowest threshold. The load is taken as a resistor that
/// draws the stated current at the full voltage. One that takes a constant current heats the MOSFET three times as
/// much, one that starts after the ramp not at all.
fn too_slow(cx: &Ctx, switch: &Switch) -> Option<Finding> {
    let b = cx.board();
    let entry = cx.part_data().get(switch.fet.part)?;
    let stands = entry.data.pulse_power.as_ref()?;
    let threshold = entry.data.figures.get("vgs_th")?;
    let least = threshold.min.or(threshold.typ)?;
    let farads = switch.to_load.farads;
    let drive = switch.volts - least;
    if farads <= 0.0 || drive <= 0.0 {
        return None;
    }
    let seconds = farads * switch.volts * switch.ohms / drive;
    let limit = stands.at(seconds)?;
    let current = switched_current(cx, switch.fet.part)?.stated;
    let charging = switch.load.farads * switch.volts * switch.volts / (2.0 * seconds);
    let watts = switch.volts * current.amperes / 6.0 + charging;
    if watts <= limit {
        return None;
    }
    let who = &b.part(switch.fet.part).designator;
    let shown = |w: f64| about(w, Unit::Watt);
    let f = cx.finding(&META).message(format!(
        "the soft start of {who} with {} takes {} or more: with the {} it turns {} into heat on average, and {who} stands {} for that long",
        designators(cx, switch.gate_capacitors()),
        time(seconds),
        current.describe(cx),
        shown(watts),
        shown(limit),
    ));
    let f = current.state(cx, switch.state(cx, f));
    Some(
        f.fact(
            format!("{who} single pulse of {}", time(seconds)),
            shown(limit),
            Provenance::Datasheet {
                doc: stands.doc.clone(),
            },
        )
        .fact(
            format!("{who} lowest gate threshold"),
            about(least, Unit::Volt),
            datasheet(threshold),
        )
        .fact(
            "load during the ramp",
            "a resistor",
            Provenance::Assumed {
                rule: "SEQ-4: the load draws current from the start of the ramp".to_owned(),
            },
        )
        .input("gate threshold", least)
        .input("pulse power", format!("{limit:.3}"))
        .fix("a smaller resistor or capacitor at the gate, as fast as the supply allows, or a larger MOSFET")
        .build(),
    )
}

inventory::submit!(Registered(&Seq4));

#[cfg(test)]
mod tests {
    #[test]
    fn soft_starts() {
        // Q1 with 1 nF at the gate puts 100 µF on a rail with 47 µF; Q2 takes 230 ms or more to switch 12 V at 3 A.
        // Right or not judged: Q3 (100 nF and 10 kΩ), Q4 (as Q2, for 100 mA), Q5 (as Q2, no stated current), Q6
        // without a capacitor (SEQ-6)
        let found = crate::testing::fingerprints(&super::Seq4, "seq-4_soft_start");
        assert_eq!(
            found,
            ["SEQ-4:net /LOAD_1|part Q1", "SEQ-4:net /LOAD_2|part Q2"],
            "{found:?}"
        );
    }
}
