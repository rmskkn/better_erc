//! `PAS-14` Wet aluminium electrolytic on a product rated for the cold

use super::paspower_circuit::order_code;
use crate::losses::assumed;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::passive_role::PassiveRole;
use erc_analysis::passive_tech::Passive;
use erc_model::passive::{PassiveParam, Technology};
use erc_model::{PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Pas14;

static META: CheckMeta = CheckMeta {
    id: "PAS-14",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::PassiveRoles,
        Need::PassiveTech,
        Need::Project("intent.ambient"),
    ],
    overlaps: &[],
    params: &[Param {
        name: "impedance_ratio",
        default: 4.0,
        unit: "",
        doc: "how many times its impedance at 20 °C a capacitor may have in the cold",
        choices: &[],
    }],
};

/// The jobs that need the capacitor's low impedance or its charge at once
const ROLES: [PassiveRole; 5] = [
    PassiveRole::OutputCap,
    PassiveRole::InputCap,
    PassiveRole::InputBulk,
    PassiveRole::Bulk,
    PassiveRole::Hold,
];

/// The temperatures that data sheets give the impedance ratio at, °C, the coldest first
const RATIOS: [(f64, PassiveParam); 2] = [
    (-40.0, PassiveParam::ColdRatio40),
    (-25.0, PassiveParam::ColdRatio25),
];

impl Check for Pas14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each order code of a wet aluminium capacitor on a supply: its lowest temperature, then its impedance ratio,
    /// against the coldest ambient of the project. One finding for each order code and reason.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some((coldest, _)) = cx.config().intent.ambient else {
            return Vec::new();
        };
        let mut found: BTreeMap<String, Cold> = BTreeMap::new();
        for (part, passive) in cx.passive_tech().iter() {
            if !ROLES.iter().any(|r| cx.passive_roles().has(part, *r)) {
                continue;
            }
            for cold in judge(cx, part, passive, coldest) {
                found
                    .entry(format!("{} {}", cold.code, cold.weakness.key()))
                    .or_insert(cold)
                    .parts
                    .insert(part);
            }
        }
        found
            .values()
            .map(|cold| finding(cx, cold, coldest))
            .collect()
    }
}

/// Why an order code does not do in the cold
enum Weakness {
    /// The lowest temperature it is specified for, °C
    NotSpecified(f64),
    /// Its impedance ratio, and the temperature that is given at
    Impedance { ratio: f64, at: f64 },
}

impl Weakness {
    fn key(&self) -> &'static str {
        match self {
            Weakness::NotSpecified(_) => "range",
            Weakness::Impedance { .. } => "impedance",
        }
    }
}

struct Cold {
    code: String,
    weakness: Weakness,
    source: Provenance,
    parts: BTreeSet<PartId>,
}

/// The order codes of a capacitor that are wet aluminium ones and fail at the coldest ambient
fn judge(cx: &Ctx, part: PartId, passive: &Passive, coldest: f64) -> Vec<Cold> {
    let limits = passive.each(PassiveParam::TemperatureMin);
    let ratios = RATIOS.map(|(at, param)| (at, passive.each(param)));
    let mut out = Vec::new();
    for (i, technology) in passive
        .each(PassiveParam::Technology)
        .into_iter()
        .enumerate()
    {
        let Some(technology) = technology else {
            continue;
        };
        if technology.technology() != Some(Technology::AlWet) {
            continue;
        }
        let limit = limits.get(i).copied().flatten();
        let below = limit
            .and_then(|s| Some((s, s.value().number()?)))
            .filter(|(_, min)| coldest < *min);
        // The ratio at the coldest given temperature that the product reaches: the true one is no lower
        let ratio = ratios.iter().find_map(|(at, each)| {
            let stated = each.get(i).copied().flatten()?;
            (coldest <= *at).then_some((stated, stated.value().number()?, *at))
        });
        let (stated, weakness) = if let Some((stated, min)) = below {
            (stated, Weakness::NotSpecified(min))
        } else if let Some((stated, ratio, at)) =
            ratio.filter(|(_, ratio, _)| *ratio > cx.param(&META, "impedance_ratio"))
        {
            (stated, Weakness::Impedance { ratio, at })
        } else {
            continue;
        };
        let code = order_code(cx, part, stated)
            .map_or_else(|| cx.values().get(part).text.clone(), str::to_owned);
        out.push(Cold {
            code,
            weakness,
            source: stated.fact.source.clone(),
            parts: BTreeSet::new(),
        });
    }
    out
}

fn finding(cx: &Ctx, cold: &Cold, coldest: f64) -> Finding {
    let who = designators(cx, cold.parts.iter().copied());
    let code = &cold.code;
    let project = Provenance::ProjectFile {
        file: cx.config().file.clone().unwrap_or_default(),
        key: "intent.ambient".to_owned(),
    };
    let f = cx
        .finding(&META)
        .parts(cold.parts.iter().copied())
        .key(code.clone())
        .fact("coldest ambient", format!("{coldest} °C"), project)
        .input("ambient.min", coldest)
        .input("code", code);
    let f = match cold.weakness {
        Weakness::NotSpecified(min) => f
            .message(format!(
                "{who} {code} is a wet aluminium capacitor specified down to {min} °C, and the product works down to {coldest} °C: below that nothing says what is left of its capacitance"
            ))
            .fact(
                format!("{code} lowest temperature"),
                format!("{min} °C"),
                cold.source.clone(),
            )
            .input("temperature_min", min),
        Weakness::Impedance { ratio, at } => {
            let most = cx.param(&META, "impedance_ratio");
            f.message(format!(
                "{who} {code} is a wet aluminium capacitor whose impedance rises up to {ratio} times at {at} °C, and the product works down to {coldest} °C: it filters and holds the supply that much worse at a cold start"
            ))
            .fact(
                format!("{code} impedance at {at} °C over that at 20 °C"),
                format!("up to {ratio}"),
                cold.source.clone(),
            )
            .fact(
                "largest impedance ratio",
                most,
                assumed(cx, &META, "impedance_ratio"),
            )
            .input("ratio", ratio)
            .input("impedance_ratio", most)
        }
    };
    f.fix("a series made for low temperatures, a polymer or hybrid aluminium capacitor, or ceramic ones where the value allows")
        .build()
}

inventory::submit!(Registered(&Pas14));

#[cfg(test)]
mod tests {
    #[test]
    fn wet_electrolytics_in_the_cold() {
        // Down to -40 °C: C2 and C3 are one 10 V part whose impedance rises 8 times. Right: C4 (35 V: 3 times), C5
        // (a tantalum), C6 (nothing says what it is), C7 (an 8 times part that serves no supply)
        let found = crate::testing::fingerprints(&super::Pas14, "pas-14_cold_electrolytics");
        assert_eq!(found, ["PAS-14:part C2|part C3"], "{found:?}");
    }

    #[test]
    fn below_the_lowest_temperature() {
        let name = "pas-14_cold_electrolytics";
        let mut opts = crate::testing::with_project(name);
        opts.config.intent.ambient = Some((-50.0, 60.0));
        let found = crate::testing::fingerprints_with(&super::Pas14, name, &opts);
        assert_eq!(
            found,
            ["PAS-14:part C2|part C3", "PAS-14:part C4"],
            "{found:?}"
        );
    }
}
