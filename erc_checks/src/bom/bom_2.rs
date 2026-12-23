//! `BOM-2` Capacitors of one value and case in a second rating or dielectric that the usual one replaces

use crate::component::dielectric::covers;
use crate::component::{fitted_sorted, working_voltage};
use crate::meta::*;
use crate::rate::rate_17_capacitors::{RatedVoltage, rated_voltage};
use crate::text::{designators, first_of};
use crate::{Ctx, Finding};
use erc_analysis::package::{CaseSize, Package};
use erc_analysis::passive_tech::Stated;
use erc_analysis::value::format_si;
use erc_model::passive::PassiveParam;
use erc_model::{PartClass, PartId, Unit};
use std::collections::BTreeMap;

pub struct Bom2;

static META: CheckMeta = CheckMeta {
    id: "BOM-2",
    category: "BOM",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PassiveTech,
    ],
    overlaps: &[],
    params: &[Param {
        name: "usual_min",
        default: 3.0,
        unit: "",
        doc: "the fewest capacitors of one rating and dielectric, and more than half of those of the value and case, that make it the usual one",
        choices: &[],
    }],
};

/// How many parts the message names
const NAMED_MAX: usize = 6;

/// A ceramic capacitor with what it is rated for
struct Rated<'c> {
    part: PartId,
    voltage: RatedVoltage,
    dielectric: &'c Stated,
    code: String,
}

/// Capacitors by value and case
type Groups<'c> = BTreeMap<(String, &'static str), Vec<Rated<'c>>>;

/// A rating in millivolts and a dielectric code
type Kind = (i64, String);

impl Rated<'_> {
    fn kind(&self) -> Kind {
        ((self.voltage.volts * 1e3).round() as i64, self.code.clone())
    }

    /// `16 V X7R`
    fn shown(&self) -> String {
        format!(
            "{} {}",
            format_si(self.voltage.volts, Unit::Volt),
            self.code
        )
    }
}

impl Check for Bom2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The ceramic capacitors of each value and case: where more than half of them, and `usual_min` at least, have one
    /// rated voltage and dielectric, those of another that the usual one could replace. It could when it stands the
    /// known working voltage with the derating of the project, and its dielectric is as good. One finding for a value
    /// and case.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        groups(cx)
            .iter()
            .filter_map(|((value, case), parts)| {
                let usual = usual(cx, parts)?;
                let odd: Vec<&Rated> = parts
                    .iter()
                    .filter(|c| c.kind() != usual.kind() && replaces(cx, usual, c))
                    .collect();
                if odd.is_empty() || is_odd_in_its_block(cx, usual, &odd, parts) {
                    return None;
                }
                Some(finding(cx, (value.as_str(), *case), usual, &odd, parts))
            })
            .collect()
    }
}

/// The capacitors whose value, case, rating and dielectric are known, by value and case
fn groups<'c>(cx: &'c Ctx) -> Groups<'c> {
    let b = cx.board();
    let mut out = Groups::new();
    for part in fitted_sorted(cx) {
        if cx.classes().get(part) != (PartClass::Capacitor { polarized: false }) {
            continue;
        }
        let farads = cx.values().get(part).value.filter(|v| *v > 0.0);
        let size = Package::of(b, part)
            .and_then(|p| p.size)
            .and_then(CaseSize::parse);
        let tech = cx.passive_tech().get(part);
        let dielectric = tech.and_then(|t| t.best(PassiveParam::Dielectric));
        let (Some(farads), Some(size), Some(dielectric), Some(voltage)) =
            (farads, size, dielectric, rated_voltage(cx, part))
        else {
            continue;
        };
        let Some(code) = dielectric.value().word() else {
            continue;
        };
        out.entry((format_si(farads, Unit::Farad), size.code()))
            .or_default()
            .push(Rated {
                part,
                voltage,
                dielectric,
                code: code.to_owned(),
            });
    }
    out
}

