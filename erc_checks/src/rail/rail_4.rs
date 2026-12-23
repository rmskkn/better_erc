//! `RAIL-4` Fixed-output regulator whose output differs from the voltage of the net it feeds

use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::power_tree::{Converter, ConverterKind, PowerTree, Span, VoltageBy};
use erc_analysis::value::format_si;
use erc_model::{Fact, NetId, Provenance, Unit};
use erc_parts::mpn::mpns;
use std::collections::BTreeSet;

pub struct Rail4;

static META: CheckMeta = CheckMeta {
    id: "RAIL-4",
    category: "RAIL",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &["RAIL-3"],
    params: &[Param {
        name: "voltage_tolerance",
        default: 0.05,
        unit: "",
        doc: "how far the output may be from the voltage in the project file or the name, as a fraction of it",
        choices: &[],
    }],
};

/// The voltage a rail is meant to have
struct Wanted<'a> {
    net: NetId,
    by_name: bool,
    fact: &'a Fact<(Span, VoltageBy)>,
}

impl Check for Rail4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The regulators with a fixed output that alone feed their rail: the output by the part database or the part
    /// number against the voltage the project file states for the rail and those behind ferrites, fuses and 0 Ω
    /// links. The voltage in a net's name counts where only the part database knows the output: a name against a
    /// voltage in the part number is `RAIL-3`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let tree = cx.power_tree();
        tree.converters
            .iter()
            .filter(|c| {
                !matches!(c.kind, ConverterKind::Charger | ConverterKind::LoadSwitch)
                    && tree.of_part(c.part).count() == 1
            })
            .filter_map(|c| judge(cx, tree, c))
            .collect()
    }
}

fn judge(cx: &Ctx, tree: &PowerTree, c: &Converter) -> Option<Finding> {
    let rail = c.output?;
    let of_part: Vec<&Fact<(Span, VoltageBy)>> = tree
        .voltages
        .get(&rail)?
        .iter()
        .filter(|f| f.value.1 == VoltageBy::FixedOutput(c.part))
        .collect();
    let output = of_part
        .iter()
        .find(|f| from_data(f))
        .or(of_part.first())
        .copied()?;
    let in_number = of_part.iter().any(|f| !from_data(f));
    let nets = rails_behind(tree, rail);
    let shared = tree
        .converters
        .iter()
        .any(|o| o.part != c.part && o.output.is_some_and(|n| nets.contains(&n)));
    if shared {
        return None;
    }
    let tolerance = cx.param(&META, "voltage_tolerance");
    let volts = output.value.0.nominal;
    let wrong: Vec<Wanted> = nets
        .iter()
        .filter_map(|net| wanted(tree, *net, volts, in_number, tolerance))
        .collect();
    (!wrong.is_empty()).then(|| finding(cx, c, output, &wrong))
}

fn from_data(fact: &Fact<(Span, VoltageBy)>) -> bool {
    matches!(fact.source, Provenance::PartDb { .. })
}

/// A rail and those that take its voltage over links without a drop; a load switch ends the way
fn rails_behind(tree: &PowerTree, rail: NetId) -> BTreeSet<NetId> {
    let mut found = BTreeSet::from([rail]);
    let mut open = vec![rail];
    while let Some(from) = open.pop() {
        for (net, facts) in &tree.voltages {
            let passed = facts.iter().any(|f| f.value.1 == VoltageBy::Passed(from));
            if passed && tree.made_by(*net).is_none() && found.insert(*net) {
                open.push(*net);
            }
        }
    }
    found
}

/// The voltage a rail is meant to have, when `volts` is not it and `RAIL-3` does not say so
fn wanted(
    tree: &PowerTree,
    net: NetId,
    volts: f64,
    in_number: bool,
    tolerance: f64,
) -> Option<Wanted<'_>> {
    let facts = tree.voltages.get(&net)?;
    let stated = |by: VoltageBy| facts.iter().find(|f| f.value.1 == by);
    let off = |f: &Fact<(Span, VoltageBy)>| !fits(&f.value.0, volts, tolerance);
    let name = stated(VoltageBy::Name);
    if in_number && name.is_some_and(off) {
        return None;
    }
    let (fact, by_name) = match stated(VoltageBy::Project) {
        Some(fact) => (fact, false),
        None => (name?, true),
    };
    off(fact).then_some(Wanted { net, by_name, fact })
}

/// Whether an output is within the tolerance of a voltage or range, by magnitude: the sign is `NAME-11`'s
fn fits(span: &Span, volts: f64, tolerance: f64) -> bool {
    let (a, b) = (span.min.abs(), span.max.abs());
    let volts = volts.abs();
    volts >= a.min(b) * (1.0 - tolerance) && volts <= a.max(b) * (1.0 + tolerance)
}

/// `3.3 V`, `1.2 V to 3.3 V`
fn shown(span: &Span) -> String {
    if span.min < span.max {
        format!(
            "{} to {}",
            format_si(span.min, Unit::Volt),
            format_si(span.max, Unit::Volt)
        )
    } else {
        format_si(span.nominal, Unit::Volt)
    }
}

fn finding(cx: &Ctx, c: &Converter, output: &Fact<(Span, VoltageBy)>, wrong: &[Wanted]) -> Finding {
    let b = cx.board();
    let who = designators(cx, [c.part]);
    let volts = output.value.0.nominal;
    let made = format_si(volts, Unit::Volt);
    let meant: Vec<String> = wrong
        .iter()
        .map(|w| {
            let how = if w.by_name { "named for" } else { "stated as" };
            format!("{} is {how} {}", b.net(w.net).name, shown(&w.fact.value.0))
        })
        .collect();
    let number = mpns(cx.view(), c.part)
        .first()
        .map(|(_, number)| *number)
        .or_else(|| cx.view().value_text(c.part))
        .unwrap_or("a fixed regulator");
    let mut f = cx
        .finding(&META)
        .part(c.part)
        .nets(wrong.iter().map(|w| w.net))
        .message(format!(
            "{} but {who} ({number}) makes {made}",
            and_list(&meant)
        ))
        .fact(format!("{who} output"), &made, output.source.clone())
        .input("output", volts);
    for w in wrong {
        let name = &b.net(w.net).name;
        let what = if w.by_name {
            "voltage by name"
        } else {
            "voltage"
        };
        f = f
            .fact(
                format!("{name} {what}"),
                shown(&w.fact.value.0),
                w.fact.source.clone(),
            )
            .input(format!("{name}.voltage"), shown(&w.fact.value.0));
    }
    f.fix("the part number with the output that the rail is meant to have")
        .build()
}

inventory::submit!(Registered(&Rail4));

#[cfg(test)]
mod tests {
    #[test]
    fn fixed_outputs_off_the_rail() {
        // U1's 3.3 V are known by the part database alone, on a rail named for 1.8 V and the one behind FB1; the
        // project file states 1.2 V for the rail of U2. Right or not judged: U3 (RAIL-3's), U4 (a 1.8 V part), U5
        // (inside the range the project file states)
        let found = crate::testing::fingerprints(&super::Rail4, "rail-4_fixed_output");
        assert_eq!(
            found,
            [
                "RAIL-4:net +1V8|net +1V8_A|part U1",
                "RAIL-4:net VCORE|part U2"
            ],
            "{found:?}"
        );
    }
}
