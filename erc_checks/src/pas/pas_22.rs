//! `PAS-22` Precision resistor whose drift over temperature and life exceeds its role's budget

use super::pas_40;
use super::pasres_grade::{Budget, Grade, Sourced, ambient, budget, grades, percent};
use super::pasres_net::{Network, Purpose, networks};
use crate::losses::assumed;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::calc::drift;
use erc_model::{PartId, Provenance};

pub struct Pas22;

static META: CheckMeta = CheckMeta {
    id: "PAS-22",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PassiveRoles,
        Need::PassiveTech,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "passive_share",
            default: 25.0,
            unit: "%",
            doc: "the share of its own error that the resistors around a part may add",
            choices: &[],
        },
        Param {
            name: "temperature_swing",
            default: 30.0,
            unit: "K",
            doc: "how far the board goes from 25 °C when the project states no ambient temperatures",
            choices: &[],
        },
        Param {
            name: "thick_film_tcr",
            default: 100.0,
            unit: "ppm/K",
            doc: "the temperature coefficient of a thick film resistor for which no source states one",
            choices: &[],
        },
        Param {
            name: "tolerance_max",
            default: 1.0,
            unit: "%",
            doc: "a divider or gain network with a wider tolerance than this is left to BOM-16",
            choices: &[],
        },
    ],
};

/// A resistor with the order code that drifts most, and that drift as a fraction
struct Drifting {
    part: PartId,
    grade: Grade,
    drift: f64,
}

/// The temperatures the drift is over
struct Climate {
    range: (f64, f64),
    source: Provenance,
}

/// What the drift is compared with
enum Limit {
    /// A share of the served part's own error
    Budget(Budget),
    /// What the tolerances of the resistors alone may move the result by, a fraction
    Tolerance(f64),
}

impl Limit {
    fn allowed(&self) -> f64 {
        match self {
            Limit::Budget(b) => b.allowed,
            Limit::Tolerance(t) => *t,
        }
    }
}

impl Check for Pas22 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Two cases. A resistor alone at a pin that drives a known current into it: its drift against `passive_share` of
    /// the spread of that current. And a divider or gain network whose resistors differ in technology or temperature
    /// coefficient, so that they do not drift together: the drift of the ratio against the same share of the served
    /// part's error, or against the resistors' own tolerance when that error is not known. Networks that `BOM-16` or
    /// `PAS-40` reports are left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let (range, source) = ambient(cx, &META, "temperature_swing");
        let climate = Climate { range, source };
        networks(cx)
            .iter()
            .filter_map(|n| match n.role {
                Purpose::Setting => alone(cx, n, &climate),
                Purpose::Shunt => None,
                _ => ratio(cx, n, &climate),
            })
            .collect()
    }
}

/// The resistors of a network with their grades; `None` when the coefficient of one is not known
fn drifting(cx: &Ctx, network: &Network, kelvin: f64) -> Option<Vec<(PartId, Vec<Grade>)>> {
    let thick_film: Sourced = (
        cx.param(&META, "thick_film_tcr"),
        assumed(cx, &META, "thick_film_tcr"),
    );
    network
        .resistors
        .iter()
        .map(|part| {
            let grades = grades(cx, *part, Some(&thick_film));
            let known = !grades.is_empty() && grades.iter().all(|g| moved(g, kelvin).is_some());
            known.then_some((*part, grades))
        })
        .collect()
}

/// The drift of one order code, a fraction
fn moved(grade: &Grade, kelvin: f64) -> Option<f64> {
    let life = grade.life.as_ref().map_or(0.0, |(pct, _)| pct / 100.0);
    Some(drift::drift(grade.tcr.as_ref()?.0, kelvin, life))
}

/// The order code of each resistor that drifts most
fn worst(found: Vec<(PartId, Vec<Grade>)>, kelvin: f64) -> Vec<Drifting> {
    found
        .into_iter()
        .filter_map(|(part, grades)| {
            grades
                .into_iter()
                .filter_map(|grade| {
                    let drift = moved(&grade, kelvin)?;
                    Some(Drifting { part, grade, drift })
                })
                .max_by(|a, b| a.drift.total_cmp(&b.drift))
        })
        .collect()
}

/// A resistor alone at a setting pin: nothing drifts with it
fn alone(cx: &Ctx, network: &Network, climate: &Climate) -> Option<Finding> {
    let budget = budget(cx, network, cx.param(&META, "passive_share") / 100.0)?;
    let kelvin = drift::swing(climate.range);
    let parts = worst(drifting(cx, network, kelvin)?, kelvin);
    let total: f64 = parts.iter().map(|d| d.drift).sum();
    if total <= budget.allowed {
        return None;
    }
    Some(finding(
        cx,
        network,
        climate,
        &parts,
        total,
        &Limit::Budget(budget),
    ))
}

/// A divider or gain network whose resistors do not drift together
fn ratio(cx: &Ctx, network: &Network, climate: &Climate) -> Option<Finding> {
    let kelvin = drift::swing(climate.range);
    let found = drifting(cx, network, kelvin)?;
    if alike(found.iter().flat_map(|(_, grades)| grades)) {
        return None;
    }
    let tolerance = tolerance(network, &found);
    let share = cx.param(&META, "passive_share") / 100.0;
    let limit = match budget(cx, network, share) {
        Some(budget) => Limit::Budget(budget),
        None => Limit::Tolerance(tolerance?),
    };
    let wide = found
        .iter()
        .flat_map(|(_, grades)| grades)
        .filter_map(|g| g.tolerance.as_ref())
        .any(|(pct, _)| *pct > cx.param(&META, "tolerance_max"));
    if wide || pas_40::judge(cx, network).is_some() {
        return None;
    }
    let parts = worst(found, kelvin);
    let total: f64 = parts.iter().map(|d| network.effect(d.part) * d.drift).sum();
    (total > limit.allowed()).then(|| finding(cx, network, climate, &parts, total, &limit))
}

