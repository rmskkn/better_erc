//! `PAS-23` Thick-film resistors in a high-voltage measuring divider

use super::pasres_grade::percent;
use super::pasres_net::{Network, Purpose, networks};
use super::pasres_volts::volts;
use crate::losses::{about, assumed};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::passive::{PassiveParam, Technology};
use erc_model::{PartId, Provenance, Unit};

pub struct Pas23;

static META: CheckMeta = CheckMeta {
    id: "PAS-23",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PassiveRoles,
        Need::PassiveTech,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "volts_min",
            default: 50.0,
            unit: "V",
            doc: "the lowest voltage of a divider that is judged",
            choices: &[],
        },
        Param {
            name: "thick_film_vcr",
            default: 25.0,
            unit: "ppm/V",
            doc: "the voltage coefficient of a thick film resistor for which no source states one",
            choices: &[],
        },
        Param {
            name: "error_max",
            default: 0.2,
            unit: "%",
            doc: "how much the voltage across the resistors may move the reading",
            choices: &[],
        },
    ],
};

/// A thick film resistor of the divider and what the voltage across it does to the reading
struct Pressed {
    part: PartId,
    volts: f64,
    /// ppm/V
    coefficient: f64,
    source: Provenance,
    /// Of the reading, a fraction
    error: f64,
}

impl Check for Pas23 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each divider in front of an ADC from a net of at least `volts_min`: the voltage across each thick film resistor
    /// times its voltage coefficient, summed over the upper leg, against `error_max`
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        networks(cx)
            .iter()
            .filter(|n| n.role == Purpose::AdcInput)
            .filter_map(|n| judge(cx, n))
            .collect()
    }
}

/// The highest voltage coefficient among the thick film order codes of a resistor; `None` without such a code
fn coefficient(cx: &Ctx, part: PartId) -> Option<(f64, Provenance)> {
    let passive = cx.passive_tech().get(part)?;
    let stated = passive.each(PassiveParam::Vcr);
    passive
        .each(PassiveParam::Technology)
        .into_iter()
        .zip(stated)
        .filter(|(made_of, _)| made_of.and_then(|s| s.technology()) == Some(Technology::ThickFilm))
        .map(|(_, stated)| {
            stated
                .and_then(|s| Some((s.value().number()?.abs(), s.fact.source.clone())))
                .unwrap_or_else(|| {
                    (
                        cx.param(&META, "thick_film_vcr"),
                        assumed(cx, &META, "thick_film_vcr"),
                    )
                })
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
}

fn judge(cx: &Ctx, network: &Network) -> Option<Finding> {
    let b = cx.board();
    let divider = network.divider.as_ref()?;
    let top = divider.top.end;
    let (across, source) = volts(cx, top)?;
    if across.abs() < cx.param(&META, "volts_min") {
        return None;
    }
    let upper: Vec<PartId> = divider.top.resistors().map(|r| r.part).collect();
    let pressed: Vec<Pressed> = divider
        .drops(across.abs())
        .into_iter()
        .filter(|load| upper.contains(&load.part))
        .filter_map(|load| {
            let (coefficient, source) = coefficient(cx, load.part)?;
            Some(Pressed {
                part: load.part,
                volts: load.volts,
                coefficient,
                source,
                error: network.effect(load.part) * coefficient * 1e-6 * load.volts,
            })
        })
        .collect();
    let error: f64 = pressed.iter().map(|p| p.error).sum();
    let max = cx.param(&META, "error_max");
    if error * 100.0 <= max {
        return None;
    }
    let most = pressed.iter().map(|p| p.volts).fold(0.0, f64::max);
    let worst = pressed.iter().map(|p| p.coefficient).fold(0.0, f64::max);
    let guessed = pressed.iter().any(|p| p.source.is_estimate());
    let net = &b.net(top).name;
    let (each, thick) = if pressed.len() > 1 {
        ("up to ", "are thick film resistors")
    } else {
        ("", "is a thick film resistor")
    };
    let mut f = cx
        .finding(&META)
        .parts(pressed.iter().map(|p| p.part))
        .related_parts([network.reader])
        .related_nets([top])
        .message(format!(
            "{} {thick} with {each}{} across in the divider from {net} ({}) to {}: at {}{worst} ppm/V the reading moves by {} % with the voltage, more than {max} %",
            designators(cx, pressed.iter().map(|p| p.part)),
            about(most, Unit::Volt),
            format_si(across, Unit::Volt),
            b.part(network.reader).designator,
            if guessed { "about " } else { "" },
            percent(error),
        ))
        .fact(
            format!("{net} voltage"),
            format_si(across, Unit::Volt),
            source,
        )
        .input("volts", across)
        .fact(
            "error_max",
            format!("{max} %"),
            cx.param_source(&META, "error_max"),
        );
    for p in &pressed {
        let name = format!("{} voltage coefficient", b.part(p.part).designator);
        f = f
            .fact(&name, format!("{} ppm/V", p.coefficient), p.source.clone())
            .input(name, p.coefficient);
    }
    if let Some(source) = &network.assumed {
        f = f.fact("use of the divider", "ADC input", source.clone());
    }
    Some(
        f.fix("thin film or high-voltage resistors with a stated voltage coefficient, or more resistors in series")
            .build(),
    )
}

inventory::submit!(Registered(&Pas23));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints_with, with_project};

    #[test]
    fn a_reading_that_moves_with_the_voltage() {
        // 400 V on /HV_BUS: R1 to R4 with 100 V each; -400 V on /HV_NEG: R10 to R13 the same. Right: R6, the same as one thin film resistor of 4 MΩ, and R8
        // in thick film from 24 V
        let name = "pas-23_high_voltage_divider";
        let found = fingerprints_with(&super::Pas23, name, &with_project(name));
        assert_eq!(
            found,
            [
                "PAS-23:part R10|part R11|part R12|part R13",
                "PAS-23:part R1|part R2|part R3|part R4"
            ],
            "{found:?}"
        );
    }
}
