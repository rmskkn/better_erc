//! `PIN-13` Reverse protection by a series diode on an input over about 1 A

use super::power_input::power_inputs;
use crate::component::SAME_REL;
use crate::losses::{about, datasheet, series_current};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::feed::LinkKind;
use erc_model::{PartId, Unit};
use std::collections::BTreeMap;

pub struct Pin13;

static META: CheckMeta = CheckMeta {
    id: "PIN-13",
    category: "PIN",
    severity: Severity::Suggestion,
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
        Need::Project("nets.current"),
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_current",
        default: 1.0,
        unit: "A",
        doc: "the current above which a series diode is worth replacing by a transistor",
        choices: &[],
    }],
};

impl Check for Pin13 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The diodes on the way from a power input into the board, with a stated current above the limit through them
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        // Each diode with the connector or battery whose supply it carries
        let mut diodes: BTreeMap<PartId, PartId> = BTreeMap::new();
        for input in power_inputs(cx) {
            for part in input.reached.values().flatten() {
                diodes.entry(*part).or_insert(input.port.part);
            }
        }
        diodes.retain(|part, _| {
            let mut links = cx.feeds().links.iter();
            links.any(|l| l.part == *part && l.kind == LinkKind::Diode)
        });
        diodes
            .into_iter()
            .filter_map(|(diode, input)| wasteful(cx, diode, input))
            .collect()
    }
}

fn wasteful(cx: &Ctx, diode: PartId, input: PartId) -> Option<Finding> {
    let current = series_current(cx, diode)?;
    let stated = &current.stated;
    let limit = cx.param(&META, "max_current");
    if stated.amperes <= limit * (1.0 + SAME_REL) {
        return None;
    }
    let b = cx.board();
    let who = &b.part(diode).designator;
    let mut message = format!(
        "{who} is in series with the supply from {} and carries the {}",
        b.part(input).designator,
        stated.describe(cx)
    );
    let mut f = cx
        .finding(&META)
        .part(diode)
        .nets([current.from, current.to])
        .related_parts([input])
        .fact(
            "largest current for a diode",
            about(limit, Unit::Ampere),
            cx.param_source(&META, "max_current"),
        )
        .input("max_current", limit);
    let figure = cx
        .part_data()
        .get(diode)
        .and_then(|entry| entry.data.figures.get("forward_voltage"));
    if let Some(figure) = figure
        && let Some(volts) = figure.typ.or(figure.max).or(figure.min)
    {
        message += &format!(
            ": at a forward voltage of {} it burns about {}, and the board gets that much less voltage",
            about(volts, Unit::Volt),
            about(volts * stated.amperes, Unit::Watt)
        );
        f = f
            .fact(
                format!("{who} forward voltage"),
                about(volts, Unit::Volt),
                datasheet(figure),
            )
            .input("forward_voltage", volts);
    } else {
        message +=
            ": its forward voltage is lost as heat and as headroom of the regulators behind it";
    }
    Some(
        stated
            .state(cx, f.message(message))
            .fix("a P-channel MOSFET with its gate pulled to ground and clamped, or an ideal-diode controller with an N-channel MOSFET")
            .build(),
    )
}

inventory::submit!(Registered(&Pin13));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints_with, with_project};

    #[test]
    fn diodes_at_high_current() {
        // D1 at 2 A; D3 at 1.5 A stated for the connector's side, no forward voltage known. Right or not judged: D2 at
        // 0.5 A, D4 with no stated current, the MOSFET Q1 at 2 A, and D5, the rectifier of a boost converter
        let name = "pin-13_series_diode";
        let found = fingerprints_with(&super::Pin13, name, &with_project(name));
        assert_eq!(
            found,
            [
                "PIN-13:net +12V_A|net +VSYS_A|part D1",
                "PIN-13:net +12V_C|net +VSYS_C|part D3",
            ],
            "{found:?}"
        );
    }
}
