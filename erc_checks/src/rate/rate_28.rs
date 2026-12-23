//! `RATE-28` Inductor current above its heating (Irms) rating, or an inductor hotter than it may get

use crate::component::{SAME_REL, fitted_sorted};
use crate::losses::{Stated, about, hottest_ambient, output_current, series_current};
use crate::meta::*;
use crate::pas::paspower_circuit::order_code;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::calc::ripple::{Stage, Topology};
use erc_analysis::conduction::Element;
use erc_analysis::passive_tech::Stated as Fact;
use erc_analysis::power_tree::ConverterKind;
use erc_analysis::value::format_si;
use erc_model::passive::PassiveParam;
use erc_model::{PartClass, PartId, Provenance, Unit};

pub struct Rate28;

static META: CheckMeta = CheckMeta {
    id: "RATE-28",
    category: "RATE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PassiveTech,
        Need::Project("nets.current"),
    ],
    overlaps: &["RATE-15"],
    params: &[],
};

/// The derating key of a heating current
const DERATING: &str = "inductor_irms";

impl Check for Rate28 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each inductor of a step-down or step-up converter, or in series with a supply, whose current the project
    /// states: each order code's heating current against that current with `derating.inductor_irms`, and the
    /// temperature the current gives it at the hottest ambient against the highest it may have
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        fitted_sorted(cx)
            .into_iter()
            .filter(|p| cx.classes().get(*p) == PartClass::Inductor)
            .filter_map(|p| judge(cx, p))
            .collect()
    }
}

/// The direct current through an inductor. Its ripple comes on top, so the RMS current is at least this.
pub(crate) struct Load {
    pub amperes: f64,
    pub stated: Stated,
    /// The converter it belongs to with the voltages that turn an output current into this one
    boost: Option<Boost>,
}

pub(crate) struct Boost {
    part: PartId,
    volts: [(erc_model::NetId, f64, Provenance); 2],
}

pub(crate) fn load(cx: &Ctx, inductor: PartId) -> Option<Load> {
    let edge = cx
        .conduction()
        .edges
        .iter()
        .find(|e| e.part == inductor && e.element == Element::Inductor)?;
    let tree = cx.power_tree();
    let converter = tree
        .converters
        .iter()
        .find(|c| c.switch_node.is_some_and(|n| n == edge.a || n == edge.b));
    let Some(c) = converter else {
        let stated = series_current(cx, inductor)?.stated;
        return Some(Load {
            amperes: stated.amperes,
            stated,
            boost: None,
        });
    };
    let inductors = cx
        .conduction()
        .edges_at(c.switch_node?)
        .filter(|e| e.element == Element::Inductor);
    // Several share the current
    if inductors.count() != 1 {
        return None;
    }
    let output = c.output?;
    let stated = output_current(cx, c.part, output)?;
    match c.kind {
        ConverterKind::Buck => Some(Load {
            amperes: stated.amperes,
            stated,
            boost: None,
        }),
        ConverterKind::Boost => {
            let input = c.power_input?;
            let (from, made) = (tree.voltage(input)?, tree.voltage(output)?);
            let (low, out) = (from.value.0.min, made.value.0.nominal);
            let stage = Stage::of(Topology::Boost, low, out, stated.amperes)?;
            Some(Load {
                amperes: stage.inductor_mean(),
                stated,
                boost: Some(Boost {
                    part: c.part,
                    volts: [
                        (input, low, from.source.clone()),
                        (output, out, made.source.clone()),
                    ],
                }),
            })
        }
        _ => None,
    }
}

/// An order code that the current heats too much
struct Short {
    /// `L1`, `L1 SRP7050TA-560M`
    label: String,
    irms: f64,
    source: Provenance,
    /// Less than the current asks for
    over: bool,
    heat: Option<Heat>,
}

/// What the current does to the temperature
struct Heat {
    ambient: f64,
    ambient_source: Provenance,
    /// The rise at the rated current, K
    rise: f64,
    rise_source: Provenance,
    reached: f64,
    limit: f64,
    limit_source: Provenance,
}

impl Heat {
    fn of(cx: &Ctx, share: f64, rise: &Fact, limit: &Fact) -> Option<Heat> {
        let (ambient, ambient_source) = hottest_ambient(cx)?;
        let kelvin = rise.value().number()?;
        Some(Heat {
            ambient,
            ambient_source,
            rise: kelvin,
            rise_source: rise.fact.source.clone(),
            reached: ambient + kelvin * share * share,
            limit: limit.value().number()?,
            limit_source: limit.fact.source.clone(),
        })
    }
}

