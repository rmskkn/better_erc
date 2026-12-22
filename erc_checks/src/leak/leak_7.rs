//! `LEAK-7` Battery measurement divider always connected

use super::battery::{battery_rails, nets_along};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::access::series_neighbours;
use erc_analysis::graph::{net_pins, series_paths};
use erc_analysis::pin_name::{PinFunction, functions};
use erc_analysis::value::format_si;
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Leak7;

static META: CheckMeta = CheckMeta {
    id: "LEAK-7",
    category: "LEAK",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values, Need::Rails],
    overlaps: &["LEAK-1"],
    params: &[
        Param {
            name: "min_resistance",
            default: 1e6,
            unit: "ohm",
            doc: "the total resistance from which a divider may stay on the battery",
            choices: &[],
        },
        Param {
            name: "max_chain",
            default: 3.0,
            unit: "",
            doc: "the most resistors in series followed from a battery rail to a ground",
            choices: &[],
        },
    ],
};

/// Whether a pin name states an ADC input: `ADC1`, `PA0/ADC1_IN0`, `AIN3`, `AN5`, `ANALOG_IN`
fn adc_name(name: &str) -> bool {
    name.to_uppercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| {
            let base = word.trim_end_matches(|c: char| c.is_ascii_digit());
            matches!(base, "ADC" | "AIN" | "ANALOG") || (base == "AN" && base.len() < word.len())
        })
}

/// Whether a pin can measure the tap: one of a fitted IC named as an ADC input, by its name or its chosen
/// alternate, or an IO pin of an MCU that is no reset or enable
fn measures(cx: &Ctx, pin: PinId) -> bool {
    let p = cx.board().pin(pin);
    let class = cx.classes().get(p.part);
    if !cx.fitted(p.part) || !class.is_ic() {
        return false;
    }
    let io = matches!(class, PartClass::Mcu | PartClass::Soc)
        && p.etype.get() == Some(&EcadPinType::Bidirectional)
        && !functions(&p.name)
            .iter()
            .any(|f| matches!(f.function, PinFunction::Reset | PinFunction::Enable));
    io || adc_name(&p.name) || p.alt.as_deref().is_some_and(adc_name)
}

/// The measuring pins on the taps or one series part away
fn readers(cx: &Ctx, taps: &[NetId], rails: &BTreeMap<NetId, Vec<PartId>>) -> Vec<PinId> {
    let b = cx.board();
    let mut nets: BTreeSet<NetId> = taps.iter().copied().collect();
    for tap in taps {
        nets.extend(
            series_neighbours(cx.view(), cx.classes(), cx.power(), *tap)
                .into_iter()
                .map(|(_, n)| n)
                .filter(|n| !rails.contains_key(n)),
        );
    }
    nets.iter()
        .flat_map(|n| net_pins(b, *n))
        .filter(|p| measures(cx, *p))
        .collect()
}

/// The severity `LEAK-1` gives a divider drawing `amps`, when it reports one: `LEAK-7` takes the place of its
/// finding on the same divider and keeps its weight
fn rail_divider_severity(cx: &Ctx, amps: f64) -> Option<Severity> {
    let meta = check("LEAK-1")?.meta();
    let reported = !cx.config().disabled.contains(meta.id) && amps > cx.param(meta, "max_current");
    reported.then(|| cx.severity(meta))
}

