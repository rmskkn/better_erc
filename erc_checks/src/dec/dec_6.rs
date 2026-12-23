//! `DEC-6` Bulk capacitance on a rail below what its regulator or load needs

use crate::component::{self, SAME_REL, default_var, quantity};
use crate::losses::{Stated, about, assumed, datasheet, output_current, rail_of};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::calc::bias::Bias;
use erc_analysis::conduction::Element;
use erc_analysis::power_tree::{Converter, ConverterKind};
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{NetId, PartClass, PartId, Unit};
use std::collections::BTreeMap;

pub struct Dec6;

static META: CheckMeta = CheckMeta {
    id: "DEC-6",
    category: "DEC",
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
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "bias_loss",
            default: 0.5,
            unit: "",
            doc: "the share of its capacitance a class 2 ceramic capacitor loses at its rated voltage; below that in proportion",
            choices: &[],
        },
        Param {
            name: "load_step",
            default: 0.5,
            unit: "",
            doc: "the share of the stated current that the load may switch at once",
            choices: &[],
        },
        Param {
            name: "max_droop",
            default: 0.05,
            unit: "",
            doc: "how far the output may fall in a load step, as a fraction of its voltage",
            choices: &[],
        },
        Param {
            name: "loop_cycles",
            default: 3.0,
            unit: "",
            doc: "the switching cycles a converter's control loop takes to answer a load step",
            choices: &[],
        },
    ],
};

/// The capacitance from which a ceramic capacitor of no stated dielectric is taken as a class 2 one
const CLASS_2_FROM: f64 = 1e-6;

impl Check for Dec6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The switching converters: the capacitance on the output's rail against the least in the part data and, less
    /// what a DC voltage takes off ceramic capacitors, against what a load step takes. The capacitors of linear
    /// regulators are `RAIL-8`'s.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let bias = Bias::of(cx.view(), cx.passive_tech(), &cx.config().part_files);
        cx.power_tree()
            .converters
            .iter()
            .filter(|c| {
                matches!(
                    c.kind,
                    ConverterKind::Buck
                        | ConverterKind::Boost
                        | ConverterKind::BuckBoost
                        | ConverterKind::Switching
                )
            })
            .filter_map(|c| {
                let bank = Bank::of(cx, &bias, c)?;
                bank.below_least(cx).or_else(|| bank.below_step(cx))
            })
            .collect()
    }
}

/// The capacitors on the rail of a converter's output
struct Bank<'c> {
    converter: &'c Converter,
    output: NetId,
    /// The output voltage
    volts: f64,
    parts: Vec<PartId>,
    /// Their values together, farads
    rated: f64,
    /// What is left of it at the output voltage, by the bias curve of a capacitor that has one, else estimated
    left: f64,
    /// The most that can be left of it: a capacitor without a curve counts in full
    at_most: f64,
}

