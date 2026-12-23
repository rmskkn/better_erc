//! `RAIL-21` Total output capacitance outside the stable range after DC-bias derating, or more than soft start charges

use crate::finding::FindingBuilder;
use crate::losses::{about, datasheet};
use crate::meta::*;
use crate::pas::paspower_circuit::{OutputCaps, switches};
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::calc::bias::{Bias, Left};
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_model::part_data::Figure;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeMap;

pub struct Rail21;

static META: CheckMeta = CheckMeta {
    id: "RAIL-21",
    category: "RAIL",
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
        Need::PassiveTech,
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_series",
        default: 10.0,
        unit: "Ω",
        doc: "the largest resistor between the output and a capacitor that still belongs to the output",
        choices: &[],
    }],
};

/// Two capacitances closer than this, relative, are the same
const SAME_REL: f64 = 1e-6;

impl Check for Rail21 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The regulators with a voltage and capacitors at their output: what the bias leaves of the capacitors against
    /// the least and the most the part data gives, then the current that charges them in the soft-start time
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let bias = Bias::of(cx.view(), cx.passive_tech(), &cx.config().part_files);
        cx.power_tree()
            .converters
            .iter()
            .filter(|c| c.kind == ConverterKind::Linear || switches(c))
            .filter_map(|c| {
                let bank = Bank::of(cx, &bias, c)?;
                bank.too_little(cx)
                    .or_else(|| bank.too_much(cx))
                    .or_else(|| bank.too_slow(cx))
            })
            .collect()
    }
}

/// The capacitors at a regulator's output, each with what is left of it at the output voltage
struct Bank<'c> {
    converter: &'c Converter,
    output: NetId,
    volts: f64,
    caps: BTreeMap<PartId, Left>,
}

