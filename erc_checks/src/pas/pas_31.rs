//! `PAS-31` Inductor core loss at the converter's switching frequency and ripple

use crate::component::SAME_REL;
use crate::losses::{about, datasheet, output_current};
use crate::meta::*;
use crate::rail::rail_22::Coil;
use crate::rail::rail_switching::Frequency;
use crate::{Ctx, Finding};
use erc_analysis::calc::ripple::{Stage, Topology};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeMap;

pub struct Pas31;

static META: CheckMeta = CheckMeta {
    id: "PAS-31",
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
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "share",
        default: 33.3,
        unit: "%",
        doc: "the largest core loss, as a part of the total loss that heats the inductor by 40 K (a third by Vishay's guideline 34252)",
        choices: &[],
    }],
};

impl Check for Pas31 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The inductor of each step-down or step-up converter of known frequency: its core loss at the ripple that the
    /// voltages give, by its maker's figures, against the share of the loss that heats it by 40 K
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        cx.power_tree()
            .converters
            .iter()
            .filter_map(|c| judge(cx, c, &Power::of(cx, c)?))
            .collect()
    }
}

/// What a converter puts on its inductor
pub(super) struct Power {
    pub frequency: Frequency,
    pub coil: Coil,
    /// From peak to peak, A
    pub ripple: f64,
    volts: [(NetId, f64, Provenance); 2],
}

impl Power {
    /// `None` when a value is not known, and when the current of the inductor would stop within each period even at
    /// the full load: then the ripple is another one
    pub fn of(cx: &Ctx, c: &Converter) -> Option<Power> {
        let topology = match c.kind {
            ConverterKind::Buck => Topology::Buck,
            ConverterKind::Boost => Topology::Boost,
            _ => return None,
        };
        let (input, output) = (c.power_input?, c.output?);
        let tree = cx.power_tree();
        let (from, made) = (tree.voltage(input)?, tree.voltage(output)?);
        // The ripple of a step-down converter is largest at its highest input
        let volts = match topology {
            Topology::Buck => from.value.0.max,
            Topology::Boost => from.value.0.nominal,
        };
        let load = match output_current(cx, c.part, output) {
            Some(stated) => stated.amperes,
            None => {
                let figures = &cx.part_data().get(c.part)?.data.figures;
                figures.get("iout_max")?.max?
            }
        };
        let stage = Stage::of(topology, volts, made.value.0.nominal, load)?;
        let frequency = Frequency::of(cx, c.part)?;
        let coil = Coil::of(cx, c)?;
        let ripple = stage.inductor_ripple(frequency.hertz, coil.henries)?;
        stage.is_continuous(ripple).then(|| Power {
            frequency,
            coil,
            ripple,
            volts: [
                (input, volts, from.source.clone()),
                (output, made.value.0.nominal, made.source.clone()),
            ],
        })
    }
}

/// The core loss of an inductor by its maker's figures
pub(super) struct Core<'c> {
    /// T/A
    flux: (&'c Figure, f64),
    /// W at 1 MHz and 0.1 T from peak to peak
    loss: (&'c Figure, f64),
    flux_exponent: f64,
    frequency_exponent: f64,
    /// The total loss for 40 K, W
    pub limit: (&'c Figure, f64),
}

impl<'c> Core<'c> {
    pub fn of(cx: &'c Ctx, inductor: PartId) -> Option<Core<'c>> {
        let figures: &'c BTreeMap<String, Figure> = &cx.part_data().get(inductor)?.data.figures;
        let figure = |key: &str| {
            let figure = figures.get(key)?;
            Some((figure, figure.typ.or(figure.max).filter(|v| *v > 0.0)?))
        };
        Some(Core {
            flux: figure("core_flux_per_amp")?,
            loss: figure("core_loss")?,
            flux_exponent: figure("core_loss_b_exp")?.1,
            frequency_exponent: figure("core_loss_f_exp")?.1,
            limit: figure("loss_rise_40k")?,
        })
    }

    /// The Steinmetz equation: the loss grows with a power of the frequency and of the flux swing, W
    pub fn watts(&self, hertz: f64, ripple: f64) -> f64 {
        let tesla = self.flux.1 * ripple;
        self.loss.1
            * (hertz / 1e6).powf(self.frequency_exponent)
            * (tesla / 0.1).powf(self.flux_exponent)
    }
}

fn judge(cx: &Ctx, c: &Converter, power: &Power) -> Option<Finding> {
    let part = power.coil.part;
    let core = Core::of(cx, part)?;
    let watts = core.watts(power.frequency.hertz, power.ripple);
    let share = cx.param(&META, "share");
    if watts <= core.limit.1 * share / 100.0 * (1.0 + SAME_REL) {
        return None;
    }
    let b = cx.board();
    let name = &b.part(part).designator;
    let [(input, high, _), _] = &power.volts;
    let mut f = cx
        .finding(&META)
        .part(part)
        .related_parts([c.part])
        .message(format!(
            "the core of {name} loses about {} at the {} of ripple that {} makes from the {} of {}, {:.0} % of the {} that heat it by 40 K: the DC resistance does not show this loss",
            about(watts, Unit::Watt),
            about(power.ripple, Unit::Ampere),
            b.part(c.part).designator,
            format_si(*high, Unit::Volt),
            b.net(*input).name,
            watts / core.limit.1 * 100.0,
            format_si(core.limit.1, Unit::Watt),
        ))
        .fact(
            format!("{name} inductance"),
            format_si(power.coil.henries, Unit::Henry),
            power.coil.source.clone(),
        )
        .fact(
            format!("{name} flux swing"),
            format!("{:.0} mT", core.flux.1 * power.ripple * 1e3),
            datasheet(core.flux.0),
        )
        .fact(
            format!("{name} core loss at 1 MHz and 100 mT"),
            format_si(core.loss.1, Unit::Watt),
            datasheet(core.loss.0),
        )
        .fact(
            format!("{name} total loss for 40 K"),
            format_si(core.limit.1, Unit::Watt),
            datasheet(core.limit.0),
        )
        .input("inductance", power.coil.henries)
        .input("flux", core.flux.1)
        .input("core_loss", core.loss.1)
        .input("core_loss_b_exp", core.flux_exponent)
        .input("core_loss_f_exp", core.frequency_exponent)
        .input("loss_rise_40k", core.limit.1)
        .input("share", share);
    for (net, volts, source) in &power.volts {
        let rail = &b.net(*net).name;
        f = f
            .related_nets([*net])
            .fact(
                format!("{rail} voltage"),
                format_si(*volts, Unit::Volt),
                source.clone(),
            )
            .input(format!("net {rail}"), volts);
    }
    Some(
        power
            .frequency
            .state(cx, c.part, f)
            .fix("more inductance for less ripple, an inductor whose core is made for the frequency, or a larger one")
            .build(),
    )
}

inventory::submit!(Registered(&Pas31));

#[cfg(test)]
mod tests {
    use crate::testing::fingerprints;

    #[test]
    fn core_losses() {
        // L1: 1 µH at 500 kHz from 12 V, 0.6 W in the core of 0.87 W for 40 K. Right or not judged: L2 (4.7 µH), L3
        // (no order code)
        let found = fingerprints(&super::Pas31, "pas-31_core_loss");
        assert_eq!(found, ["PAS-31:part L1"], "{found:?}");
    }
}
