//! `RATE-21` Linear regulator dissipation vs its package

use super::rate_11_supply::part_number;
use crate::losses::{about, assumed, datasheet, hottest_ambient, output_current};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_analysis::value::format_si;
use erc_model::Unit;

pub struct Rate21;

static META: CheckMeta = CheckMeta {
    id: "RATE-21",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PartDb,
        Need::Project("nets.current"),
    ],
    overlaps: &["RATE-6"],
    params: &[Param {
        name: "ambient",
        default: 25.0,
        unit: "°C",
        doc: "the ambient temperature when the project file states none",
        choices: &[],
    }],
};

impl Check for Rate21 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The linear regulators with a thermal resistance in the part data and a stated output current: the junction
    /// temperature at the highest input against the highest one the datasheet allows
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power_tree()
            .converters
            .iter()
            .filter(|c| c.kind == ConverterKind::Linear)
            .filter_map(|c| too_hot(cx, c))
            .collect()
    }
}

fn too_hot(cx: &Ctx, c: &Converter) -> Option<Finding> {
    let (input, output) = (c.power_input?, c.output?);
    let figures = &cx.part_data().get(c.part)?.data.figures;
    let (theta, junction) = (figures.get("theta_ja")?, figures.get("junction_max")?);
    let (theta_max, junction_max) = (theta.max?, junction.max?);
    let load = output_current(cx, c.part, output)?;
    let tree = cx.power_tree();
    let (from, made) = (tree.voltage(input)?, tree.voltage(output)?);
    let (volts_in, volts_out) = (from.value.0.max, made.value.0.nominal);
    if volts_out <= 0.0 || volts_in <= volts_out {
        return None;
    }
    let (ambient, ambient_source) = hottest_ambient(cx)
        .unwrap_or_else(|| (cx.param(&META, "ambient"), assumed(cx, &META, "ambient")));
    let watts = (volts_in - volts_out) * load.amperes;
    let reached = ambient + watts * theta_max;
    if reached <= junction_max {
        return None;
    }
    let b = cx.board();
    let who = &b.part(c.part).designator;
    let (in_name, out_name) = (&b.net(input).name, &b.net(output).name);
    let volts = |v: f64| format_si(v, Unit::Volt);
    let finding = cx
        .finding(&META)
        .part(c.part)
        .nets([input, output])
        .message(format!(
            "{who} ({}) burns {} between {in_name} ({}) and {out_name} ({}) at the {}: at {ambient} °C ambient that puts its junction at about {reached:.0} °C, above the {junction_max} °C it may reach",
            part_number(cx, c.part),
            about(watts, Unit::Watt),
            volts(volts_in),
            volts(volts_out),
            load.describe(cx),
        ))
        .fact(
            format!("{in_name} highest voltage"),
            volts(volts_in),
            from.source.clone(),
        )
        .fact(
            format!("{out_name} voltage"),
            volts(volts_out),
            made.source.clone(),
        )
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
        .input("input.max", volts_in)
        .input("output", volts_out)
        .input("theta_ja", theta_max)
        .input("junction_max", junction_max)
        .input("ambient", ambient);
    Some(
        load.state(cx, finding)
            .fix("a package with a thermal pad and copper under it, a lower input voltage from a switching converter in front, or a switching regulator")
            .build(),
    )
}

inventory::submit!(Registered(&Rate21));

#[cfg(test)]
mod tests {
    use super::Rate21;
    use crate::testing::{fingerprints_with, with_project};

    const SCH: &str = "rate-21_regulator_heat";

    #[test]
    fn junctions_above_their_limit() {
        // At 60 °C ambient: U1 1.02 W in a SOT-25, U3 0.96 W in a SOT-89, U5 0.77 W in a SOT-25. Right or not judged: U2
        // 0.26 W, U4 as much as U5 almost, in an SO-8, U6 with no stated current, U7 with no thermal resistance
        let found = fingerprints_with(&Rate21, SCH, &with_project(SCH));
        assert_eq!(
            found,
            [
                "RATE-21:net +1V8_C|net +5V|part U3",
                "RATE-21:net +3V3_A|net +5V|part U1",
                "RATE-21:net +3V3_E|net +5V|part U5",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn room_temperature_without_an_ambient() {
        let mut opts = with_project(SCH);
        opts.config.intent.ambient = None;
        let found = fingerprints_with(&Rate21, SCH, &opts);
        assert_eq!(
            found,
            [
                "RATE-21:net +3V3_A|net +5V|part U1",
                "RATE-21:net +3V3_E|net +5V|part U5",
            ],
            "{found:?}"
        );
    }
}