impl<'c> Bank<'c> {
    /// `None` when the output voltage or the value of a capacitor is not known
    fn of(cx: &Ctx, bias: &Bias, converter: &'c Converter) -> Option<Bank<'c>> {
        let output = converter.output?;
        let volts = cx.power_tree().volts(output)?;
        let mut farads: BTreeMap<PartId, f64> = BTreeMap::new();
        for net in rail_of(cx, output, None) {
            for edge in cx.conduction().edges_at(net) {
                let Element::Capacitor(value) = edge.element else {
                    continue;
                };
                if !cx.power().is_ground(edge.far(net)) {
                    continue;
                }
                // The value of an array is that of one of its elements
                if cx.board().part(edge.part).pins.len() != 2 {
                    return None;
                }
                farads.insert(edge.part, value?);
            }
        }
        if farads.is_empty() {
            return None;
        }
        let (mut left, mut at_most) = (0.0, 0.0);
        for (part, value) in &farads {
            let by_curve = bias.left(*part, volts).filter(|l| l.curve.is_some());
            let estimate = value * kept(cx, *part, *value, volts.abs());
            left += by_curve.as_ref().map_or(estimate, |l| l.farads);
            at_most += by_curve.as_ref().map_or(*value, |l| l.farads);
        }
        Some(Bank {
            converter,
            output,
            volts,
            rated: farads.values().sum(),
            left,
            at_most,
            parts: farads.into_keys().collect(),
        })
    }

    fn figure<'a>(&self, cx: &'a Ctx, key: &str) -> Option<&'a Figure> {
        let entry = cx.part_data().get(self.converter.part)?;
        entry.data.figures.get(key)
    }

    /// `C1 and C2 (14.7 µF, about 10.8 µF at 3.3 V)`
    fn describe(&self, cx: &Ctx) -> String {
        let rated = about(self.rated, Unit::Farad);
        let names = designators(cx, self.parts.iter().copied());
        if self.derated() {
            format!(
                "{names} ({rated}, about {} at {})",
                about(self.left, Unit::Farad),
                format_si(self.volts, Unit::Volt)
            )
        } else {
            format!("{names} ({rated})")
        }
    }

    fn derated(&self) -> bool {
        self.left < self.rated * (1.0 - SAME_REL)
    }

    /// The finding on this bank, which needs `least` farads because of `why`
    fn finding<'x, 'a>(
        &self,
        cx: &'x Ctx<'a>,
        least: f64,
        why: &str,
    ) -> crate::finding::FindingBuilder<'x, 'a> {
        let b = cx.board();
        let mut f = cx
            .finding(&META)
            .part(self.converter.part)
            .net(self.output)
            .related_parts(self.parts.iter().copied())
            .message(format!(
                "{} has {} at its output {}, and needs about {} {why}",
                b.part(self.converter.part).designator,
                self.describe(cx),
                b.net(self.output).name,
                about(least, Unit::Farad),
            ))
            .input("rated", self.rated)
            .input("left", self.left)
            .input("least", least);
        if self.derated() {
            let loss = cx.param(&META, "bias_loss");
            f = f.fact(
                "ceramic capacitor loss at its rated voltage",
                format!("{:.0} %", 100.0 * loss),
                assumed(cx, &META, "bias_loss"),
            );
        }
        f
    }

    /// The finding on less capacitance than the datasheet asks for: a minimum for the rated value already allows for
    /// the bias. Where no more than what is left can meet an effective minimum, `RAIL-21` has the finding.
    fn below_least(&self, cx: &Ctx) -> Option<Finding> {
        let below = |farads: f64, least: f64| farads < least * (1.0 - SAME_REL);
        let effective = self.figure(cx, "output_cap_effective");
        let (figure, least) = match effective.and_then(|f| Some((f, f.min?))) {
            Some((figure, least)) if below(self.left, least) && !below(self.at_most, least) => {
                (figure, least)
            }
            Some(_) => return None,
            None => {
                let figure = self.figure(cx, "output_cap")?;
                (figure, figure.min.filter(|min| below(self.rated, *min))?)
            }
        };
        Some(
            self.finding(cx, least, "by its datasheet")
                .fact(
                    "least output capacitance",
                    format_si(least, Unit::Farad),
                    datasheet(figure),
                )
                .fix("more output capacitance, or ceramic capacitors of a larger case or a higher voltage rating")
                .build(),
        )
    }

    /// The finding on a step-down converter whose capacitors cannot supply a load step until the control loop answers
    fn below_step(&self, cx: &Ctx) -> Option<Finding> {
        if self.converter.kind != ConverterKind::Buck || self.volts <= 0.0 {
            return None;
        }
        let figure = self.figure(cx, "frequency")?;
        let hertz = figure.typ.or(figure.min).or(figure.max)?;
        let stated: Stated = output_current(cx, self.converter.part, self.output)?;
        let (share, droop) = (cx.param(&META, "load_step"), cx.param(&META, "max_droop"));
        let cycles = cx.param(&META, "loop_cycles");
        let step = stated.amperes * share;
        let fall = self.volts * droop;
        let least = cycles * step / (hertz * fall);
        if self.left >= least * (1.0 - SAME_REL) {
            return None;
        }
        let why = format!(
            "to fall by no more than {} in a load step of {}, which its loop answers after {cycles} cycles at {}",
            about(fall, Unit::Volt),
            about(step, Unit::Ampere),
            format_si(hertz, Unit::Hertz)
        );
        let percent = |share: f64| format!("{:.0} %", 100.0 * share);
        let f = self
            .finding(cx, least, &why)
            .fact(
                "switching frequency",
                format_si(hertz, Unit::Hertz),
                datasheet(figure),
            )
            .fact(
                "load step",
                format!("{} of the {}", percent(share), stated.describe(cx)),
                assumed(cx, &META, "load_step"),
            )
            .fact(
                "largest droop",
                percent(droop),
                assumed(cx, &META, "max_droop"),
            )
            .fact(
                "control loop response",
                format!("{cycles} cycles"),
                assumed(cx, &META, "loop_cycles"),
            )
            .input("step", step)
            .input("frequency", hertz);
        Some(
            stated
                .state(cx, f)
                .fix("more output capacitance near the load: ceramic capacitors of a higher voltage rating, or a polymer capacitor beside them")
                .build(),
        )
    }
}

