//! `RATE-26` Electrolytic capacitor lifetime at the board's temperature below the product's life

use super::rate_25::{Overload, Power, bank, overloads};
use crate::losses::{about, assumed, hottest_ambient};
use crate::meta::*;
use crate::pas::paspower_circuit::{OutputCaps, order_code};
use crate::{Ctx, Finding};
use erc_analysis::passive_tech::Passive;
use erc_analysis::value::format_si;
use erc_model::passive::{PassiveParam, Technology};
use erc_model::{PartId, Provenance, Unit};
use std::collections::BTreeMap;

pub struct Rate26;

static META: CheckMeta = CheckMeta {
    id: "RATE-26",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::PassiveTech,
        Need::Project("intent.ambient"),
        Need::Project("intent.life_years"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "ripple_rise",
            default: 5.0,
            unit: "K",
            doc: "how much hotter its rated ripple current makes the core of a wet electrolytic (Nichicon CAT.8101C section 2-9-5)",
            choices: &[],
        },
        Param {
            name: "hours_per_year",
            default: 8766.0,
            unit: "h",
            doc: "how long the product is on in a year; the default is all the time",
            choices: &[],
        },
        Param {
            name: "max_years",
            default: 15.0,
            unit: "years",
            doc: "the longest life that the makers let the formula give, whatever the temperature (Vishay 90017)",
            choices: &[],
        },
    ],
};

/// The rated life of an electrolytic
#[derive(Clone, Copy, Debug)]
struct Rated {
    technology: Technology,
    hours: f64,
    celsius: f64,
}

impl Rated {
    /// The life at another core temperature, h: twice for each 10 K less in a wet capacitor, ten times for each 20 K
    /// in one with a conductive polymer (Würth SN008a, equations 1 and 2). `None` for another technology.
    fn at(self, celsius: f64) -> Option<f64> {
        let cooler = self.celsius - celsius;
        let factor = match self.technology {
            Technology::AlWet => 2f64.powf(cooler / 10.0),
            Technology::AlPolymer | Technology::AlHybrid => 10f64.powf(cooler / 20.0),
            _ => return None,
        };
        Some(self.hours * factor)
    }

    /// Whether the maker's formula adds the heat of the ripple current; for a conductive polymer it does not
    fn counts_ripple(self) -> bool {
        self.technology == Technology::AlWet
    }
}

/// The ripple current of each capacitor of a converter whose load the project states, by its label
fn ripples(cx: &Ctx) -> BTreeMap<String, Overload> {
    let mut out: BTreeMap<String, Overload> = BTreeMap::new();
    for power in cx
        .power_tree()
        .converters
        .iter()
        .filter_map(|c| Power::of(cx, c))
    {
        for side in power.sides() {
            let Some(caps) = OutputCaps::of(cx, side.net, 0.0) else {
                continue;
            };
            let Some(bank) = bank(cx, &caps) else {
                continue;
            };
            for found in caps
                .direct
                .iter()
                .flat_map(|part| overloads(cx, &power, &side, &bank, *part, 0.0))
            {
                let known = out.get(&found.label);
                if known.is_none_or(|k| k.amperes < found.amperes) {
                    out.insert(found.label.clone(), found);
                }
            }
        }
    }
    out
}

/// An order code that wears out too early
struct Short<'c> {
    label: String,
    rated: Rated,
    core: f64,
    years: f64,
    source: Provenance,
    ripple: Option<&'c Overload>,
}

/// What the project asks for
struct Wanted {
    years: f64,
    ambient: f64,
    source: Provenance,
}

fn shorts<'c>(
    cx: &Ctx,
    part: PartId,
    passive: &Passive,
    wanted: &Wanted,
    ripples: &'c BTreeMap<String, Overload>,
) -> Vec<Short<'c>> {
    let name = &cx.board().part(part).designator;
    let [rise, hours, most] =
        ["ripple_rise", "hours_per_year", "max_years"].map(|p| cx.param(&META, p));
    let lives = passive.each(PassiveParam::Lifetime);
    let temperatures = passive.each(PassiveParam::TemperatureMax);
    let kinds = passive.each(PassiveParam::Technology);
    lives
        .into_iter()
        .zip(temperatures)
        .zip(kinds)
        .filter_map(|((life, temperature), kind)| {
            let life = life?;
            // A life holds for the temperature of the same source alone
            let temperature = temperature.filter(|t| t.from == life.from)?;
            let rated = Rated {
                technology: kind?.technology()?,
                hours: life.value().number()?,
                celsius: temperature.value().number()?,
            };
            let label = order_code(cx, part, life)
                .map_or_else(|| name.clone(), |code| format!("{name} {code}"));
            let ripple = ripples.get(&label).filter(|_| rated.counts_ripple());
            let heat = ripple.map_or(0.0, |r| rise * (r.amperes / r.rated).powi(2));
            let core = wanted.ambient + heat;
            let years = (rated.at(core)? / hours).min(most);
            (years < wanted.years).then(|| Short {
                label,
                rated,
                core,
                years,
                source: life.fact.source.clone(),
                ripple,
            })
        })
        .collect()
}