impl<'c> Bank<'c> {
    /// `None` without a voltage or a capacitor, and when the value of one is not known
    fn of(cx: &Ctx, bias: &Bias, converter: &'c Converter) -> Option<Bank<'c>> {
        let output = converter.output?;
        let volts = cx.power_tree().volts(output)?;
        let caps = OutputCaps::of(cx, output, cx.param(&META, "max_series"))?
            .all()
            .map(|p| Some((p, bias.left(p, volts)?)))
            .collect::<Option<BTreeMap<_, _>>>()?;
        (!caps.is_empty()).then_some(Bank {
            converter,
            output,
            volts,
            caps,
        })
    }

    fn figure<'a>(&self, cx: &'a Ctx, key: &str) -> Option<&'a Figure> {
        cx.part_data()
            .get(self.converter.part)?
            .data
            .figures
            .get(key)
    }

    /// No more than this is left of the capacitors together, F
    fn at_most(&self) -> f64 {
        self.caps.values().map(|left| left.farads).sum()
    }

    /// At least this is left of them: those with an unknown loss count as nothing
    fn at_least(&self) -> f64 {
        self.caps
            .values()
            .filter(|left| left.exact)
            .map(|left| left.farads)
            .sum()
    }

    fn rated(&self) -> f64 {
        self.caps.values().map(|left| left.nominal).sum()
    }

    /// The finding on capacitors that keep less than the regulator is stable with. `RAIL-8` has the linear regulators
    /// whose rated capacitance is too small already.
    fn too_little(&self, cx: &Ctx) -> Option<Finding> {
        let figure = self.figure(cx, "output_cap_effective")?;
        let least = figure.min?;
        let left = self.at_most();
        let rail_8 = self.converter.kind == ConverterKind::Linear
            && self
                .figure(cx, "output_cap")
                .and_then(|f| f.min)
                .is_some_and(|rated| self.rated() < rated * (1.0 - SAME_REL));
        if rail_8 || left >= least * (1.0 - SAME_REL) {
            return None;
        }
        let who = &cx.board().part(self.converter.part).designator;
        let f = self.start(cx).message(format!(
            "{who} needs at least {} at its output {} to be stable, and {} rated {} together keep no more than {} at {}",
            farads(least),
            cx.board().net(self.output).name,
            self.names(cx),
            farads(self.rated()),
            farads(left),
            about(self.volts, Unit::Volt),
        ));
        Some(
            self.stated(cx, f)
                .fact(
                    format!("{who} least effective output capacitance"),
                    farads(least),
                    datasheet(figure),
                )
                .input("least", least)
                .fix("more capacitors, or ones of a larger case or a higher voltage rating, which lose less with the bias")
                .build(),
        )
    }

    /// The finding on capacitors that keep more than the regulator is stable with
    fn too_much(&self, cx: &Ctx) -> Option<Finding> {
        let figure = self
            .figure(cx, "output_cap_effective")
            .filter(|f| f.max.is_some())
            .or_else(|| self.figure(cx, "output_cap"))?;
        let most = figure.max?;
        let left = self.at_least();
        if left <= most * (1.0 + SAME_REL) {
            return None;
        }
        let who = &cx.board().part(self.converter.part).designator;
        let f = self.start(cx).message(format!(
            "{who} is stable with up to {} at its output {}, and {} have at least {} at {}",
            farads(most),
            cx.board().net(self.output).name,
            self.names(cx),
            farads(left),
            about(self.volts, Unit::Volt),
        ));
        Some(
            self.stated(cx, f)
                .fact(
                    format!("{who} highest output capacitance"),
                    farads(most),
                    datasheet(figure),
                )
                .input("most", most)
                .fix("less capacitance at the output, or a load switch in front of the part of the rail that holds most of it")
                .build(),
        )
    }

    /// The finding on capacitors that take more than the switch gives when a buck converter raises its output in its
    /// fixed soft-start time, with no load at all
    fn too_slow(&self, cx: &Ctx) -> Option<Finding> {
        if self.converter.kind != ConverterKind::Buck {
            return None;
        }
        let ramp = self.figure(cx, "soft_start_time")?;
        let seconds = ramp.max.or(ramp.typ).filter(|s| *s > 0.0)?;
        let limit = self.figure(cx, "switch_limit")?;
        let most = limit.max.or(limit.typ)?;
        let needs = self.at_least() * self.volts / seconds;
        if needs <= most {
            return None;
        }
        let amperes = |a: f64| about(a, Unit::Ampere);
        let who = &cx.board().part(self.converter.part).designator;
        let time = format!("{} ms", (seconds * 1e6).round() / 1e3);
        let f = self.start(cx).message(format!(
            "{who} raises {} to {} in {time}: to charge {} takes {}, more than the {} its switch gives, so it starts in current limit",
            cx.board().net(self.output).name,
            about(self.volts, Unit::Volt),
            self.names(cx),
            amperes(needs),
            amperes(most),
        ));
        Some(
            self.stated(cx, f)
                .fact(format!("{who} soft-start time"), time, datasheet(ramp))
                .fact(
                    format!("{who} switch current limit"),
                    amperes(most),
                    datasheet(limit),
                )
                .input("soft_start_time", seconds)
                .input("switch_limit", most)
                .fix("less capacitance at the output, a load switch in front of the part of the rail that holds most of it, or a converter whose soft-start time can be set")
                .build(),
        )
    }

    fn names(&self, cx: &Ctx) -> String {
        designators(cx, self.caps.keys().copied())
    }

    fn start<'b, 'a>(&self, cx: &'b Ctx<'a>) -> FindingBuilder<'b, 'a> {
        cx.finding(&META)
            .part(self.converter.part)
            .net(self.output)
            .related_parts(self.caps.keys().copied())
    }

    /// Adds what is left of each capacitor, and the output voltage
    fn stated<'b, 'a>(
        &self,
        cx: &'b Ctx<'a>,
        mut f: FindingBuilder<'b, 'a>,
    ) -> FindingBuilder<'b, 'a> {
        let b = cx.board();
        for (cap, left) in &self.caps {
            let name = &b.part(*cap).designator;
            let source = match &left.curve {
                Some((source, _)) => source.clone(),
                None => Provenance::Derived {
                    rule: if left.exact {
                        "its rated value: the bias takes nothing off this kind".to_owned()
                    } else {
                        "its rated value: no source tells what the bias takes off".to_owned()
                    },
                },
            };
            let bound = if left.exact { "" } else { "at most " };
            let read = left
                .curve
                .as_ref()
                .map_or_else(String::new, |(_, doc)| format!(" ({doc})"));
            let shown = format!(
                "{bound}{} of {}{read}",
                farads(left.farads),
                farads(left.nominal)
            );
            f = f
                .fact(format!("{name} capacitance under bias"), shown, source)
                .input(format!("{name} left"), left.farads);
        }
        if let Some(voltage) = cx.power_tree().voltage(self.output) {
            f = f.fact(
                format!("{} voltage", b.net(self.output).name),
                about(self.volts, Unit::Volt),
                voltage.source.clone(),
            );
        }
        f.input("volts", self.volts)
    }
}

fn farads(value: f64) -> String {
    about(value, Unit::Farad)
}

inventory::submit!(Registered(&Rail21));

#[cfg(test)]
mod tests {
    #[test]
    fn output_capacitance_under_bias() {
        // U1 needs 4 µF and two 2.2 µF ceramics keep 3.4 µF at 5 V; U3 takes up to 40 µF and has 56 µF; U5 needs
        // more than its switch gives to charge 470 µF in 1 ms. Right: U2 (22 µF keep 9.5 µF), U4 (one capacitor),
        // U6 (100 µF), U7 (4.7 µF of which nothing says what is left)
        let found = crate::testing::fingerprints(&super::Rail21, "rail-21_derated_output_caps");
        assert_eq!(
            found,
            [
                "RAIL-21:net +1V8_C|part U3",
                "RAIL-21:net +5V_A|part U1",
                "RAIL-21:net +5V_E|part U5",
            ],
            "{found:?}"
        );
    }
}