impl Check for Leak7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Chains of two or more fitted resistors from a battery rail ([`battery_rails`]) to a ground, below
    /// `min_resistance` in total, with a pin that measures on a tap or one series part away. The subjects are those
    /// of `LEAK-1`, whose finding on the same divider folds into this one.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let values = cx.values();
        let min_resistance = cx.param(&META, "min_resistance");
        let max_chain = cx.param(&META, "max_chain") as usize;
        let rails = battery_rails(cx);
        let resistor = |p: PartId| {
            cx.fitted(p) && cx.classes().get(p).is_resistor() && values.get(p).value.is_some()
        };
        let node = |n: NetId| {
            !power.is_power_net(n) && !power.switching_nodes.contains(&n) && !rails.contains_key(&n)
        };
        let mut out = Vec::new();
        for (rail, way) in &rails {
            for path in series_paths(b, *rail, &resistor, &node, max_chain) {
                if path.parts.len() < 2 || !power.is_ground(path.end) {
                    continue;
                }
                let ohms: f64 = path.parts.iter().filter_map(|p| values.get(*p).value).sum();
                if ohms <= 0.0 || ohms >= min_resistance {
                    continue;
                }
                let nets = nets_along(cx, *rail, &path.parts);
                let pins = readers(cx, &nets[..nets.len().saturating_sub(1)], &rails);
                if pins.is_empty() {
                    continue;
                }
                let mut f = cx
                    .finding(&META)
                    .net(*rail)
                    .parts(path.parts.iter().copied())
                    .related_pins(pins.iter().copied())
                    .related_parts(way.iter().copied())
                    .related_nets([path.end])
                    .fact(
                        "divider resistance",
                        format_si(ohms, Unit::Ohm),
                        Provenance::Derived {
                            rule: "the Value fields along the chain, in series".into(),
                        },
                    )
                    .fact(
                        "min_resistance",
                        format_si(min_resistance, Unit::Ohm),
                        cx.param_source(&META, "min_resistance"),
                    );
                let mut draws = "drains the battery".to_owned();
                if let Some(volts) = power.rails.get(rail).and_then(|r| r.voltage.resolve()) {
                    let amps = volts.value.abs() / ohms;
                    draws = format!("draws {}", format_si(amps, Unit::Ampere));
                    f = f.fact(
                        "rail voltage",
                        format_si(volts.value, Unit::Volt),
                        volts.source.clone(),
                    );
                    if let Some(severity) = rail_divider_severity(cx, amps) {
                        f = f.severity(severity);
                    }
                }
                out.push(
                    f.message(format!(
                        "divider {} ({}) from {} to {} for {} {draws} all the time, not only while it is read",
                        designators(cx, path.parts.iter().copied()),
                        format_si(ohms, Unit::Ohm),
                        b.net(*rail).name,
                        b.net(path.end).name,
                        pin_list(cx, &pins),
                    ))
                    .fix("switch the top of the divider with a PMOS driven from an IO pin, or go to 1-10 MΩ with a capacitor at the tap for the ADC's sampling charge")
                    .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Leak7));

#[cfg(test)]
mod tests {
    use super::super::leak_1::Leak1;
    use super::{Leak7, adc_name};
    use crate::meta::{Check, Severity};
    use crate::testing::{design, fingerprints, with_project};

    const SCHEMATIC: &str = "leak-7_battery_dividers";

    #[test]
    fn adc_names() {
        for n in ["ADC1", "PA0/ADC1_IN0", "AIN3", "AN5", "ANALOG_IN"] {
            assert!(adc_name(n), "{n}");
        }
        for n in ["PA0", "AN", "ANT", "VDDA", "EN", "SDA"] {
            assert!(!adc_name(n), "{n}");
        }
    }

    #[test]
    fn dividers_on_the_battery() {
        // R1 and R2 at an IO pin, R3 and R4 read through R5; quiet: R6 and R7 (4.4 MΩ), R8 and R9 (switched), R10 and
        // R11 (nothing measures the tap), R12 and R13 (a regulated rail)
        let found = fingerprints(&Leak7, SCHEMATIC);
        assert_eq!(
            found,
            [
                "LEAK-7:net +BATT|part R1|part R2",
                "LEAK-7:net +BATT|part R3|part R4"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn one_finding_for_one_divider() {
        let checks: [&'static dyn Check; 2] = [&Leak1, &Leak7];
        let report =
            crate::run_with(&checks, &design(SCHEMATIC), &with_project(SCHEMATIC)).unwrap();
        let on = |part: &str| -> Vec<_> {
            report
                .findings
                .iter()
                .filter(|f| f.subjects.iter().any(|s| s.name == part))
                .map(|f| (f.check.as_str(), f.severity, f.also.clone()))
                .collect()
        };
        assert_eq!(on("R1"), [("LEAK-7", Severity::Suggestion, vec![])]);
        assert_eq!(
            on("R3"),
            [("LEAK-7", Severity::Warning, vec!["LEAK-1".to_owned()])]
        );
    }
}
