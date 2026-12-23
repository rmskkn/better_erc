//! `RATE-25` Capacitor ripple current rating below the RMS current it carries

use crate::component::SAME_REL;
use crate::losses::{Stated as Load, about, output_current};
use crate::meta::*;
use crate::pas::paspower_circuit::{OutputCaps, order_code};
use crate::rail::rail_22::Coil;
use crate::rail::rail_switching::Frequency;
use crate::{Ctx, Finding};
use erc_analysis::calc::ripple::{Stage, Topology, Wave};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_analysis::value::format_si;
use erc_model::passive::PassiveParam;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::f64::consts::PI;

pub struct Rate25;

static META: CheckMeta = CheckMeta {
    id: "RATE-25",
    category: "RATE",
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
        Need::PassiveTech,
        Need::PartDb,
        Need::Project("nets.current"),
    ],
    overlaps: &[],
    params: &[Param {
        name: "load_max",
        default: 1.0,
        unit: "",
        doc: "the largest part of its rated ripple current that a capacitor may carry; less keeps an electrolytic cooler and gives it a longer life",
        choices: &[],
    }],
};

impl Check for Rate25 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The capacitors at the input and at the output of each step-down or step-up converter whose load the project
    /// states: the RMS current that each order code carries, as the capacitors in parallel share it, against its rated
    /// ripple current. One finding for the input and one for the output.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power_tree()
            .converters
            .iter()
            .filter_map(|c| Some((c, Power::of(cx, c)?)))
            .flat_map(|(c, power)| {
                power
                    .sides()
                    .into_iter()
                    .filter_map(|side| judge(cx, c, &power, &side))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

/// The working point of a converter with where each value comes from
pub(super) struct Power {
    stage: Stage,
    frequency: Frequency,
    coil: Coil,
    /// The ripple of the inductor current from peak to peak, A
    ripple: f64,
    load: Load,
    input: Volts,
    output: Volts,
}

struct Volts {
    net: NetId,
    volts: f64,
    source: Provenance,
}

impl Power {
    /// `None` when a value is not known, and when the inductor current stops within each period
    pub fn of(cx: &Ctx, c: &Converter) -> Option<Power> {
        let topology = match c.kind {
            ConverterKind::Buck => Topology::Buck,
            ConverterKind::Boost => Topology::Boost,
            _ => return None,
        };
        let (input, output) = (c.power_input?, c.output?);
        let tree = cx.power_tree();
        let (from, made) = (tree.voltage(input)?, tree.voltage(output)?);
        // A step-up converter works hardest at its lowest input
        let volts = match topology {
            Topology::Buck => from.value.0.nominal,
            Topology::Boost => from.value.0.min,
        };
        let load = output_current(cx, c.part, output)?;
        let stage = Stage::of(topology, volts, made.value.0.nominal, load.amperes)?;
        let frequency = Frequency::of(cx, c.part)?;
        let coil = Coil::of(cx, c)?;
        let ripple = stage.inductor_ripple(frequency.hertz, coil.henries)?;
        stage.is_continuous(ripple).then(|| Power {
            stage,
            frequency,
            coil,
            ripple,
            load,
            input: Volts {
                net: input,
                volts,
                source: from.source.clone(),
            },
            output: Volts {
                net: output,
                volts: made.value.0.nominal,
                source: made.source.clone(),
            },
        })
    }

    pub fn sides(&self) -> [Side; 2] {
        [
            Side {
                what: "input",
                net: self.input.net,
                amperes: self.stage.input_rms(self.ripple),
                wave: self.stage.input_wave(),
            },
            Side {
                what: "output",
                net: self.output.net,
                amperes: self.stage.output_rms(self.ripple),
                wave: self.stage.output_wave(),
            },
        ]
    }
}

/// The input or the output of a converter
pub(super) struct Side {
    what: &'static str,
    pub net: NetId,
    /// The RMS current in all its capacitors together
    amperes: f64,
    wave: Wave,
}

/// A capacitor of a bank
pub(super) struct Capacitor {
    part: PartId,
    farads: f64,
    /// Ω; 0 where no source states it, so that the capacitor takes the most it can from the others
    esr: f64,
}

/// The conductance and the susceptance of a capacitor in series with a resistance, S
fn admittance(farads: f64, ohms: f64, omega: f64) -> [f64; 2] {
    let reactance = 1.0 / (omega * farads);
    let squared = ohms * ohms + reactance * reactance;
    [ohms / squared, reactance / squared]
}

/// The capacitors that share the current at a net, those behind a ferrite bead too. `None` when one of them has no
/// value or is an array.
pub(super) fn bank(cx: &Ctx, caps: &OutputCaps) -> Option<Vec<Capacitor>> {
    caps.all()
        .map(|part| {
            let read = cx.values().get(part);
            let farads = read
                .value
                .filter(|f| *f > 0.0 && read.unit == Some(Unit::Farad))?;
            Some(Capacitor {
                part,
                farads,
                esr: least_esr(cx, part),
            })
        })
        .collect()
}

/// The lowest series resistance among the order codes of a capacitor, 0 when one of them has none stated
fn least_esr(cx: &Ctx, part: PartId) -> f64 {
    cx.passive_tech().get(part).map_or(0.0, |passive| {
        passive
            .each(PassiveParam::Esr)
            .into_iter()
            .map(|s| s.and_then(|s| s.value().number()).unwrap_or(0.0))
            .min_by(f64::total_cmp)
            .unwrap_or(0.0)
    })
}

/// An order code of a capacitor with the ripple current it carries
pub(super) struct Overload {
    part: PartId,
    /// `C1`, `C1 EEEFK1E101P`
    pub label: String,
    pub amperes: f64,
    pub rated: f64,
    pub source: Provenance,
}

/// The order codes of a capacitor that carry more than `most` times their rated ripple current: 0 for all of them
pub(super) fn overloads(
    cx: &Ctx,
    power: &Power,
    side: &Side,
    bank: &[Capacitor],
    part: PartId,
    most: f64,
) -> Vec<Overload> {
    let (Some(passive), Some(own)) = (
        cx.passive_tech().get(part),
        bank.iter().find(|c| c.part == part),
    ) else {
        return Vec::new();
    };
    let others: Vec<&Capacitor> = bank.iter().filter(|c| c.part != part).collect();
    let omega = 2.0 * PI * power.frequency.hertz;
    let name = &cx.board().part(part).designator;
    passive
        .each(PassiveParam::RippleCurrent)
        .into_iter()
        .zip(passive.each(PassiveParam::Esr))
        .filter_map(|(rated, esr)| {
            let stated = rated?;
            let rated = stated.value().number()?;
            let share = if others.is_empty() {
                1.0
            } else {
                let ohms = esr?.value().number()?;
                side.wave.share(power.stage.duty(), |harmonic| {
                    let omega = omega * harmonic;
                    let [g, b] = admittance(own.farads, ohms, omega);
                    let (all_g, all_b) = others
                        .iter()
                        .map(|c| admittance(c.farads, c.esr, omega))
                        .fold((g, b), |sum, y| (sum.0 + y[0], sum.1 + y[1]));
                    g.hypot(b) / all_g.hypot(all_b)
                })
            };
            let amperes = side.amperes * share;
            (amperes > rated * most * (1.0 + SAME_REL)).then(|| Overload {
                part,
                label: order_code(cx, part, stated)
                    .map_or_else(|| name.clone(), |code| format!("{name} {code}")),
                amperes,
                rated,
                source: stated.fact.source.clone(),
            })
        })
        .collect()
}

fn judge(cx: &Ctx, c: &Converter, power: &Power, side: &Side) -> Option<Finding> {
    let caps = OutputCaps::of(cx, side.net, 0.0)?;
    let bank = bank(cx, &caps)?;
    let most = cx.param(&META, "load_max");
    let over: Vec<Overload> = caps
        .direct
        .iter()
        .flat_map(|part| overloads(cx, power, side, &bank, *part, most))
        .collect();
    if over.is_empty() {
        return None;
    }
    let b = cx.board();
    let converter = &b.part(c.part).designator;
    let coil = &b.part(power.coil.part).designator;
    let each: Vec<String> = over
        .iter()
        .map(|o| {
            format!(
                "{} carries about {} RMS and is rated for {}",
                o.label,
                about(o.amperes, Unit::Ampere),
                format_si(o.rated, Unit::Ampere)
            )
        })
        .collect();
    let mut f = cx
        .finding(&META)
        .parts(over.iter().map(|o| o.part))
        .related_parts([c.part, power.coil.part])
        .related_parts(bank.iter().map(|c| c.part))
        .message(format!(
            "ripple current at the {} of {converter} with {}: {}",
            side.what,
            power.load.describe(cx),
            each.join("; ")
        ))
        .fact(
            format!("{coil} inductance"),
            format_si(power.coil.henries, Unit::Henry),
            power.coil.source.clone(),
        )
        .input("inductance", power.coil.henries)
        .input("load_max", cx.param(&META, "load_max"));
    for v in [&power.input, &power.output] {
        let rail = &b.net(v.net).name;
        f = f
            .related_nets([v.net])
            .fact(
                format!("{rail} voltage"),
                format_si(v.volts, Unit::Volt),
                v.source.clone(),
            )
            .input(format!("net {rail}"), v.volts);
    }
    for cap in &bank {
        let name = &b.part(cap.part).designator;
        f = f
            .input(format!("{name}.farads"), cap.farads)
            .input(format!("{name}.esr"), cap.esr);
    }
    for o in over {
        f = f
            .fact(
                format!("{} rated ripple current", o.label),
                format_si(o.rated, Unit::Ampere),
                o.source,
            )
            .input(format!("{} ripple_current", o.label), o.rated);
    }
    f = power.load.state(cx, power.frequency.state(cx, c.part, f));
    Some(
        f.fix("a capacitor with a higher rated ripple current, more of them in parallel, or ceramic capacitors beside it")
            .build(),
    )
}

inventory::submit!(Registered(&Rate25));

#[cfg(test)]
mod tests {
    use super::{Rate25, admittance};
    use crate::testing::fingerprints;

    #[test]
    fn ripple_currents() {
        // C1 takes all the 1.23 A that 2.5 A make at the input, on a rating of 300 mA; C12 at the output takes the
        // 1.19 A of a 4.7 µH inductor on 600 mA. Right or not judged: C2 (1.8 A), C11 (33 µH), C3 (ceramics beside
        // it), C4 (no stated current), C5 (no rating known)
        let found = fingerprints(&Rate25, "rate-25_ripple_current");
        assert_eq!(found, ["RATE-25:part C1", "RATE-25:part C12"], "{found:?}");
    }

    #[test]
    fn admittances() {
        // 1 Ω in series with 1 Ω of reactance
        let [g, b] = admittance(1.0, 1.0, 1.0);
        assert!((g - 0.5).abs() < 1e-12 && (b - 0.5).abs() < 1e-12);
    }
}