/// A capacitor of the usual kind, when there is one
fn usual<'x, 'c>(cx: &Ctx, parts: &'x [Rated<'c>]) -> Option<&'x Rated<'c>> {
    let mut count: BTreeMap<Kind, usize> = BTreeMap::new();
    for c in parts {
        *count.entry(c.kind()).or_default() += 1;
    }
    let (kind, n) = count.into_iter().max_by_key(|(_, n)| *n)?;
    let least = cx.param(&META, "usual_min");
    let is_usual = n * 2 > parts.len() && n as f64 >= least;
    parts.iter().find(|c| is_usual && c.kind() == kind)
}

/// Whether the usual kind does the work of `odd` too
fn replaces(cx: &Ctx, usual: &Rated, odd: &Rated) -> bool {
    let derating = cx.config().derating.ceramic_capacitor_v;
    covers(&odd.code, &usual.code) == Some(true)
        && working_voltage(cx, odd.part).is_some_and(|w| usual.voltage.volts >= w.volts * derating)
}

/// Whether `BOM-19` has it: a single capacitor of another dielectric among its like on one sheet
fn is_odd_in_its_block(cx: &Ctx, usual: &Rated, odd: &[&Rated], parts: &[Rated]) -> bool {
    let [one] = odd else {
        return false;
    };
    let sheet = |p: PartId| cx.board().part(p).sheet;
    let siblings = parts
        .iter()
        .filter(|c| c.kind() == usual.kind() && sheet(c.part) == sheet(one.part))
        .count();
    one.code != usual.code && siblings >= 2
}

fn finding(
    cx: &Ctx,
    (value, case): (&str, &str),
    usual: &Rated,
    odd: &[&Rated],
    parts: &[Rated],
) -> Finding {
    let b = cx.board();
    let as_usual: Vec<&Rated> = parts.iter().filter(|c| c.kind() == usual.kind()).collect();
    let names: Vec<String> = odd
        .iter()
        .map(|c| format!("{} ({})", b.part(c.part).designator, c.shown()))
        .collect();
    let of_usual: Vec<&str> = as_usual
        .iter()
        .map(|c| b.part(c.part).designator.as_str())
        .collect();
    let (are, its) = if odd.len() == 1 {
        ("is", "its net")
    } else {
        ("are", "their nets")
    };
    let mut f = cx
        .finding(&META)
        .parts(odd.iter().map(|c| c.part))
        .related_parts(as_usual.iter().map(|c| c.part))
        .message(format!(
            "{} {are} {value} in {case} like {} others of {} ({}), which would do on {its}: one more line in the BOM for nothing",
            first_of(&names, NAMED_MAX),
            as_usual.len(),
            usual.shown(),
            first_of(&of_usual, NAMED_MAX),
        ));
    for c in odd.iter().copied().chain([usual]) {
        let name = designators(cx, [c.part]);
        f = f
            .fact(
                format!("{name} rated voltage"),
                format_si(c.voltage.volts, Unit::Volt),
                c.voltage.source.clone(),
            )
            .fact(
                format!("{name} dielectric"),
                &c.code,
                c.dielectric.fact.source.clone(),
            )
            .input(format!("{name}.kind"), c.shown());
    }
    for c in odd {
        if let Some(working) = working_voltage(cx, c.part) {
            f = f.related_nets(working.nets.iter().copied()).fact(
                format!("{} working voltage", b.part(c.part).designator),
                &working.how,
                working.source,
            );
            for (name, value) in working.inputs {
                f = f.input(name, value);
            }
        }
    }
    f.fix("the usual capacitor in their place, or a note why this one is different")
        .build()
}

inventory::submit!(Registered(&Bom2));

#[cfg(test)]
mod tests {
    #[test]
    fn second_ratings_without_a_reason() {
        // 100 nF in 0402 is 16 V X7R: C5 (50 V) and C6 (X5R) sit on 3.3 V like the rest. Right: C7 (50 V on 24 V), C8
        // (C0G), C9 (0603), C10 (on a net of no known voltage), C23 (1 nF of 2 kV
        // between two isolated grounds, beside C20 to C22 of 50 V). Of 1 µF there is no usual one (C11 to C13), and of
        // 10 nF the usual one is not good enough: X5R beside X7R (C17)
        let found = crate::testing::fingerprints(&super::Bom2, "bom-2_second_ratings");
        assert_eq!(found, ["BOM-2:part C5|part C6"], "{found:?}");
    }
}
