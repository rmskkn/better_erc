//! `PAS-39` Iron-powder inductor run hot: thermal ageing

use super::pas_31::{Core, Power};
use super::paspower_circuit::order_code;
use crate::losses::{about, datasheet, hottest_ambient};
use crate::meta::*;
use crate::rate::rate_28::{Load, load};
use crate::{Ctx, Finding};
use erc_analysis::passive_tech::Stated;
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::passive::PassiveParam;
use erc_model::{PartClass, PartId, Provenance, Unit};

pub struct Pas39;

static META: CheckMeta = CheckMeta {
    id: "PAS-39",
    category: "PAS",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PassiveTech,
        Need::PartDb,
        Need::Project("intent.ambient"),
        Need::Project("intent.life_years"),
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_temperature",
        default: 100.0,
        unit: "°C",
        doc: "the highest core temperature of an iron-powder inductor over the product's life",
        choices: &[],
    }],
};

/// The heat of the winding, as the rated heating current and its temperature rise give it
struct Copper<'c> {
    irms: (&'c Stated, f64),
    rise: (&'c Stated, f64),
    kelvin: f64,
}

/// The heat of the core by its maker's loss figures
struct Iron<'c> {
    watts: f64,
    limit: (&'c Figure, f64),
    kelvin: f64,
}

fn iron<'c>(cx: &'c Ctx, inductor: PartId) -> Option<Iron<'c>> {
    let power = cx
        .power_tree()
        .converters
        .iter()
        .filter_map(|c| Power::of(cx, c))
        .find(|p| p.coil.part == inductor)?;
    let core = Core::of(cx, inductor)?;
    let watts = core.watts(power.frequency.hertz, power.ripple);
    Some(Iron {
        watts,
        limit: core.limit,
        kelvin: 40.0 * watts / core.limit.1,
    })
}

/// An order code whose core gets too hot
struct Hot<'c> {
    label: String,
    celsius: f64,
    material: &'c Stated,
    copper: Option<Copper<'c>>,
}

fn hot<'c>(cx: &'c Ctx, part: PartId, load: Option<&Load>, base: f64) -> Vec<Hot<'c>> {
    let Some(passive) = cx.passive_tech().get(part) else {
        return Vec::new();
    };
    let name = &cx.board().part(part).designator;
    let most = cx.param(&META, "max_temperature");
    let ages = passive.each(PassiveParam::ThermalAgeing);
    let currents = passive.each(PassiveParam::Irms);
    let rises = passive.each(PassiveParam::IrmsRise);
    passive
        .each(PassiveParam::Core)
        .into_iter()
        .zip(ages)
        .zip(currents.into_iter().zip(rises))
        .filter_map(|((core, ages), (irms, rise))| {
            let material = match ages.map(|s| (s, s.value().flag())) {
                Some((_, Some(false))) => return None,
                Some((stated, Some(true))) => stated,
                _ => core.filter(|c| c.value().word() == Some("powder_iron"))?,
            };
            let copper = || {
                let (irms, rise) = (irms?, rise?);
                let rated = irms.value().number().filter(|a| *a > 0.0)?;
                let kelvin = rise.value().number()?;
                // A rise holds for the current of the same source alone
                (irms.from == rise.from).then_some(())?;
                Some(Copper {
                    irms: (irms, rated),
                    rise: (rise, kelvin),
                    kelvin: kelvin * (load?.amperes / rated).powi(2),
                })
            };
            let copper = copper();
            let celsius = base + copper.as_ref().map_or(0.0, |c| c.kelvin);
            (celsius > most).then(|| Hot {
                label: order_code(cx, part, material)
                    .map_or_else(|| name.clone(), |code| format!("{name} {code}")),
                celsius,
                material,
                copper,
            })
        })
        .collect()
}

