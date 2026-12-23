//! `RAIL-22` Inductor value outside the datasheet range

use super::rail_switching::{Frequency, Ratio, datasheet};
use crate::component::candidates;
use crate::finding::FindingBuilder;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{PartId, Provenance, Unit};
use std::collections::BTreeMap;

pub struct Rail22;

static META: CheckMeta = CheckMeta {
    id: "RAIL-22",
    category: "RAIL",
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
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "value_factor_max",
        default: 1.5,
        unit: "",
        doc: "how many times smaller or larger than the inductance computed from the datasheet's ripple current the inductor may be",
        choices: &[],
    }],
};

/// Two inductances closer than this, relative, are the same
const SAME_REL: f64 = 1e-6;

impl Check for Rail22 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The step-down and buck-boost converters: their inductor against the range the part data states, and for a
    /// step-down converter the one its ripple current gives
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power_tree()
            .converters
            .iter()
            .filter(|c| matches!(c.kind, ConverterKind::Buck | ConverterKind::BuckBoost))
            .filter_map(|c| out_of_range(cx, c))
            .collect()
    }
}

/// The inductor of a converter
pub(crate) struct Coil {
    pub part: PartId,
    pub henries: f64,
    pub source: Provenance,
}

impl Coil {
    /// The one inductor at the switching node, with its Value, else the inductance of its MPNs in the parts snapshot
    /// when they agree
    pub(crate) fn of(cx: &Ctx, c: &Converter) -> Option<Coil> {
        let node = c.switch_node?;
        let mut coils: Vec<&Edge> = cx
            .conduction()
            .edges_at(node)
            .filter(|e| e.element == Element::Inductor)
            .collect();
        let edge = coils.pop().filter(|_| coils.is_empty())?;
        let part = edge.part;
        if cx.board().part(part).pins.len() != 2 {
            return None;
        }
        let read = cx.values().get(part);
        if let (Some(henries), Some(source)) = (read.value, &read.source) {
            return Some(Coil {
                part,
                henries,
                source: source.clone(),
            });
        }
        let known = candidates(cx, part);
        let first = known.first()?;
        let henries = first.number("inductance")?;
        known
            .iter()
            .all(|m| m.number("inductance") == Some(henries))
            .then(|| Coil {
                part,
                henries,
                source: first.source("inductance"),
            })
    }
}

/// The inductances that keep the ripple current in the datasheet's share of the rated current at the highest input
struct ByRipple<'c> {
    ratio: Ratio,
    frequency: Frequency,
    rated: &'c Figure,
    share: &'c Figure,
    /// Volt-seconds of the inductor in one period
    volt_seconds: f64,
    amps: f64,
}

