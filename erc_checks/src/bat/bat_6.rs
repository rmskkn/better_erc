//! `BAT-6` Regulator or boost running from a battery without undervoltage lockout

use super::lithium::{Pack, Protection, packs, wired};
use super::pin_net::held;
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_analysis::value::format_si;
use erc_model::part_data::{Figure, Level};
use erc_model::{Fact, NetId, PartId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Bat6;

static META: CheckMeta = CheckMeta {
    id: "BAT-6",
    category: "BAT",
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
    params: &[Param {
        name: "cutoff",
        default: 2.5,
        unit: "V",
        doc: "the voltage at which a lithium-ion or lithium-polymer cell must stop discharging",
        choices: &[],
    }],
};

impl Check for Bat6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The converters on an unprotected lithium battery that run on below the cell's cut-off
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for pack in packs(cx) {
            if pack.is_iron_phosphate() || pack.protection(cx) != Protection::Missing {
                continue;
            }
            let battery = wired(cx, pack.terminals.iter().copied());
            let mut seen: BTreeSet<PartId> = BTreeSet::new();
            for converter in &cx.power_tree().converters {
                if matches!(
                    converter.kind,
                    ConverterKind::Charger | ConverterKind::LoadSwitch
                ) {
                    continue;
                }
                let Some(input) = converter.power_input.filter(|n| battery.contains(n)) else {
                    continue;
                };
                if let Some(drain) = drain(cx, converter, &battery)
                    && seen.insert(converter.part)
                {
                    out.push(finding(cx, &pack, converter.part, input, &drain));
                }
            }
        }
        out
    }
}

/// The voltage a converter runs down to
struct Drain<'c> {
    lockout: f64,
    figure: &'c Figure,
    divider: Option<Divider>,
}

/// A divider from the battery on an enable pin
struct Divider {
    resistors: Vec<PartId>,
    /// The battery voltage above which the enable is sure to read high
    on_above: f64,
    /// The enable's threshold
    threshold: Fact<f64>,
}

/// How low the battery can go with a converter still on, when that is below the cut-off. `None` without a lockout in
/// the part data, or when something else than the battery decides on the enable.
fn drain<'c>(cx: &'c Ctx, converter: &Converter, battery: &BTreeSet<NetId>) -> Option<Drain<'c>> {
    let cutoff = cx.param(&META, "cutoff");
    let entry = cx.part_data().get(converter.part)?;
    let figure = entry.data.figures.get("uvlo")?;
    let lockout = figure.max.filter(|v| *v < cutoff)?;
    let mut drain = Drain {
        lockout,
        figure,
        divider: None,
    };
    let Some(enable) = converter.enable else {
        return Some(drain);
    };
    if cx.pins().what(enable)?.runs_high() != Some(true) {
        return None;
    }
    let on_battery = |n: NetId| battery.contains(&n);
    let ground = |n: NetId| cx.power().is_ground(n);
    let held = held(cx, enable, &|n| on_battery(n) || cx.power().is_power_net(n))?;
    if held.nets.iter().any(|n| on_battery(*n)) {
        return Some(drain);
    }
    if held.resistors.is_empty()
        || !held
            .resistors
            .iter()
            .all(|(_, _, far)| on_battery(*far) || ground(*far))
    {
        return None;
    }
    let to_ground = held.resistors.iter().any(|(_, _, far)| ground(*far));
    let to_battery = held.resistors.iter().any(|(_, _, far)| on_battery(*far));
    if !to_ground {
        return Some(drain);
    }
    if !to_battery {
        return None;
    }
    let ratio = 1.0 + held.ohms_to(on_battery)? / held.ohms_to(ground)?;
    let vih = cx.pins().get(enable)?.vih.as_ref()?;
    let Level::Volts(threshold) = vih.value else {
        return None;
    };
    let on_above = threshold * ratio;
    if on_above >= cutoff {
        return None;
    }
    drain.divider = Some(Divider {
        resistors: held.resistors.iter().map(|(part, _, _)| *part).collect(),
        on_above,
        threshold: Fact::new(threshold, vih.source.clone()),
    });
    Some(drain)
}

fn finding(cx: &Ctx, pack: &Pack, part: PartId, input: NetId, drain: &Drain) -> Finding {
    let b = cx.board();
    let who = &b.part(part).designator;
    let volts = |v: f64| format_si(v, Unit::Volt);
    let cutoff = cx.param(&META, "cutoff");
    let lockout = volts(drain.lockout);
    let mut f = cx
        .finding(&META)
        .part(part)
        .net(input)
        .related_parts(pack.parts());
    let runs = match &drain.divider {
        None => format!("runs until its input falls to {lockout}"),
        Some(d) => {
            f = f
                .related_parts(d.resistors.iter().copied())
                .fact(
                    format!("{who} enable threshold"),
                    volts(d.threshold.value),
                    d.threshold.source.clone(),
                )
                .fact(
                    "battery voltage at the threshold",
                    volts(d.on_above),
                    Provenance::Derived {
                        rule: "the threshold over the ratio of the divider on the enable".into(),
                    },
                )
                .input("enable.on_above", d.on_above);
            format!(
                "stays on down to {} by the divider {} on its enable",
                volts(d.on_above),
                designators(cx, d.resistors.iter().copied())
            )
        }
    };
    f.message(format!(
        "{who} {runs}: nothing else ends the discharge of {} on {}, a lithium battery that must stop at {}",
        designators(cx, pack.parts()),
        b.net(input).name,
        volts(cutoff)
    ))
    .fact(
        format!("{who} undervoltage lockout"),
        &lockout,
        Provenance::Datasheet {
            doc: drain.figure.doc.clone(),
        },
    )
    .fact("cutoff", volts(cutoff), cx.param_source(&META, "cutoff"))
    .input("uvlo.max", drain.lockout)
    .input("cutoff", cutoff)
    .fix("a divider with hysteresis on the enable or a supervisor that stops the regulator above the cell's cut-off, or a cell protector")
    .build()
}

inventory::submit!(Registered(&Bat6));

#[cfg(test)]
mod tests {
    use super::Bat6;
    use crate::RunOptions;
    use crate::testing::{fingerprints, fingerprints_with};

    const SCHEMATIC: &str = "bat-6_low_lockout";

    #[test]
    fn regulators_that_empty_the_cell() {
        // U1 enabled by the battery, U2 through a pull-up, U3 with a divider that lets go too low. Right: U4 (a
        // divider at 3.36 V), U5 (its lockout is above the cut-off), U6 (an MCU holds the enable), U8 (a protector on
        // the cell), U10 (a primary cell), U11 (a pack nothing is said of)
        let found = fingerprints(&Bat6, SCHEMATIC);
        assert_eq!(
            found,
            [
                "BAT-6:net /CELL1|part U1",
                "BAT-6:net /CELL1|part U2",
                "BAT-6:net /CELL1|part U3",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_protected_pack_ends_the_discharge() {
        let with_pack = |word: &str| {
            let mut opts = RunOptions::default();
            opts.config.set_text("BAT-1.pack", word).unwrap();
            fingerprints_with(&Bat6, SCHEMATIC, &opts)
        };
        assert!(with_pack("protected").is_empty());
        assert!(with_pack("bare").contains(&"BAT-6:net /CELL5|part U11".to_owned()));
    }
}
