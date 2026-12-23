//! `PAS-40` One precision circuit mixing precision and general-grade passives

use super::pasres_grade::{Budget, Grade, budget, grades, percent, widest};
use super::pasres_net::{Network, Purpose, networks};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_model::{PartId, Provenance, Subject};

pub struct Pas40;

static META: CheckMeta = CheckMeta {
    id: "PAS-40",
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
    overlaps: &["BOM-19"],
    params: &[
        Param {
            name: "grade_ratio",
            default: 3.0,
            unit: "",
            doc: "how many times wider than the tightest a tolerance in one network is a lower grade",
            choices: &[],
        },
        Param {
            name: "tolerance_max",
            default: 1.0,
            unit: "%",
            doc: "a network with a wider tolerance than this is left to BOM-16",
            choices: &[],
        },
        Param {
            name: "passive_share",
            default: 25.0,
            unit: "%",
            doc: "the share of its own error that the resistors around a part may add",
            choices: &[],
        },
    ],
};

/// A resistor with its worst order code and the tolerance of that
struct Graded {
    part: PartId,
    grade: Grade,
    tolerance: f64,
}

/// A network of two grades whose accuracy the lower one takes
pub(super) struct Mixed {
    weak: Vec<Graded>,
    precise: Vec<Graded>,
    /// What the weak ones alone move the result by, a fraction
    error: f64,
    budget: Option<Budget>,
}

impl Check for Pas40 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each feedback, reference and ADC input divider and each gain network with known tolerances of two grades: the
    /// resistors of the lower grade, when their tolerance alone moves the result by more than `passive_share` of the
    /// served part's own error. With that error not known, the precise resistors show that the circuit needs them.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        networks(cx)
            .iter()
            .filter_map(|n| Some(finding(cx, n, &judge(cx, n)?)))
            .collect()
    }
}

/// The two grades in a network; `None` for one of a single grade, one whose tolerances are not all known, and one that
/// does not need the higher grade
pub(super) fn judge(cx: &Ctx, network: &Network) -> Option<Mixed> {
    if matches!(network.role, Purpose::Shunt | Purpose::Setting) {
        return None;
    }
    let all: Vec<Graded> = network
        .resistors
        .iter()
        .map(|part| {
            let (grade, tolerance) = widest(grades(cx, *part, None))?;
            Some(Graded {
                part: *part,
                grade,
                tolerance,
            })
        })
        .collect::<Option<_>>()?;
    let top = all.iter().map(|g| g.tolerance).fold(0.0, f64::max);
    if top > cx.param(&META, "tolerance_max") {
        return None;
    }
    let ratio = cx.param(&META, "grade_ratio").max(1.0);
    let (precise, weak): (Vec<Graded>, Vec<Graded>) =
        all.into_iter().partition(|g| g.tolerance * ratio < top);
    if precise.is_empty() {
        return None;
    }
    let moved_by = |list: &[Graded]| -> f64 {
        list.iter()
            .map(|g| network.effect(g.part) * g.tolerance / 100.0)
            .sum()
    };
    let error = moved_by(&weak);
    let budget = budget(cx, network, cx.param(&META, "passive_share") / 100.0);
    // Without a known error of the part, what the precise resistors leave is the measure: a trim resistor of 1 % in a
    // leg of 0.1 % costs nothing
    let allowed = budget
        .as_ref()
        .map_or_else(|| moved_by(&precise), |b| b.allowed);
    if error <= allowed {
        return None;
    }
    Some(Mixed {
        weak,
        precise,
        error,
        budget,
    })
}

fn finding(cx: &Ctx, network: &Network, mixed: &Mixed) -> Finding {
    let b = cx.board();
    let described = |list: &[Graded]| {
        let names: Vec<String> = list
            .iter()
            .map(|g| format!("{} ({})", b.part(g.part).designator, g.grade.describe()))
            .collect();
        and_list(&names)
    };
    let reader = &b.part(network.reader).designator;
    let result = network.role.result();
    let siblings = designators(cx, mixed.precise.iter().map(|g| g.part));
    let (verb, alone) = if mixed.weak.len() > 1 {
        ("are", "together they move")
    } else {
        ("is", "alone it moves")
    };
    let cost = match &mixed.budget {
        Some(budget) => format!(
            "more than the {} % that the ±{} % of the {} of {reader} leaves the resistors",
            percent(budget.allowed),
            percent(budget.own),
            budget.what
        ),
        None => format!("and the accuracy of {siblings} is lost"),
    };
    let mut f = cx
        .finding(&META)
        .parts(mixed.weak.iter().map(|g| g.part))
        .related_parts(mixed.precise.iter().map(|g| g.part))
        .related_parts([network.reader])
        .message(format!(
            "{} {verb} of a lower grade than {} in the {} of {reader}: {alone} the {result} by up to {} %, {cost}",
            described(&mixed.weak),
            described(&mixed.precise),
            network.role.name(false),
            percent(mixed.error),
        ));
    for g in mixed.weak.iter().chain(&mixed.precise) {
        if let Some((pct, source)) = &g.grade.tolerance {
            let name = format!("{} tolerance", b.part(g.part).designator);
            f = f
                .fact(&name, format!("±{pct} %"), source.clone())
                .input(name, pct);
        }
    }
    f = match &mixed.budget {
        Some(budget) => {
            let (name, value, source) = budget.fact();
            f.input(&name, &value).fact(name, value, source).fact(
                "passive_share",
                format!("{} %", cx.param(&META, "passive_share")),
                cx.param_source(&META, "passive_share"),
            )
        }
        None => f.fact(
            "accuracy needed",
            format!("that of {siblings}"),
            Provenance::Assumed {
                rule: "precise resistors in a network show that it needs them".to_owned(),
            },
        ),
    };
    if let Some(source) = &network.assumed {
        f = f.fact(
            "use of the divider",
            network.role.name(false),
            source.clone(),
        );
    }
    // BOM-19 names the odd one, which may be the only precise one
    if let [only] = mixed.precise.as_slice() {
        f = f.covers([Subject::Part(cx.board_id, only.part)]);
    }
    f.fix(format!(
        "a resistor of the series of {siblings}, or the lower grade for all of them where the circuit does not need the precision"
    ))
    .build()
}

inventory::submit!(Registered(&Pas40));

#[cfg(test)]
mod tests {
    #[test]
    fn two_grades_in_one_network() {
        // R2 at 1 % below R1 at 0.1 % on a feedback pin whose voltage is within ±2 %, R10 beside R9 in front of an ADC
        // (an estimate). Right: R3 and R4 of one grade, R5 and R6 at 0.5 % and 1 %, R7 at 1 % above R8, which the
        // low output voltage hides, R11 at 5 % (BOM-16), R15 and R18, which trim a leg and move the reading by less than
        // the precise resistors do
        let found = crate::testing::fingerprints(&super::Pas40, "pas-40_mixed_grades");
        assert_eq!(found, ["PAS-40:part R10", "PAS-40:part R2"], "{found:?}");
    }
}