impl<'c> ByRipple<'c> {
    fn of(cx: &Ctx, c: &Converter, figures: &'c BTreeMap<String, Figure>) -> Option<ByRipple<'c>> {
        if c.kind != ConverterKind::Buck {
            return None;
        }
        let (share, rated) = (figures.get("ripple_ratio")?, figures.get("iout_max")?);
        let amps = rated.max?;
        let ratio = Ratio::of(cx, c)?;
        let frequency = Frequency::of(cx, c.part)?;
        let volt_seconds = ratio.volts * (1.0 - ratio.duty_min()) / frequency.hertz;
        Some(ByRipple {
            ratio,
            frequency,
            rated,
            share,
            volt_seconds,
            amps,
        })
    }

    /// The inductance with a ripple current of `share` of the rated current
    fn henries(&self, share: f64) -> f64 {
        self.volt_seconds / (share * self.amps)
    }

    fn state<'k, 'a>(
        &self,
        cx: &Ctx,
        c: &Converter,
        f: FindingBuilder<'k, 'a>,
    ) -> FindingBuilder<'k, 'a> {
        let who = &cx.board().part(c.part).designator;
        let f = f.related_nets([self.ratio.input, self.ratio.output]);
        let f = self.ratio.state_input_max(cx, f);
        let f = self.ratio.state_output(cx, f);
        self.frequency
            .state(cx, c.part, f)
            .fact(
                format!("{who} rated current"),
                format_si(self.amps, Unit::Ampere),
                datasheet(self.rated),
            )
            .fact(
                format!("{who} ripple current"),
                share_text(self.share),
                datasheet(self.share),
            )
            .input("rated", self.amps)
            .input("ripple", share_text(self.share))
    }
}

/// `20 % to 40 % of the rated current`
fn share_text(share: &Figure) -> String {
    let percent = |v: f64| format!("{:.0} %", v * 100.0);
    let range = match (share.min, share.max) {
        (Some(min), Some(max)) => format!("{} to {}", percent(min), percent(max)),
        (Some(min), None) => format!("at least {}", percent(min)),
        (None, Some(max)) => format!("at most {}", percent(max)),
        (None, None) => percent(share.typ.unwrap_or_default()),
    };
    format!("{range} of the rated current")
}

/// The finding on an inductor below every lower limit the part data gives, or above every upper one. The typical
/// inductance of the datasheet is accepted too, and is no limit of its own.
fn out_of_range(cx: &Ctx, c: &Converter) -> Option<Finding> {
    let figures = &cx.part_data().get(c.part)?.data.figures;
    let coil = Coil::of(cx, c)?;
    let table = figures.get("inductance");
    let ripple = ByRipple::of(cx, c, figures);
    let factor = cx.param(&META, "value_factor_max");
    let computed = |share: Option<f64>| Some(ripple.as_ref()?.henries(share.filter(|s| *s > 0.0)?));
    let least = computed(ripple.as_ref().and_then(|r| r.share.max)).map(|l| l / factor);
    let most = computed(ripple.as_ref().and_then(|r| r.share.min)).map(|l| l * factor);
    let typ = table.and_then(|t| t.typ);
    let lowest = limit(table.and_then(|t| t.min), least, typ, f64::min);
    let highest = limit(table.and_then(|t| t.max), most, typ, f64::max);

    let b = cx.board();
    let who = &b.part(c.part).designator;
    let text = |l: f64| format_si(l, Unit::Henry);
    let (bound, relation, effect) = if let Some(low) = lowest
        && coil.henries < low * (1.0 - SAME_REL)
    {
        (
            low,
            "below the least",
            "the ripple current is high, and the current limit is reached below the rated load",
        )
    } else if let Some(high) = highest
        && coil.henries > high * (1.0 + SAME_REL)
    {
        (
            high,
            "above the most",
            "the ripple current is too low for the control loop",
        )
    } else {
        return None;
    };
    let f = cx
        .finding(&META)
        .part(coil.part)
        .related_parts([c.part])
        .message(format!(
            "{} of {who} is {}, {relation} its datasheet gives here, {}: {effect}",
            b.part(coil.part).designator,
            text(coil.henries),
            text(bound),
        ))
        .fact(
            format!("{} inductance", b.part(coil.part).designator),
            text(coil.henries),
            coil.source,
        )
        .input("inductance", coil.henries)
        .input("limit", bound);
    let f = match table {
        Some(t) => f.fact(
            format!("{who} recommended inductance"),
            range_text(t),
            datasheet(t),
        ),
        None => f,
    };
    let f = match &ripple {
        Some(r) => r.state(cx, c, f).fact(
            "margin of the computed inductance",
            format!("{factor} times"),
            cx.param_source(&META, "value_factor_max"),
        ),
        None => f,
    };
    Some(
        f.fix(
            "the inductor value the datasheet gives for this input, output and switching frequency",
        )
        .build(),
    )
}

/// The outermost of the limits and the typical value; `None` without a limit
fn limit(
    stated: Option<f64>,
    computed: Option<f64>,
    typ: Option<f64>,
    outer: fn(f64, f64) -> f64,
) -> Option<f64> {
    let limits = [stated, computed].into_iter().flatten().reduce(outer)?;
    Some(typ.map_or(limits, |t| outer(limits, t)))
}

/// `4.7 µH to 33 µH`
fn range_text(range: &Figure) -> String {
    let text = |l: f64| format_si(l, Unit::Henry);
    match (range.min, range.max) {
        (Some(min), Some(max)) => format!("{} to {}", text(min), text(max)),
        (min, max) => range.typ.or(min).or(max).map(text).unwrap_or_default(),
    }
}

inventory::submit!(Registered(&Rail22));

#[cfg(test)]
mod tests {
    #[test]
    fn inductor_values() {
        // L1: 2.2 µH of 4.7 to 33 µH; L2: 1 µH, a ripple of 120 % of 6 A; L3: 47 µH, a ripple of 3 %. Right: L4
        // (10 µH), L5 (6.8 µH), L6 (1 µH as the datasheet), and L7 of a converter without data
        let found = crate::testing::fingerprints(&super::Rail22, "rail-22_inductor_values");
        assert_eq!(
            found,
            ["RAIL-22:part L1", "RAIL-22:part L2", "RAIL-22:part L3"],
            "{found:?}"
        );
    }
}
