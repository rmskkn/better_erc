//! `RAIL-2` Regulator output from its divider vs the net it feeds

use super::designators;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::divider::Divider;
use erc_analysis::power_tree::{ConverterKind, PowerTree, Span, VoltageBy};
use erc_analysis::value::{format_si, value_text};
use erc_model::{Fact, NetId, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Rail2;

static META: CheckMeta = CheckMeta {
    id: "RAIL-2",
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
        doc: "how far the computed output may be from the voltage in the name or the project file, as a fraction of it",
        choices: &[],
    }],
};

impl Check for Rail2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The rails a regulator with a feedback divider makes, and those behind ferrites, fuses and 0 Ω links on them:
    /// the output computed from the reference and the divider, against what the project file or the name says
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let tree = cx.power_tree();
        let tolerance = cx.param(&META, "voltage_tolerance");
        let mut wrong: BTreeMap<(PartId, NetId), Vec<Wanted>> = BTreeMap::new();
        for net in tree.voltages.keys() {
            let (Some(wanted), Some((part, rail, fact))) =
                (Wanted::of(cx, *net), set_by_divider(tree, *net))
            else {
                continue;
            };
            if !wanted.fits(fact.value.0.nominal, tolerance) {
                wrong.entry((part, rail)).or_default().push(wanted);
            }
        }
        wrong
            .into_iter()
            .filter_map(|((part, rail), nets)| finding(cx, part, rail, &nets))
            .collect()
    }
}

/// The voltage a rail is meant to have
struct Wanted {
    net: NetId,
    span: Span,
    by_name: bool,
    source: Provenance,
}

impl Wanted {
    /// What the project file states, else what the name says
    fn of(cx: &Ctx, net: NetId) -> Option<Wanted> {
        let facts = cx.power_tree().voltages.get(&net)?;
        let by = |by: VoltageBy| facts.iter().find(|f| f.value.1 == by);
        let fact = by(VoltageBy::Project).or_else(|| by(VoltageBy::Name))?;
        Some(Wanted {
            net,
            span: fact.value.0,
            by_name: fact.value.1 == VoltageBy::Name,
            source: fact.source.clone(),
        })
    }

    /// Whether an output is within the tolerance of the voltage or range, by magnitude: the sign is NAME-11's
    fn fits(&self, volts: f64, tolerance: f64) -> bool {
        let (a, b) = (self.span.min.abs(), self.span.max.abs());
        let volts = volts.abs();
        volts >= a.min(b) * (1.0 - tolerance) && volts <= a.max(b) * (1.0 + tolerance)
    }

    /// `3.3 V`, `1.2 V to 3.3 V`
    fn volts(&self) -> String {
        let (min, max) = (self.span.min, self.span.max);
        if min == max {
            format_si(min, Unit::Volt)
        } else {
            format!(
                "{} to {}",
                format_si(min, Unit::Volt),
                format_si(max, Unit::Volt)
            )
        }
    }
}

/// A regulator, the rail it makes and that rail's voltage from its divider
type Divided<'t> = (PartId, NetId, &'t Fact<(Span, VoltageBy)>);

/// The regulator whose divider sets the voltage of `net`, the rail it makes and the computed output. From a rail
/// behind a link the way goes back to the regulator's own; a load switch on it ends the search, as what is behind
/// one may be named for another state.
fn set_by_divider(tree: &PowerTree, net: NetId) -> Option<Divided<'_>> {
    let mut seen = BTreeSet::new();
    let mut rail = net;
    while seen.insert(rail) {
        let facts = tree.voltages.get(&rail)?;
        let divided = facts.iter().find_map(|f| match f.value.1 {
            VoltageBy::Divider(part) => Some((part, rail, f)),
            _ => None,
        });
        if divided.is_some() {
            return divided;
        }
        if tree
            .made_by(rail)
            .is_some_and(|c| c.kind == ConverterKind::LoadSwitch)
        {
            return None;
        }
        rail = facts.iter().find_map(|f| match f.value.1 {
            VoltageBy::Passed(from) => Some(from),
            _ => None,
        })?;
    }
    None
}

/// The feedback divider of `part` that holds `rail`
fn divider(cx: &Ctx, part: PartId, rail: NetId) -> Option<Divider> {
    let b = cx.board();
    cx.power_tree().of_part(part).find_map(|c| {
        let tap = b.pin(c.feedback?).net?;
        let d = Divider::at(cx.view(), cx.classes(), cx.values(), cx.power(), tap)?;
        (c.output == Some(rail) || d.top.end == rail).then_some(d)
    })
}