fn judge(cx: &Ctx, part: PartId, ambient: &(f64, Provenance), years: f64) -> Option<Finding> {
    let load = load(cx, part);
    let iron = iron(cx, part);
    let base = ambient.0 + iron.as_ref().map_or(0.0, |i| i.kelvin);
    let hot = hot(cx, part, load.as_ref(), base);
    if hot.is_empty() {
        return None;
    }
    let most = cx.param(&META, "max_temperature");
    let each: Vec<String> = hot
        .iter()
        .map(|h| format!("the core of {} gets to about {:.0} °C", h.label, h.celsius))
        .collect();
    let mut f = cx
        .finding(&META)
        .part(part)
        .message(format!(
            "{} at {} °C ambient, over {most} °C: iron powder with an organic binder ages at that temperature, and in {years} years its core loss rises for good",
            each.join("; "),
            ambient.0
        ))
        .fact("ambient", format!("{} °C", ambient.0), ambient.1.clone())
        .fact(
            "product life",
            format!("{years} years"),
            Provenance::ProjectFile {
                file: cx.config().file.clone().unwrap_or_default(),
                key: "intent.life_years".to_owned(),
            },
        )
        .fact(
            "max_temperature",
            format!("{most} °C"),
            cx.param_source(&META, "max_temperature"),
        )
        .input("ambient.max", ambient.0)
        .input("life_years", years);
    if let Some(iron) = iron {
        f = f
            .fact(
                "total loss for 40 K",
                format!(
                    "{}, and the core loses about {}",
                    format_si(iron.limit.1, Unit::Watt),
                    about(iron.watts, Unit::Watt)
                ),
                datasheet(iron.limit.0),
            )
            .input("core_rise", iron.kelvin);
    }
    let carries = hot.iter().any(|h| h.copper.is_some());
    for h in hot {
        let label = h.label;
        let what = if h.material.value().word().is_some() {
            "iron powder"
        } else {
            "ages with heat"
        };
        f = f.fact(
            format!("{label} core"),
            what,
            h.material.fact.source.clone(),
        );
        if let Some(c) = h.copper {
            f = f
                .fact(
                    format!("{label} heating current"),
                    format_si(c.irms.1, Unit::Ampere),
                    c.irms.0.fact.source.clone(),
                )
                .fact(
                    format!("{label} temperature rise at that current"),
                    format!("{} K", c.rise.1),
                    c.rise.0.fact.source.clone(),
                )
                .input(format!("{label} irms"), c.irms.1)
                .input(format!("{label} irms_rise"), c.rise.1);
        }
    }
    if let Some(load) = load.filter(|_| carries) {
        f = load.stated.state(cx, f);
    }
    Some(
        f.fix("an inductor with a ferrite core or one whose maker states no thermal ageing, a larger one with less loss, or a cooler place")
            .build(),
    )
}

impl Check for Pas39 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted inductor with an iron-powder core: its temperature from the hottest ambient, the winding's heat at
    /// the current the project states and the core's loss where its maker gives figures, each left out if not known
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let (Some(ambient), Some(years)) = (hottest_ambient(cx), cx.config().intent.life_years)
        else {
            return Vec::new();
        };
        cx.view()
            .fitted_components()
            .filter(|p| cx.classes().get(*p) == PartClass::Inductor)
            .filter_map(|p| judge(cx, p, &ambient, years))
            .collect()
    }
}

inventory::submit!(Registered(&Pas39));

#[cfg(test)]
mod tests {
    use crate::RunOptions;
    use crate::testing::{fingerprints_with, with_lock, with_project};

    #[test]
    fn iron_powder_run_hot() {
        // 70 °C ambient. L1: 40 K at 4 A on a part rated 4 A. Right: L2 (6.5 A part), L3 (no iron powder known), L4
        // (its maker states no ageing), L5 (no stated current: 70 °C at least)
        let sheet = "pas-39_thermal_ageing";
        let opts = RunOptions {
            parts: with_lock(sheet).parts,
            ..with_project(sheet)
        };
        let found = fingerprints_with(&super::Pas39, sheet, &opts);
        assert_eq!(found, ["PAS-39:part L1"], "{found:?}");
    }
}
