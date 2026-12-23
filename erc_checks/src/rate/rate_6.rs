//! `RATE-6` Load of a linear regulator above its rated output current

use super::rate_11_supply::part_number;
use crate::component::SAME_REL;
use crate::losses::{datasheet, output_current};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_analysis::value::format_si;
use erc_model::Unit;

pub struct Rate6;

static META: CheckMeta = CheckMeta {
    id: "RATE-6",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::PinRoles,
        Need::PartDb,
        Need::Project("nets.current"),
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Rate6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each linear regulator with a rated output current in the part data: the current the project states for its
    /// output rail against that rating
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power_tree()
            .converters
            .iter()
            .filter(|c| c.kind == ConverterKind::Linear)
            .filter_map(|c| overloaded(cx, c))
            .collect()
    }
}

fn overloaded(cx: &Ctx, c: &Converter) -> Option<Finding> {
    let output = c.output?;
    let figure = cx.part_data().get(c.part)?.data.figures.get("iout_max")?;
    let rated = figure.max?;
    let load = output_current(cx, c.part, output)?;
    if load.amperes <= rated * (1.0 + SAME_REL) {
        return None;
    }
    let b = cx.board();
    let who = &b.part(c.part).designator;
    let limit = format_si(rated, Unit::Ampere);
    let finding = cx
        .finding(&META)
        .part(c.part)
        .net(output)
        .message(format!(
            "{who} ({}) is rated for {limit} at its output {} and feeds the {}: beyond its rating it limits the current and the rail sags",
            part_number(cx, c.part),
            b.net(output).name,
            load.describe(cx),
        ))
        .fact(
            format!("{who} rated output current"),
            &limit,
            datasheet(figure),
        )
        .input("iout_max", rated);
    Some(
        load.state(cx, finding)
            .fix("a regulator with a higher rated current, a switching regulator, or the loads split over two rails")
            .build(),
    )
}

inventory::submit!(Registered(&Rate6));

#[cfg(test)]
mod tests {
    use super::Rate6;

    #[test]
    fn regulators_above_their_rating() {
        // U1 a 300 mA part at 450 mA; U3 a 600 mA part whose load behind a bead takes 800 mA. Right or not judged: U2
        // (300 mA at its rating), U4 (no stated current), U5 (no part data)
        let found = crate::testing::fingerprints(&Rate6, "rate-6_regulator_current");
        assert_eq!(
            found,
            ["RATE-6:net +3V3_A|part U1", "RATE-6:net +3V3_C|part U3"],
            "{found:?}"
        );
    }
}