fn shorts(cx: &Ctx, inductor: PartId, amperes: f64, factor: f64) -> Vec<Short> {
    let Some(passive) = cx.passive_tech().get(inductor) else {
        return Vec::new();
    };
    let name = &cx.board().part(inductor).designator;
    let rises = passive.each(PassiveParam::IrmsRise);
    let limits = passive.each(PassiveParam::TemperatureMax);
    passive
        .each(PassiveParam::Irms)
        .into_iter()
        .zip(rises)
        .zip(limits)
        .filter_map(|((irms, rise), limit)| {
            let stated = irms?;
            let rated = stated.value().number().filter(|a| *a > 0.0)?;
            // A rise holds for the current of the same source alone
            let heat = rise
                .filter(|r| r.from == stated.from)
                .zip(limit)
                .and_then(|(rise, limit)| Heat::of(cx, amperes / rated, rise, limit))
                .filter(|h| h.reached > h.limit);
            let over = rated < amperes * factor * (1.0 - SAME_REL);
            (over || heat.is_some()).then(|| Short {
                label: order_code(cx, inductor, stated)
                    .map_or_else(|| name.clone(), |code| format!("{name} {code}")),
                irms: rated,
                source: stated.fact.source.clone(),
                over,
                heat,
            })
        })
        .collect()
}

fn judge(cx: &Ctx, inductor: PartId) -> Option<Finding> {
    let load = load(cx, inductor)?;
    let factor = cx
        .derating()
        .get(DERATING)
        .expect("inductor_irms is a derating key");
    let short = shorts(cx, inductor, load.amperes, factor);
    if short.is_empty() {
        return None;
    }
    let b = cx.board();
    let name = &b.part(inductor).designator;
    let amperes = about(load.amperes, Unit::Ampere);
    let from = match &load.boost {
        Some(boost) => format!(
            "at least {amperes} for the {} that {} makes from {}",
            load.stated.describe(cx),
            b.part(boost.part).designator,
            b.net(boost.volts[0].0).name,
        ),
        None => format!("the {}", load.stated.describe(cx)),
    };
    let misses: Vec<String> = short
        .iter()
        .map(|s| {
            let mut words = Vec::new();
            if s.over {
                words.push(format!(
                    "{} is rated for {} of heating current, less than {factor} times that",
                    s.label,
                    format_si(s.irms, Unit::Ampere)
                ));
            }
            if let Some(h) = &s.heat {
                words.push(format!(
                    "{} gets to about {:.0} °C at {} °C ambient and may have {} °C",
                    s.label, h.reached, h.ambient, h.limit
                ));
            }
            and_list(&words)
        })
        .collect();
    let mut f = cx
        .finding(&META)
        .part(inductor)
        .message(format!("{name} carries {from}: {}", misses.join("; ")))
        .fact(
            format!("derating.{DERATING}"),
            factor,
            cx.derating().source(DERATING),
        )
        .input(format!("derating.{DERATING}"), factor);
    if let Some(boost) = load.boost {
        f = f.related_parts([boost.part]);
        for (net, volts, source) in boost.volts {
            let rail = &b.net(net).name;
            f = f
                .related_nets([net])
                .fact(
                    format!("{rail} voltage"),
                    format_si(volts, Unit::Volt),
                    source,
                )
                .input(format!("net {rail}"), volts);
        }
    }
    for s in short {
        let label = s.label;
        f = f
            .fact(
                format!("{label} heating current"),
                format_si(s.irms, Unit::Ampere),
                s.source,
            )
            .input(format!("{label} irms"), s.irms);
        if let Some(h) = s.heat {
            f = f
                .fact(
                    format!("{label} temperature rise at that current"),
                    format!("{} K", h.rise),
                    h.rise_source,
                )
                .fact(
                    format!("{label} highest temperature"),
                    format!("{} °C", h.limit),
                    h.limit_source,
                )
                .fact("ambient", format!("{} °C", h.ambient), h.ambient_source)
                .input(format!("{label} irms_rise"), h.rise)
                .input(format!("{label} temperature_max"), h.limit)
                .input("ambient.max", h.ambient);
        }
    }
    Some(
        load.stated
            .state(cx, f)
            .fix("an inductor with less DC resistance and a higher heating current, a larger case, or less current")
            .build(),
    )
}

inventory::submit!(Registered(&Rate28));

#[cfg(test)]
mod tests {
    use super::Rate28;
    use crate::testing::{fingerprints, fingerprints_with, with_project};

    const SCH: &str = "rate-28_inductor_heating";

    #[test]
    fn heating_currents() {
        // L1 carries 2 A on a 1.6 A part; L3 at least 2 A for 1 A stepped up from 12 V to 24 V, on a 1.9 A part; L5
        // filters a supply of 2 A on a 1.2 A part. Right or not judged: L2 (1.5 A on a 2 A part), L4 (no stated
        // current), L6 (no heating current known)
        let found = fingerprints(&Rate28, SCH);
        assert_eq!(
            found,
            ["RATE-28:part L1", "RATE-28:part L3", "RATE-28:part L5"],
            "{found:?}"
        );
    }

    #[test]
    fn hotter_than_it_may_get() {
        // L2 gets 22.5 K hotter than its surroundings and may have 150 °C
        let mut opts = with_project(SCH);
        opts.config.intent.ambient = Some((-40.0, 130.0));
        let found = fingerprints_with(&Rate28, SCH, &opts);
        assert!(found.contains(&"RATE-28:part L2".to_owned()), "{found:?}");
        opts.config.intent.ambient = Some((-40.0, 125.0));
        let found = fingerprints_with(&Rate28, SCH, &opts);
        assert!(!found.contains(&"RATE-28:part L2".to_owned()), "{found:?}");
    }
}
