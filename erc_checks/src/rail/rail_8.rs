//! `RAIL-8` LDO output capacitor not what the part needs for stability

use super::rail_switching::datasheet;
use crate::component::{candidates, ceramic_or_unknown};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{NetId, PartClass, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Rail8;

static META: CheckMeta = CheckMeta {
    id: "RAIL-8",
    category: "RAIL",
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
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "ceramic_esr",
            default: 0.02,
            unit: "Ω",
            doc: "the series resistance a ceramic capacitor stays below",
            choices: &[],
        },
        Param {
            name: "electrolytic_esr",
            default: 0.3,
            unit: "Ω",
            doc: "the series resistance a tantalum or aluminium electrolytic capacitor may have",
            choices: &[],
        },
        Param {
            name: "max_series",
            default: 10.0,
            unit: "Ω",
            doc: "the largest resistor between the output and a capacitor that still belongs to the output",
            choices: &[],
        },
    ],
};

/// Two capacitances closer than this, relative, are the same
const SAME_REL: f64 = 1e-6;

impl Check for Rail8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The linear regulators with capacitors at their output: their sum against the least the part data gives, then
    /// their series resistance against the window it gives
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power_tree()
            .converters
            .iter()
            .filter(|c| c.kind == ConverterKind::Linear)
            .filter_map(|c| {
                let bank = Bank::of(cx, c)?;
                bank.too_small(cx)
                    .or_else(|| bank.too_little_esr(cx))
                    .or_else(|| bank.too_much_esr(cx))
            })
            .collect()
    }
}

/// The capacitors from a regulator's output to ground
struct Bank {
    regulator: PartId,
    output: NetId,
    /// On the output itself, with their values, farads
    near: BTreeMap<PartId, f64>,
    /// Behind a small resistor or a ferrite
    behind: BTreeMap<PartId, f64>,
}

impl Bank {
    /// `None` without a capacitor on the output, and when a value does not read
    fn of(cx: &Ctx, c: &Converter) -> Option<Bank> {
        let output = c.output?;
        let own = joined(cx, output, None);
        let near = to_ground(cx, &own)?;
        if near.is_empty() {
            return None;
        }
        let max_series = cx.param(&META, "max_series");
        let mut behind = to_ground(cx, &joined(cx, output, Some(max_series)))?;
        behind.retain(|part, _| !near.contains_key(part));
        Some(Bank {
            regulator: c.part,
            output,
            near,
            behind,
        })
    }

    fn figure<'a>(&self, cx: &'a Ctx, key: &str) -> Option<&'a Figure> {
        cx.part_data().get(self.regulator)?.data.figures.get(key)
    }

    /// The finding on capacitors whose rated values together are below the least the regulator is stable with
    fn too_small(&self, cx: &Ctx) -> Option<Finding> {
        let figure = self.figure(cx, "output_cap")?;
        let least = figure.min?;
        let fitted: f64 = self.near.values().chain(self.behind.values()).sum();
        if fitted >= least * (1.0 - SAME_REL) {
            return None;
        }
        let parts = || self.near.keys().chain(self.behind.keys()).copied();
        let b = cx.board();
        let who = &b.part(self.regulator).designator;
        let farads = |c: f64| format_si(c, Unit::Farad);
        Some(
            cx.finding(&META)
                .part(self.regulator)
                .net(self.output)
                .related_parts(parts())
                .message(format!(
                    "{who} has {} at its output {} ({}), and needs at least {} to be stable",
                    farads(fitted),
                    b.net(self.output).name,
                    designators(cx, parts()),
                    farads(least),
                ))
                .fact(
                    format!("{who} least output capacitance"),
                    farads(least),
                    datasheet(figure),
                )
                .input("fitted", fitted)
                .input("least", least)
                .fix("the output capacitor the datasheet recommends, close to the output pin")
                .build(),
        )
    }

    /// The finding on a regulator that needs some series resistance and has ceramic capacitors alone
    fn too_little_esr(&self, cx: &Ctx) -> Option<Finding> {
        let figure = self.figure(cx, "output_esr")?;
        let least = figure.min?;
        let ceramic = cx.param(&META, "ceramic_esr");
        // The resistance in front of a capacitor adds a zero to the loop only when the capacitor outweighs those
        // without one
        let direct: f64 = self.near.values().sum();
        let resistive: f64 = self.behind.values().sum();
        if least <= ceramic
            || resistive >= direct * (1.0 - SAME_REL)
            || !self.near.keys().all(|p| is_ceramic(cx, *p))
        {
            return None;
        }
        let b = cx.board();
        let who = &b.part(self.regulator).designator;
        let ohms = |r: f64| format_si(r, Unit::Ohm);
        Some(
            cx.finding(&META)
                .part(self.regulator)
                .net(self.output)
                .related_parts(self.near.keys().copied())
                .message(format!(
                    "{who} needs an output capacitor with at least {} of series resistance to be stable, and its output {} has only ceramic ones ({})",
                    ohms(least),
                    b.net(self.output).name,
                    designators(cx, self.near.keys().copied()),
                ))
                .fact(
                    format!("{who} least capacitor series resistance"),
                    ohms(least),
                    datasheet(figure),
                )
                .fact(
                    "ceramic capacitor series resistance",
                    format!("below {}", ohms(ceramic)),
                    assumed(cx, "ceramic_esr"),
                )
                .input("esr.min", least)
                .input("ceramic_esr", ceramic)
                .fix("a tantalum capacitor within the datasheet's window, or a resistor of that size in series with the ceramic one")
                .build(),
        )
    }

    /// The finding on a regulator made for a low series resistance whose capacitance is all in electrolytic
    /// capacitors: the ceramic ones beside them do not reach the least capacitance alone
    fn too_much_esr(&self, cx: &Ctx) -> Option<Finding> {
        let figure = self.figure(cx, "output_esr")?;
        let most = figure.max?;
        let least = self.figure(cx, "output_cap")?.min?;
        let electrolytic = cx.param(&META, "electrolytic_esr");
        let (polarized, others): (Vec<_>, Vec<_>) = self
            .near
            .iter()
            .chain(&self.behind)
            .partition(|(p, _)| is_electrolytic(cx, **p));
        let low_esr: f64 = others.iter().map(|(_, farads)| **farads).sum();
        if polarized.is_empty() || most >= electrolytic || low_esr >= least * (1.0 - SAME_REL) {
            return None;
        }
        let parts = || polarized.iter().map(|(p, _)| **p);
        let b = cx.board();
        let who = &b.part(self.regulator).designator;
        let ohms = |r: f64| format_si(r, Unit::Ohm);
        Some(
            cx.finding(&META)
                .part(self.regulator)
                .net(self.output)
                .related_parts(parts())
                .message(format!(
                    "{who} needs an output capacitor with at most {} of series resistance to be stable, and has the electrolytic {} on {}",
                    ohms(most),
                    designators(cx, parts()),
                    b.net(self.output).name,
                ))
                .fact(
                    format!("{who} highest capacitor series resistance"),
                    ohms(most),
                    datasheet(figure),
                )
                .fact(
                    "electrolytic capacitor series resistance",
                    format!("up to {}", ohms(electrolytic)),
                    assumed(cx, "electrolytic_esr"),
                )
                .input("esr.max", most)
                .input("electrolytic_esr", electrolytic)
                .fix("a ceramic capacitor of the datasheet's value close to the output pin")
                .build(),
        )
    }
}

