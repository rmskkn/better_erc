//! `PAS-30` Ferrite-core inductor whose saturation current is below the converter's switch current limit

use super::paspower_circuit::{order_code, switches};
use crate::losses::{about, assumed, datasheet, hottest_ambient};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::PartClass;
use erc_analysis::conduction::Element;
use erc_analysis::power_tree::Converter;
use erc_model::part_data::Figure;
use erc_model::passive::PassiveParam;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Pas30;

static META: CheckMeta = CheckMeta {
    id: "PAS-30",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
        Need::PassiveTech,
    ],
    overlaps: &["RATE-15"],
    params: &[
        Param {
            name: "drop",
            default: 30.0,
            unit: "%",
            doc: "the loss of inductance at which a ferrite core counts as saturated",
            choices: &[],
        },
        Param {
            name: "drop_unstated",
            default: 10.0,
            unit: "%",
            doc: "the loss of inductance that a saturation current is given at when nothing states it",
            choices: &[],
        },
        Param {
            name: "knee",
            default: 1.5,
            unit: "",
            doc: "the current at which a ferrite core loses 30 % of the inductance, over the current at which it loses 10 %",
            choices: &[],
        },
        Param {
            name: "flux_drop",
            default: 0.25,
            unit: "%/K",
            doc: "what a ferrite core's saturation flux loses per kelvin above 25 °C",
            choices: &[],
        },
    ],
};

/// The temperature that saturation currents and current limits are given at, °C
const RATED_AT: f64 = 25.0;

/// The core whose inductance collapses at saturation
const FERRITE: &str = "ferrite";

impl Check for Pas30 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each switching converter with its switch inside and one inductor at its switching node: the saturation current
    /// of every order code with a ferrite core against the current limit of the switch
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power_tree()
            .converters
            .iter()
            .filter(|c| switches(c))
            .filter_map(|c| {
                let inductor = only_inductor(cx, c.switch_node?)?;
                let figure = cx
                    .part_data()
                    .get(c.part)?
                    .data
                    .figures
                    .get("switch_limit")?;
                let limit = figure.typ.or(figure.min).or(figure.max)?;
                let short: Vec<Saturation> = saturations(cx, inductor)
                    .into_iter()
                    .filter(|s| s.amperes < limit)
                    .collect();
                (!short.is_empty()).then(|| finding(cx, c, inductor, figure, limit, &short))
            })
            .collect()
    }
}

/// The one inductor at a switching node; `None` with several, which share the current
fn only_inductor(cx: &Ctx, node: NetId) -> Option<PartId> {
    let found: BTreeSet<PartId> = cx
        .conduction()
        .edges_at(node)
        .filter(|e| {
            e.element == Element::Inductor && cx.classes().get(e.part) == PartClass::Inductor
        })
        .map(|e| e.part)
        .collect();
    match found.len() {
        1 => found.into_iter().next(),
        _ => None,
    }
}

/// The saturation current of one order code, normalised to one loss of inductance and to the hottest ambient
struct Saturation {
    code: Option<String>,
    amperes: f64,
    /// As its source gives it
    stated: f64,
    source: Provenance,
    /// The loss of inductance the source gives it at, percent; `None` when it does not say
    drop: Option<f64>,
}

/// The saturation currents of the order codes with a ferrite core
fn saturations(cx: &Ctx, inductor: PartId) -> Vec<Saturation> {
    let Some(passive) = cx.passive_tech().get(inductor) else {
        return Vec::new();
    };
    let cores = passive.each(PassiveParam::Core);
    let drops = passive.each(PassiveParam::IsatDrop);
    passive
        .each(PassiveParam::Isat)
        .into_iter()
        .zip(cores)
        .zip(drops)
        .filter_map(|((isat, core), drop)| {
            let isat = isat?;
            (core?.value().word()? == FERRITE).then_some(())?;
            let stated = isat.value().number()?;
            // A definition holds for the current of the same source alone
            let drop = drop
                .filter(|d| d.from == isat.from)
                .and_then(|d| d.value().number());
            Some(Saturation {
                code: order_code(cx, inductor, isat).map(str::to_owned),
                amperes: stated * to_drop(cx, drop) * hot(cx),
                stated,
                source: isat.fact.source.clone(),
                drop,
            })
        })
        .collect()
}

