//! `PIN-16` No undervoltage lockout on a power input whose source can sag

use super::pin_14::{cable_length, stated};
use super::power_input::{InputKind, PowerInput, power_inputs};
use super::{designators, pin_list};
use crate::meta::*;
use crate::rail::enable_net::ControlNet;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_parts;
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_analysis::value::format_si;
use erc_model::part_data::{Figure, Level};
use erc_model::{Fact, NetId, PartClass, PartId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Pin16;

static META: CheckMeta = CheckMeta {
    id: "PIN-16",
    category: "PIN",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::RailVoltages,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
        Need::Project("connectors.cable_length"),
    ],
    overlaps: &[],
    params: &[Param {
        name: "cable_min",
        default: 1.0,
        unit: "m",
        doc: "the cable length from which its resistance lets the input sag",
        choices: &[],
    }],
};

impl Check for Pin16 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each step-down converter on an input with a long cable that is still on when its input is below its output.
    /// Batteries are BAT-6's.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        let mut seen: BTreeSet<PartId> = BTreeSet::new();
        for input in power_inputs(cx) {
            let long = cable_length(cx, input.port.part)
                .filter(|metres| *metres >= cx.param(&META, "cable_min"));
            let Some(metres) = long else { continue };
            if input.kind == InputKind::Battery || switched(cx, &input) {
                continue;
            }
            for converter in &cx.power_tree().converters {
                if let Some(sag) = sag(cx, &input, converter)
                    && seen.insert(converter.part)
                {
                    out.push(finding(cx, &input, metres, converter.part, &sag));
                }
            }
        }
        out
    }
}

/// Whether a load switch, an eFuse or a part of no known kind on the nets of an input may cut it off
fn switched(cx: &Ctx, input: &PowerInput) -> bool {
    let nets: Vec<NetId> = input.reached.keys().copied().collect();
    net_parts(cx.board(), &nets)
        .into_iter()
        .filter(|p| cx.fitted(*p))
        .any(|p| {
            matches!(
                cx.classes().get(p),
                PartClass::LoadSwitch | PartClass::Unknown
            )
        })
}

/// A converter that stays on while its input falls below its output
struct Sag<'c> {
    net: NetId,
    output: NetId,
    /// Nominal, volts
    output_volts: f64,
    lockout: &'c Figure,
    divider: Option<Divider>,
    /// The input voltage above which the converter is sure to be on
    on_above: f64,
}

/// What an input's divider on the enable adds to the lockout
struct Divider {
    parts: BTreeSet<PartId>,
    threshold: Fact<f64>,
}

/// `None` for a converter that is not on the input, one whose lockout or output voltage is not known, and one that
/// something else than the input switches off
fn sag<'c>(cx: &'c Ctx, input: &PowerInput, converter: &Converter) -> Option<Sag<'c>> {
    // Only these need an input above their output
    if !matches!(converter.kind, ConverterKind::Linear | ConverterKind::Buck) {
        return None;
    }
    let net = converter
        .power_input
        .filter(|n| input.reached.contains_key(n))?;
    let output = converter.output?;
    let output_volts = cx.power_tree().volts(output)?;
    let lockout = cx
        .part_data()
        .get(converter.part)?
        .data
        .figures
        .get("uvlo")?;
    let divider = match converter.enable {
        None => None,
        Some(_) => divider(cx, input, net, converter)?,
    };
    let own = lockout.max?;
    let (on_above, divider) = match divider {
        Some((volts, divider)) if volts > own => (volts, Some(divider)),
        _ => (own, None),
    };
    (on_above < output_volts).then_some(Sag {
        net,
        output,
        output_volts,
        lockout,
        divider,
        on_above,
    })
}