/// Where a typical series resistance comes from: the project's setting, else an assumption
fn assumed(cx: &Ctx, param: &str) -> Provenance {
    match cx.param_source(&META, param) {
        set @ Provenance::ProjectFile { .. } => set,
        _ => Provenance::Assumed {
            rule: format!("{}.{param}", META.id),
        },
    }
}

/// Whether a capacitor is a ceramic one, by its symbol and what the parts snapshot says of its MPNs
fn is_ceramic(cx: &Ctx, part: PartId) -> bool {
    cx.classes().get(part) == PartClass::Capacitor { polarized: false }
        && candidates(cx, part).iter().all(ceramic_or_unknown)
}

/// Whether a capacitor is a tantalum or aluminium one; a polymer one has a low series resistance and is none
fn is_electrolytic(cx: &Ctx, part: PartId) -> bool {
    let says_polymer = |text: &str| text.to_ascii_lowercase().contains("polymer");
    cx.classes().get(part) == PartClass::Capacitor { polarized: true }
        && !says_polymer(&cx.values().get(part).text)
        && !candidates(cx, part)
            .iter()
            .any(|c| c.text("technology").is_some_and(says_polymer))
}

/// The nets joined with `net` through links of no resistance, and with `max_series` also through ferrites and
/// resistors up to it
fn joined(cx: &Ctx, net: NetId, max_series: Option<f64>) -> BTreeSet<NetId> {
    let mut seen = BTreeSet::from([net]);
    let mut todo = vec![net];
    while let Some(net) = todo.pop() {
        for edge in cx.conduction().edges_at(net) {
            let passes = match edge.element {
                Element::Short => true,
                Element::Resistor(Some(ohms)) => ohms <= max_series.unwrap_or(0.0),
                Element::Ferrite => max_series.is_some(),
                _ => false,
            };
            let far = edge.far(net);
            if passes && !cx.power().is_ground(far) && seen.insert(far) {
                todo.push(far);
            }
        }
    }
    seen
}

/// The capacitors from any of the nets to a ground. `None` when the value of one does not read, or it is an array.
fn to_ground(cx: &Ctx, nets: &BTreeSet<NetId>) -> Option<BTreeMap<PartId, f64>> {
    let mut out = BTreeMap::new();
    for net in nets {
        for edge in cx.conduction().edges_at(*net) {
            let Element::Capacitor(farads) = edge.element else {
                continue;
            };
            if !cx.power().is_ground(edge.far(*net)) {
                continue;
            }
            if cx.board().part(edge.part).pins.len() != 2 {
                return None;
            }
            out.insert(edge.part, farads?);
        }
    }
    Some(out)
}

inventory::submit!(Registered(&Rail8));

#[cfg(test)]
mod tests {
    #[test]
    fn output_capacitors() {
        // U1: 1 µF of 4.7 µF; U2: ceramic alone on a part that needs 33 mΩ; U3: a tantalum alone on a part for at most
        // 200 mΩ; U9: 10 µF of ceramic in front of a ferrite with 1 µF behind it. Right: U4 (a tantalum on the part
        // that needs 33 mΩ), U5 (ceramic behind 0.1 Ω beside a ceramic), U6 (ceramic), U7 (a tantalum with a ceramic
        // beside it) and U8 without data
        let found = crate::testing::fingerprints(&super::Rail8, "rail-8_output_capacitors");
        assert_eq!(
            found,
            [
                "RAIL-8:net +2V5_A|part U1",
                "RAIL-8:net +3V3_B|part U2",
                "RAIL-8:net +3V3_C|part U3",
                "RAIL-8:net +3V3_I|part U9",
            ],
            "{found:?}"
        );
    }
}