/// What turns a saturation current at `drop` percent of lost inductance into the one at the `drop` setting: a
/// straight line between the knee at 10 % and the point at 30 %
fn to_drop(cx: &Ctx, drop: Option<f64>) -> f64 {
    let knee = cx.param(&META, "knee");
    let at = |percent: f64| 1.0 + (knee - 1.0) * (percent - 10.0) / 20.0;
    let from = drop.unwrap_or_else(|| cx.param(&META, "drop_unstated"));
    at(cx.param(&META, "drop")) / at(from)
}

/// The part of the saturation current that is left at the hottest ambient the project states
fn hot(cx: &Ctx) -> f64 {
    hottest_ambient(cx).map_or(1.0, |(celsius, _)| {
        let above = (celsius - RATED_AT).max(0.0);
        (1.0 - cx.param(&META, "flux_drop") / 100.0 * above).max(0.0)
    })
}

fn finding(
    cx: &Ctx,
    c: &Converter,
    inductor: PartId,
    figure: &Figure,
    limit: f64,
    short: &[Saturation],
) -> Finding {
    let b = cx.board();
    let name = &b.part(inductor).designator;
    let who = &b.part(c.part).designator;
    let amperes = |a: f64| about(a, Unit::Ampere);
    let label = |s: &Saturation| {
        s.code
            .as_ref()
            .map_or_else(|| name.clone(), |code| format!("{name} {code}"))
    };
    let ambient = hottest_ambient(cx).filter(|(celsius, _)| *celsius > RATED_AT);
    let at = ambient
        .as_ref()
        .map_or_else(String::new, |(celsius, _)| format!(" at {celsius} °C"));
    let saturate: Vec<String> = short
        .iter()
        .map(|s| {
            format!(
                "the ferrite core of {} saturates near {}{at}",
                label(s),
                amperes(s.amperes)
            )
        })
        .collect();
    let mut f = cx
        .finding(&META)
        .parts([inductor, c.part])
        .message(format!(
            "{}, and {who} limits its switch current at {}: an overload saturates the inductor before the limit acts",
            and_list(&saturate),
            amperes(limit),
        ))
        .fact(
            format!("{who} switch current limit"),
            amperes(limit),
            datasheet(figure),
        )
        .input("switch_limit", limit);
    for s in short {
        let label = label(s);
        f = f
            .fact(
                format!("{label} saturation current"),
                match s.drop {
                    Some(drop) => format!("{} at {drop} % less inductance", amperes(s.stated)),
                    None => amperes(s.stated),
                },
                s.source.clone(),
            )
            .input(format!("{label} isat"), s.stated);
        if s.drop.is_none() {
            f = f.fact(
                format!("{label} loss of inductance it is given at"),
                format!("{} %", cx.param(&META, "drop_unstated")),
                assumed(cx, &META, "drop_unstated"),
            );
        }
        if s.drop != Some(cx.param(&META, "drop")) {
            let knee = cx.param(&META, "knee");
            f = f
                .fact("ferrite knee", knee, assumed(cx, &META, "knee"))
                .input("knee", knee);
        }
    }
    if let Some((celsius, source)) = ambient {
        f = f
            .fact("hottest ambient", format!("{celsius} °C"), source)
            .fact(
                "saturation flux lost with temperature",
                format!("{} %/K", cx.param(&META, "flux_drop")),
                assumed(cx, &META, "flux_drop"),
            )
            .input("ambient.max", celsius);
    }
    f.fix("an inductor whose saturation current at temperature is above the switch current limit, or one with a powder or metal composite core, which loses its inductance slowly")
        .build()
}

inventory::submit!(Registered(&Pas30));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints_with, with_lock};

    #[test]
    fn ferrite_inductors() {
        // On a 4.75 A limit: L1 (3.3 A), L4 with it as its second order code, L6 (2.1 A at an unstated loss of
        // inductance). Right: L2 (6 A), L3 (3 A, a powder core), L5 (nothing says what it is)
        let name = "pas-30_ferrite_saturation";
        let found = fingerprints_with(&super::Pas30, name, &with_lock(name));
        assert_eq!(
            found,
            [
                "PAS-30:part L1|part U1",
                "PAS-30:part L4|part U4",
                "PAS-30:part L6|part U6",
            ],
            "{found:?}"
        );
    }
}