/// The share of its capacitance a capacitor keeps at `volts`: all of it for an electrolytic or class 1 one, and for
/// one with no voltage rating
fn kept(cx: &Ctx, part: PartId, farads: f64, volts: f64) -> f64 {
    let value = cx.values().get(part);
    let ceramic = cx.classes().get(part) == PartClass::Capacitor { polarized: false };
    let class_2 = match dielectric(cx, part) {
        Some(code) => matches!(
            code.trim_start().as_bytes().first(),
            Some(b'X' | b'Y' | b'Z')
        ),
        None => farads >= CLASS_2_FROM,
    };
    if !ceramic || !class_2 {
        return 1.0;
    }
    let reference = &cx.board().part(part).designator;
    let in_value = value.ratings.iter().find(|r| r.unit == Unit::Volt);
    let rated = in_value.map(|r| r.value).or_else(|| {
        let field = component::stated(cx, part, "Voltage", default_var(reference, "Voltage"))?;
        quantity(&field.text, Unit::Volt)
    });
    match rated.filter(|rated| *rated > 0.0) {
        Some(rated) => 1.0 - cx.param(&META, "bias_loss") * (volts / rated).min(1.0),
        None => 1.0,
    }
}

/// The dielectric code in the value, else in the `Dielectric` field or its default, upper case
fn dielectric(cx: &Ctx, part: PartId) -> Option<String> {
    let reference = &cx.board().part(part).designator;
    cx.values()
        .get(part)
        .dielectric
        .clone()
        .or_else(|| {
            let var = default_var(reference, "Dielectric");
            component::stated(cx, part, "Dielectric", var).map(|s| s.text)
        })
        .map(|code| code.to_uppercase())
}

inventory::submit!(Registered(&Dec6));

#[cfg(test)]
mod tests {
    use super::Dec6;
    use crate::testing::{fingerprints_with, with_project};

    const SCH: &str = "dec-6_bulk_capacitance";

    #[test]
    fn too_little_for_a_load_step() {
        // U1 has 4.7 µF of 6.3 V, 3.5 µF of it at 3.3 V, for a step of 0.5 A; U3 has 100 µF for a step of 1.5 A at 150 kHz.
        // Right or not judged: U2 (10 µF), U4 (220 µF), U5 (more behind a ferrite bead), U6 (no stated current)
        let found = fingerprints_with(&Dec6, SCH, &with_project(SCH));
        assert_eq!(
            found,
            ["DEC-6:net +3V3_A|part U1", "DEC-6:net +5V_C|part U3"],
            "{found:?}"
        );
    }

    /// The findings on RT5760 converters whose part data has only `figure`, U3 apart
    fn with_figure(figure: &str) -> Vec<String> {
        let entry = format!(
            r#"
[docs]
EX = "Example converter"
[[part]]
name = "RT5760"
match = ["RT5760*"]
[part.figures]
{figure}
"#
        );
        let mut opts = with_project(SCH);
        opts.config
            .part_files
            .insert("example.toml".to_owned(), entry);
        let mut found = fingerprints_with(&Dec6, SCH, &opts);
        found.retain(|f| f != "DEC-6:net +5V_C|part U3");
        found
    }

    #[test]
    fn below_the_least_in_the_part_data() {
        // U6 has 1 µF of 10 V, about 0.83 µF of it at 3.3 V
        let u6 = ["DEC-6:net +3V3_F|part U6"];
        let found = with_figure(r#"output_cap = { min = 2e-6, doc = "EX table 1" }"#);
        assert_eq!(found, u6, "rated value below the least: {found:?}");
        let found = with_figure(r#"output_cap = { min = 1e-6, doc = "EX table 1" }"#);
        assert!(found.is_empty(), "rated value at the least: {found:?}");
        let found = with_figure(r#"output_cap_effective = { min = 0.9e-6, doc = "EX table 1" }"#);
        assert_eq!(found, u6, "effective value below the least: {found:?}");
        let found = with_figure(r#"output_cap_effective = { min = 2e-6, doc = "EX table 1" }"#);
        assert!(found.is_empty(), "RAIL-21 has U6: {found:?}");
    }
}