/// The divider from the input to ground on the enable, with the input voltage at the enable's threshold. `Some(None)`
/// for an enable at the input's own voltage; `None` when anything else decides on it.
fn divider(
    cx: &Ctx,
    input: &PowerInput,
    net: NetId,
    converter: &Converter,
) -> Option<Option<(f64, Divider)>> {
    let enable = cx.pins().get(converter.enable?)?;
    if enable.what.as_ref()?.value.runs_high() != Some(true) {
        return None;
    }
    let control = ControlNet::of(cx, converter.enable?)?;
    let from_input = |n: &NetId| input.reached.contains_key(n);
    let ground = |n: &NetId| cx.power().is_ground(*n);
    if !control.ends.iter().any(from_input)
        || !control.ends.iter().all(|n| from_input(n) || ground(n))
        || !control.feeds.is_empty()
        || !control.drivers.is_empty()
        || control.pulled_low
    {
        return None;
    }
    let level = control.highest(cx)?;
    if !control.ends.iter().any(ground) {
        return Some(None);
    }
    let vih = enable.vih.as_ref()?;
    let Level::Volts(threshold) = vih.value else {
        return None;
    };
    let share = level.volts / cx.power_tree().volts_max(net)?;
    (share > 0.0).then(|| {
        Some((
            threshold / share,
            Divider {
                parts: control.parts,
                threshold: Fact::new(threshold, vih.source.clone()),
            },
        ))
    })
}

fn finding(cx: &Ctx, input: &PowerInput, metres: f64, part: PartId, sag: &Sag) -> Finding {
    let b = cx.board();
    let port = &input.port;
    let who = &b.part(part).designator;
    let show = |v: f64| format_si(v, Unit::Volt);
    let output = &b.net(sag.output).name;
    let on_above = show(sag.on_above);
    let mut f = cx
        .finding(&META)
        .part(part)
        .net(sag.net)
        .related_pins(port.pins.iter().copied())
        .related_nets([sag.output])
        .fact(
            "cable length",
            format!("{metres} m"),
            stated(cx, port.part, "cable_length"),
        )
        .fact(
            format!("{who} undervoltage lockout"),
            sag.lockout.max.map(show).unwrap_or_default(),
            Provenance::Datasheet {
                doc: sag.lockout.doc.clone(),
            },
        );
    if let Some(voltage) = cx.power_tree().voltage(sag.output) {
        f = f.fact(
            format!("{output} voltage"),
            show(sag.output_volts),
            voltage.source.clone(),
        );
    }
    let by = match &sag.divider {
        None => "its own undervoltage lockout".to_owned(),
        Some(divider) => {
            f = f.related_parts(divider.parts.iter().copied()).fact(
                format!("{who} enable threshold"),
                show(divider.threshold.value),
                divider.threshold.source.clone(),
            );
            format!(
                "the divider {} on its enable",
                designators(cx, divider.parts.iter().copied())
            )
        }
    };
    f.message(format!(
        "{who} stays on down to {on_above} on {} by {by}, but makes {output} of {}: when the {metres} m cable at {} lets the input sag, the output sags with it instead of switching off",
        b.net(sag.net).name,
        show(sag.output_volts),
        pin_list(cx, &port.pins),
    ))
    .input("on_above", sag.on_above)
    .input("output.volts", sag.output_volts)
    .fix("a divider with hysteresis from the input to the enable, a supervisor on the enable, or an eFuse with an adjustable lockout, set above the output voltage plus the converter's headroom")
    .build()
}

inventory::submit!(Registered(&Pin16));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, with_project};

    const SCHEMATIC: &str = "pin-16_sagging_inputs";

    #[test]
    fn regulators_that_follow_a_sagging_input() {
        // U1 with its enable at the input, U2 with a divider that lets go at 3.6 V. Right: U3 (a divider at 8.1 V),
        // U4 (its lockout is above the 1.8 V it makes), U5 (30 cm of cable), U6 (an MCU holds the enable)
        let found = fingerprints(&super::Pin16, SCHEMATIC);
        assert_eq!(
            found,
            ["PIN-16:net +12V_A|part U1", "PIN-16:net +12V_B|part U2"],
            "{found:?}"
        );
    }

    #[test]
    fn not_run_without_a_cable_length() {
        assert!(
            with_project(SCHEMATIC)
                .config
                .sets("connectors.cable_length")
        );
        let report =
            crate::testing::report_with(&super::Pin16, SCHEMATIC, &crate::RunOptions::default());
        assert!(report.findings.is_empty());
        assert!(report.not_run().any(|n| n.check == "PIN-16"));
    }
}