fn judge(
    cx: &Ctx,
    part: PartId,
    wanted: &Wanted,
    ripples: &BTreeMap<String, Overload>,
) -> Option<Finding> {
    let short = shorts(cx, part, cx.passive_tech().get(part)?, wanted, ripples);
    if short.is_empty() {
        return None;
    }
    let each: Vec<String> = short
        .iter()
        .map(|s| {
            format!(
                "{} lasts about {:.1} years at a core temperature of {:.0} °C ({} h at {} °C)",
                s.label, s.years, s.core, s.rated.hours, s.rated.celsius
            )
        })
        .collect();
    let file = cx.config().file.clone().unwrap_or_default();
    let mut f = cx
        .finding(&META)
        .part(part)
        .message(format!(
            "{}, less than the {} years of the product",
            each.join("; "),
            wanted.years
        ))
        .fact(
            "product life",
            format!("{} years", wanted.years),
            Provenance::ProjectFile {
                file,
                key: "intent.life_years".to_owned(),
            },
        )
        .fact(
            "ambient",
            format!("{} °C", wanted.ambient),
            wanted.source.clone(),
        )
        .fact(
            "hours_per_year",
            format!("{} h", cx.param(&META, "hours_per_year")),
            assumed(cx, &META, "hours_per_year"),
        )
        .input("life_years", wanted.years)
        .input("ambient.max", wanted.ambient)
        .input("max_years", cx.param(&META, "max_years"));
    if short.iter().any(|s| s.ripple.is_some()) {
        f = f.fact(
            "ripple_rise",
            format!("{} K", cx.param(&META, "ripple_rise")),
            assumed(cx, &META, "ripple_rise"),
        );
    }
    for s in short {
        let label = s.label;
        f = f
            .fact(
                format!("{label} rated life"),
                format!("{} h at {} °C", s.rated.hours, s.rated.celsius),
                s.source,
            )
            .input(format!("{label} lifetime"), s.rated.hours)
            .input(format!("{label} temperature_max"), s.rated.celsius);
        if let Some(r) = s.ripple {
            f = f
                .fact(
                    format!("{label} rated ripple current"),
                    format!(
                        "{}, and it carries about {}",
                        format_si(r.rated, Unit::Ampere),
                        about(r.amperes, Unit::Ampere)
                    ),
                    r.source.clone(),
                )
                .input(format!("{label} ripple"), r.amperes / r.rated);
        }
    }
    Some(
        f.fix("a series with a longer life or a higher temperature, a polymer or ceramic capacitor, or a cooler place and less ripple current")
            .build(),
    )
}

impl Check for Rate26 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted aluminium electrolytic with a known rated life: that life at the hottest ambient, for a wet one
    /// with the heat of its ripple current where `RATE-25` can tell it, against the life of the product
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let (Some((ambient, source)), Some(years)) =
            (hottest_ambient(cx), cx.config().intent.life_years)
        else {
            return Vec::new();
        };
        let wanted = Wanted {
            years,
            ambient,
            source,
        };
        let ripples = ripples(cx);
        cx.view()
            .fitted_components()
            .filter(|p| cx.classes().get(*p).is_capacitor())
            .filter_map(|p| judge(cx, p, &wanted, &ripples))
            .collect()
    }
}

inventory::submit!(Registered(&Rate26));

#[cfg(test)]
mod tests {
    use super::{Rate26, Rated};
    use crate::RunOptions;
    use crate::testing::{fingerprints_with, with_lock, with_project};
    use erc_model::passive::Technology;

    const SCH: &str = "rate-26_electrolytic_life";

    /// The project file and the parts snapshot beside the sheet
    fn options() -> RunOptions {
        RunOptions {
            parts: with_lock(SCH).parts,
            ..with_project(SCH)
        }
    }

    #[test]
    fn lives_below_the_products() {
        // 10 years at 45 °C. C1: 1000 h at 105 °C are 7.3 years. C3: 2000 h at 105 °C, 14.6 years without its ripple
        // current, which is twice the rated one. Right: C2 (5000 h), C4 (polymer, 1000 h), C5 (ceramic)
        let found = fingerprints_with(&Rate26, SCH, &options());
        assert_eq!(found, ["RATE-26:part C1", "RATE-26:part C3"], "{found:?}");
    }

    #[test]
    fn a_product_that_is_mostly_off() {
        let mut opts = options();
        opts.config.intent.life_years = Some(2.0);
        assert!(fingerprints_with(&Rate26, SCH, &opts).is_empty());
    }

    #[test]
    fn life_by_temperature() {
        let life = |technology, celsius| {
            Rated {
                technology,
                hours: 2000.0,
                celsius: 105.0,
            }
            .at(celsius)
        };
        assert_eq!(life(Technology::AlWet, 75.0), Some(16000.0));
        assert_eq!(life(Technology::AlWet, 115.0), Some(1000.0));
        assert_eq!(life(Technology::AlPolymer, 65.0), Some(200_000.0));
        assert_eq!(life(Technology::Film, 65.0), None);
    }
}