/// Whether all resistors are of one technology with one temperature coefficient, and so drift about alike. An assumed
/// coefficient tells no difference.
fn alike<'g>(grades: impl Iterator<Item = &'g Grade> + Clone) -> bool {
    let technology = |g: &Grade| g.technology.as_ref().map(|(t, _)| *t);
    let stated = |g: &Grade| {
        g.tcr
            .as_ref()
            .filter(|(_, source)| !source.is_estimate())
            .map(|(ppm, _)| *ppm)
    };
    let mut kinds = grades.clone().map(technology);
    let mut coefficients = grades.filter_map(stated);
    let kind = kinds.next().flatten();
    let first = coefficients.next();
    kind.is_some()
        && kinds.all(|k| k == kind)
        && coefficients.all(|c| first.is_some_and(|f| (f - c).abs() < 1e-6))
}

/// What the tolerances of the resistors move the result by at most, a fraction; `None` when one is not known
fn tolerance(network: &Network, found: &[(PartId, Vec<Grade>)]) -> Option<f64> {
    found
        .iter()
        .map(|(part, grades)| {
            let widest = grades
                .iter()
                .map(|g| Some(g.tolerance.as_ref()?.0))
                .collect::<Option<Vec<f64>>>()?
                .into_iter()
                .fold(0.0, f64::max);
            Some(network.effect(*part) * widest / 100.0)
        })
        .sum()
}

fn finding(
    cx: &Ctx,
    network: &Network,
    climate: &Climate,
    parts: &[Drifting],
    total: f64,
    limit: &Limit,
) -> Finding {
    let b = cx.board();
    let names: Vec<String> = parts
        .iter()
        .map(|d| format!("{} ({})", b.part(d.part).designator, d.grade.describe()))
        .collect();
    let reader = &b.part(network.reader).designator;
    let (from, to) = climate.range;
    let purpose = network.role.name(false);
    let what = match network.role {
        Purpose::Setting => format!("{} is the {purpose} of {reader}: it", names.join(", ")),
        role => format!(
            "{} make the {purpose} of {reader} and do not drift alike: the {}",
            and_list(&names),
            role.result()
        ),
    };
    let life = parts.iter().any(|d| d.grade.life.is_some());
    let over = if life { " and over life" } else { "" };
    let bound = match limit {
        Limit::Budget(budget) => format!(
            "the {} % that the ±{} % of the {} of {reader} leaves the resistors",
            percent(budget.allowed),
            percent(budget.own),
            budget.what
        ),
        Limit::Tolerance(t) => format!("the ±{} % that their tolerances give", percent(*t)),
    };
    let mut f = cx
        .finding(&META)
        .parts(parts.iter().map(|d| d.part))
        .related_parts([network.reader])
        .related_pins(network.pins.iter().copied())
        .message(format!(
            "{what} moves by up to {} % between {from} and {to} °C{over}, more than {bound}",
            percent(total)
        ))
        .fact(
            "ambient",
            format!("{from} to {to} °C"),
            climate.source.clone(),
        )
        .input("ambient", format!("{from}..{to}"));
    for d in parts {
        let name = &b.part(d.part).designator;
        for (what, figure, unit) in [
            ("temperature coefficient", &d.grade.tcr, "ppm/K"),
            ("change over life", &d.grade.life, "%"),
        ] {
            if let Some((value, source)) = figure {
                let name = format!("{name} {what}");
                f = f
                    .fact(&name, format!("±{value} {unit}"), source.clone())
                    .input(name, value);
            }
        }
    }
    if let Limit::Budget(budget) = limit {
        let (name, value, source) = budget.fact();
        f = f.input(&name, &value).fact(name, value, source).fact(
            "passive_share",
            format!("{} %", cx.param(&META, "passive_share")),
            cx.param_source(&META, "passive_share"),
        );
    }
    if let Some(source) = &network.assumed {
        f = f.fact("use of the resistors", purpose, source.clone());
    }
    f.fix(match network.role {
        Purpose::Setting => "a thin film or foil resistor with a low temperature coefficient",
        _ => "resistors of one series, or a matched network",
    })
    .build()
}

inventory::submit!(Registered(&Pas22));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints_with, with_project};

    #[test]
    fn drift_against_the_served_part() {
        // From -20 to 85 °C: R1, a thick film resistor at the SET pin of U1, whose current is within ±2 %; R3 (thin
        // film) above R4 (thick film) on a feedback pin; R9 and R10, the same in front of an ADC, against their own
        // tolerance. Right: R2 in thin film at a SET pin, R5 and R6 of one series, R7 and R8 whose drift the low
        // output voltage hides
        let name = "pas-22_resistor_drift";
        let found = fingerprints_with(&super::Pas22, name, &with_project(name));
        assert_eq!(
            found,
            [
                "PAS-22:part R1",
                "PAS-22:part R10|part R9",
                "PAS-22:part R3|part R4"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn room_temperature_without_an_ambient() {
        // 30 K move R1 by 0.3 %, within the 0.5 % that the SET current leaves it
        let mut opts = with_project("pas-22_resistor_drift");
        opts.config.intent.ambient = None;
        let found = fingerprints_with(&super::Pas22, "pas-22_resistor_drift", &opts);
        assert!(!found.contains(&"PAS-22:part R1".to_owned()), "{found:?}");
    }
}