/// The finding on the rails that the divider of `part` puts at another voltage than they are meant to have
fn finding(cx: &Ctx, part: PartId, rail: NetId, nets: &[Wanted]) -> Option<Finding> {
    let (_, _, fact) = set_by_divider(cx.power_tree(), rail)?;
    let volts = fact.value.0.nominal;
    let d = divider(cx, part, rail)?;
    let figure = cx.part_data().get(part)?.data.figures.get("vfb")?;
    let b = cx.board();
    let who = &b.part(part).designator;
    let made = format_si(volts, Unit::Volt);
    let resistors = d.parts();
    let mut f = cx
        .finding(&META)
        .nets(nets.iter().map(|w| w.net))
        .part(part)
        .parts(resistors.iter().copied())
        .message(format!(
            "{} but the divider {} sets {who} to {made}",
            meant_for(cx, nets),
            designators(cx, resistors.iter().copied())
        ));
    let reference = figure.typ.or(figure.min).or(figure.max)?;
    f = f
        .fact(
            format!("{who} feedback reference"),
            format_si(reference, Unit::Volt),
            Provenance::Datasheet {
                doc: figure.doc.clone(),
            },
        )
        .input("vfb", reference);
    for r in &resistors {
        let name = &b.part(*r).designator;
        if let (Some(ohms), Some(text)) = (cx.values().get(*r).value, value_text(cx.view(), *r)) {
            f = f
                .fact(name, format_si(ohms, Unit::Ohm), text.fact.source.clone())
                .input(name, ohms);
        }
    }
    f = f.fact(format!("{who} output"), &made, fact.source.clone());
    for w in nets {
        let name = &b.net(w.net).name;
        let what = if w.by_name {
            "voltage by name"
        } else {
            "voltage"
        };
        f = f
            .fact(format!("{name} {what}"), w.volts(), w.source.clone())
            .input(format!("{name}.voltage"), w.volts());
    }
    let tolerance = cx.param(&META, "voltage_tolerance");
    let fix = match resistors[..] {
        [top, bottom] if nets.iter().all(|w| w.fits(swapped(volts, reference), tolerance)) => {
            format!(
                "swap {} and {}: the other way round they set {}",
                b.part(top).designator,
                b.part(bottom).designator,
                format_si(swapped(volts, reference), Unit::Volt)
            )
        }
        _ => "resistors for the voltage the rail is meant to have, or a net name with the voltage they set"
            .to_owned(),
    };
    Some(f.fix(fix).build())
}

/// The output with the two resistors of the divider in each other's place. An output of `reference × (1 + a / b)`
/// becomes `reference × (1 + b / a)`.
fn swapped(volts: f64, reference: f64) -> f64 {
    let ratio = volts.abs() / reference - 1.0;
    reference * (1.0 + 1.0 / ratio)
}

/// `+1V8 is named for 1.8 V and VCORE is stated as 1.2 V`: the rails with the voltages they are meant to have
fn meant_for(cx: &Ctx, nets: &[Wanted]) -> String {
    let items: Vec<String> = nets
        .iter()
        .map(|w| {
            let how = if w.by_name { "named for" } else { "stated as" };
            format!("{} is {how} {}", cx.board().net(w.net).name, w.volts())
        })
        .collect();
    and_list(&items)
}

inventory::submit!(Registered(&Rail2));

#[cfg(test)]
mod tests {
    #[test]
    fn outputs_off_the_rail_voltage() {
        // U1 with its divider upside down, U3 with the 3.3 V pair on a 1.8 V rail and the rail behind FB1, U4 at
        // 1 V on a rail the project file states as 1.2 V. Right or not judged: U2, U5 (a stated range), U6 (fixed,
        // RAIL-3's)
        let found = crate::testing::fingerprints(&super::Rail2, "rail-2_divider_output");
        assert_eq!(
            found,
            [
                "RAIL-2:net +1V8|net +1V8_A|part R5|part R6|part U3",
                "RAIL-2:net +3V3_A|part R1|part R2|part U1",
                "RAIL-2:net VCORE|part R7|part R8|part U4"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn the_other_way_round() {
        // 0.6 V over 10k / 45.3k is 0.73 V, over 45.3k / 10k 3.32 V
        let upside_down = 0.6 * (1.0 + 10.0 / 45.3);
        assert!((super::swapped(upside_down, 0.6) - 3.318).abs() < 1e-9);
    }
}
