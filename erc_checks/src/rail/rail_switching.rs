//! What `RAIL-12` and `RAIL-22` share: the switching frequency of a converter, from its part data or from the
//! resistor on the board that sets it, and the highest voltage at its input

use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::required::{Found, Owner, cases, find};
use crate::text::designators;
use erc_analysis::power_tree::Converter;
use erc_analysis::value::format_si;
use erc_model::part_data::{Figure, RequiredKind};
use erc_model::{NetId, PartId, Provenance, Unit};

/// Names of the pins whose resistor sets a converter's frequency
const FREQUENCY_PINS: &[&str] = &["RT", "FSW", "FREQ", "FSET", "RFREQ", "ROSC"];

/// A converter's switching frequency
pub(super) struct Frequency {
    pub hertz: f64,
    source: Provenance,
    /// The resistors that set it; empty for a fixed frequency
    set_by: Vec<PartId>,
}

impl Frequency {
    /// The frequency in the part data, else the one the resistor at the timing pin sets. `None` when the part data
    /// has neither, and when that resistor is missing or has no value.
    pub(super) fn of(cx: &Ctx, part: PartId) -> Option<Frequency> {
        let figures = &cx.part_data().get(part)?.data.figures;
        if let Some(fixed) = figures.get("frequency") {
            return Some(Frequency {
                hertz: typical(fixed)?,
                source: datasheet(fixed),
                set_by: Vec::new(),
            });
        }
        let product = figures.get("frequency_resistor")?;
        let hertz_ohms = typical(product)?;
        let set = [Owner::Timing, Owner::SetResistor]
            .into_iter()
            .flat_map(|owner| cases(cx, owner))
            .filter(|case| {
                case.part == part
                    && case.required.kind == RequiredKind::Resistor
                    && case.required.pins.iter().any(|name| sets_frequency(name))
            })
            .find_map(|case| match find(cx, &case) {
                Found::Fitted(fitted) => Some(fitted),
                _ => None,
            })?;
        let ohms = set.value.filter(|r| *r > 0.0)?;
        Some(Frequency {
            hertz: hertz_ohms / ohms,
            source: Provenance::Derived {
                rule: format!(
                    "{} of {}, {}",
                    designators(cx, set.parts.iter().copied()),
                    format_si(ohms, Unit::Ohm),
                    product.doc
                ),
            },
            set_by: set.parts,
        })
    }

    /// Adds the frequency to a finding's facts and inputs
    pub(super) fn state<'c, 'a>(
        &self,
        cx: &Ctx,
        part: PartId,
        f: FindingBuilder<'c, 'a>,
    ) -> FindingBuilder<'c, 'a> {
        f.related_parts(self.set_by.iter().copied())
            .fact(
                format!("{} switching frequency", cx.board().part(part).designator),
                format_si(self.hertz, Unit::Hertz),
                self.source.clone(),
            )
            .input("frequency", self.hertz)
    }
}

fn sets_frequency(pin: &str) -> bool {
    pin.split('/').any(|name| FREQUENCY_PINS.contains(&name))
}

/// The input and output of a step-down converter that makes a positive voltage
pub(super) struct Ratio {
    pub input: NetId,
    pub output: NetId,
    /// The highest voltage at the input
    pub input_max: f64,
    pub volts: f64,
}

impl Ratio {
    /// `None` when a voltage is not known, or the output is not a positive one below the highest input
    pub(super) fn of(cx: &Ctx, c: &Converter) -> Option<Ratio> {
        let (input, output) = (c.power_input?, c.output?);
        let tree = cx.power_tree();
        let input_max = tree.volts_max(input)?;
        let volts = tree.volts(output)?;
        (volts > 0.0 && input_max > volts).then_some(Ratio {
            input,
            output,
            input_max,
            volts,
        })
    }

    /// The part of a switching period the switch is on at the highest input
    pub(super) fn duty_min(&self) -> f64 {
        self.volts / self.input_max
    }

    /// Adds the output voltage to a finding's facts and inputs
    pub(super) fn state_output<'c, 'a>(
        &self,
        cx: &Ctx,
        f: FindingBuilder<'c, 'a>,
    ) -> FindingBuilder<'c, 'a> {
        state_volts(cx, f, self.output, "voltage", self.volts).input("output", self.volts)
    }

    /// Adds the highest input voltage to a finding's facts and inputs
    pub(super) fn state_input_max<'c, 'a>(
        &self,
        cx: &Ctx,
        f: FindingBuilder<'c, 'a>,
    ) -> FindingBuilder<'c, 'a> {
        state_volts(cx, f, self.input, "highest voltage", self.input_max)
            .input("input.max", self.input_max)
    }
}

fn state_volts<'c, 'a>(
    cx: &Ctx,
    f: FindingBuilder<'c, 'a>,
    net: NetId,
    what: &str,
    volts: f64,
) -> FindingBuilder<'c, 'a> {
    match cx.power_tree().voltage(net) {
        Some(stated) => f.fact(
            format!("{} {what}", cx.board().net(net).name),
            format_si(volts, Unit::Volt),
            stated.source.clone(),
        ),
        None => f,
    }
}

/// The typical value of a figure, else the middle of its range, else the one limit it has
pub(super) fn typical(figure: &Figure) -> Option<f64> {
    figure.typ.or(match (figure.min, figure.max) {
        (Some(min), Some(max)) => Some((min + max) / 2.0),
        (min, max) => min.or(max),
    })
}

pub(super) fn datasheet(figure: &Figure) -> Provenance {
    Provenance::Datasheet {
        doc: figure.doc.clone(),
    }
}
