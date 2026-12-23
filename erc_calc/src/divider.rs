//! Voltage dividers (RPT-6): the ratio and the tap voltage with tolerances, the load on both sides, and the highest
//! voltage that the resistors and the pins behind the tap take.
//!
//! `erc_analysis::divider` finds the dividers. [`Chain`] has the formulas, on plain numbers.

use crate::circuit::Circuit;
use crate::entry::{Axis, Cell, Curve, Entry, Figure, Item, Table, Value};
use crate::input::{InputKind, InputSpec, Inputs};
use crate::reading::{Known, Missing, Reading, Spread, compute};
use crate::registry::{Answer, Calculation};
use crate::unit::Unit;
use erc_analysis::divider::{Divider, Element, dividers};
use erc_analysis::graph::net_pins;
use erc_model::passive::PassiveParam;
use erc_model::{PartId, PinId};

/// How far the curve goes past the voltage on the board
const CURVE_PAST: f64 = 1.25;

/// Voltage dividers with everything that follows from their resistors
pub static CALC: Calculation = Calculation {
    name: "divider",
    title: "Voltage dividers",
    summary: "The ratio and tap voltage of each divider that an IC reads, and the highest voltage it takes.",
    features: &["RPT-6"],
    inputs: INPUTS,
    run,
};

const INPUTS: &[InputSpec] = &[InputSpec {
    key: "top",
    title: "Top voltage",
    help: "The voltage on top of the dividers. Without it, the voltage of the net on top counts.",
    kind: InputKind::Number {
        unit: Unit::Volt,
        default: None,
        min: -100e3,
        max: 100e3,
    },
}];

/// The resistors of a divider from the top down to the ground, as the formulas see them: how many are in parallel
/// in each step. The formulas take the resistances in that order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chain {
    /// The steps above the tap, the topmost first
    pub top: Vec<usize>,
    /// The steps below the tap, down to the ground
    pub bottom: Vec<usize>,
}

impl Chain {
    pub(crate) fn of(divider: &Divider) -> Chain {
        let count = |e: &Element| e.resistors.len();
        Chain {
            top: divider.top.elements.iter().rev().map(count).collect(),
            bottom: divider.bottom.elements.iter().map(count).collect(),
        }
    }

    /// The resistance of each step, ohms
    fn steps(&self, ohms: &[f64]) -> Vec<f64> {
        let mut rest = ohms;
        let sizes = self.top.iter().chain(&self.bottom);
        let step = sizes.map(|size| {
            let (step, others) = rest.split_at(*size);
            rest = others;
            parallel(step)
        });
        step.collect()
    }

    /// The resistance above and below the tap, ohms
    fn legs(&self, ohms: &[f64]) -> (f64, f64) {
        let steps = self.steps(ohms);
        let (top, bottom) = steps.split_at(self.top.len());
        (top.iter().sum(), bottom.iter().sum())
    }

    /// The share of the top voltage that the tap has
    pub fn ratio(&self, ohms: &[f64]) -> f64 {
        let (top, bottom) = self.legs(ohms);
        bottom / (top + bottom)
    }

    /// The impedance that the tap drives its load with: both legs in parallel, ohms
    pub fn source_ohms(&self, ohms: &[f64]) -> f64 {
        let (top, bottom) = self.legs(ohms);
        parallel(&[top, bottom])
    }

    /// The resistance from the top to the ground, ohms
    pub fn total_ohms(&self, ohms: &[f64]) -> f64 {
        self.steps(ohms).iter().sum()
    }

    /// The share of the top voltage across the resistor at place `at`
    pub fn share(&self, ohms: &[f64], at: usize) -> f64 {
        let mut end = 0;
        let step = self.top.iter().chain(&self.bottom).position(|size| {
            end += size;
            at < end
        });
        let steps = self.steps(ohms);
        steps[step.expect("a resistor of the chain")] / steps.iter().sum::<f64>()
    }
}

/// Resistors in parallel, ohms; 0 with a 0 Ω link among them
fn parallel(ohms: &[f64]) -> f64 {
    if ohms.contains(&0.0) {
        return 0.0;
    }
    1.0 / ohms.iter().map(|r| 1.0 / r).sum::<f64>()
}

fn run(cx: &Circuit, inputs: &Inputs) -> Answer {
    let found = dividers(cx.view, cx.classes, cx.values, cx.power);
    let entries = found.iter().map(|d| Found::of(cx, d, inputs).entry());
    Answer::of(
        entries.collect(),
        "The board has no voltage divider that an IC reads.",
    )
}

/// A divider of the board with what is known of it
struct Found<'a> {
    cx: &'a Circuit<'a>,
    divider: &'a Divider,
    chain: Chain,
    /// From the top down to the ground, in the order of [`Chain`]
    parts: Vec<PartId>,
    ohms: Vec<Reading>,
    /// The voltage on top
    volts: Reading,
    /// The IC pins on the tap, or behind a series resistor from it
    readers: Vec<PinId>,
}

/// What the highest voltage is held against: every tolerance at its worst
fn worst(reading: Reading) -> Reading {
    reading.map(|known| Known {
        spread: Spread::exact(known.spread.low),
        ..known
    })
}

/// The lowest of several limits; one that is not known makes the whole unknown
fn lowest(limits: Vec<Reading>, none: &str) -> Reading {
    let mut least: Option<Known> = None;
    for limit in limits {
        let limit = limit?;
        if least
            .as_ref()
            .is_none_or(|l| limit.spread.nominal < l.spread.nominal)
        {
            least = Some(limit);
        }
    }
    least.ok_or_else(|| Missing::new(none))
}

impl<'a> Found<'a> {
    fn of(cx: &'a Circuit<'a>, divider: &'a Divider, inputs: &Inputs) -> Found<'a> {
        let parts = divider.parts();
        let given = inputs.known("top", "Top voltage");
        let nets = std::iter::once(divider.tap).chain(divider.branches.iter().map(|b| b.end));
        let is_reader = |pin: &PinId| {
            let part = cx.board().pin(*pin).part;
            cx.view.fitted(part) && cx.classes.get(part).is_ic()
        };
        Found {
            cx,
            divider,
            chain: Chain::of(divider),
            ohms: parts.iter().map(|p| cx.main_value(*p)).collect(),
            parts,
            volts: given.map_or_else(|| cx.volts(divider.top.end), Ok),
            readers: nets
                .flat_map(|net| net_pins(cx.board(), net))
                .filter(is_reader)
                .collect(),
        }
    }

    /// A value computed from the resistors
    fn by_ohms(&self, unit: Unit, formula: impl Fn(&[f64]) -> f64) -> Reading {
        let ohms: Vec<&Reading> = self.ohms.iter().collect();
        compute(unit, &ohms, formula)
    }

    /// A value computed from another one, which comes first, and the resistors
    fn by_ohms_and(
        &self,
        unit: Unit,
        first: &Reading,
        formula: impl Fn(f64, &[f64]) -> f64,
    ) -> Reading {
        let all: Vec<&Reading> = std::iter::once(first).chain(&self.ohms).collect();
        compute(unit, &all, |v| formula(v[0], &v[1..]))
    }

    fn entry(&self) -> Entry {
        let cx = self.cx;
        let (tap, top) = (self.divider.tap, self.divider.top.end);
        let title = format!("{} from {}", cx.net_name(tap), cx.net_name(top));
        let readers = self.readers.iter().map(|p| cx.board().pin(*p).part);
        let mut entry = Entry::new(title)
            .about([tap, top])
            .about(self.parts.iter().copied())
            .about(readers);

        let limits: Vec<Reading> = (0..self.parts.len()).map(|at| self.limit(at)).collect();
        let by_resistors = lowest(
            // A 0 Ω link has no voltage across it
            (0..self.parts.len())
                .filter(|at| !self.is_link(*at))
                .map(|at| limits[at].clone())
                .collect(),
            "The divider has no resistor with a voltage across it.",
        );
        let by_pins = self.limit_of_pins();
        entry.figures = self.figures(&by_resistors, &by_pins);
        entry.tables.push(self.resistors(&limits));
        entry.curves.extend(self.curve());
        entry.notes = self.notes(&by_resistors, &by_pins);
        entry
    }

    fn figures(&self, by_resistors: &Reading, by_pins: &Reading) -> Vec<Figure> {
        let chain = &self.chain;
        let tap = self.by_ohms_and(Unit::Volt, &self.volts, |v, r| v * chain.ratio(r));
        let current = self.by_ohms_and(Unit::Ampere, &self.volts, |v, r| v / chain.total_ohms(r));
        let leakage = self.leakage();
        let shift = self.by_ohms_and(Unit::Volt, &leakage, |i, r| i * chain.source_ohms(r));
        vec![
            Figure::new(
                "Tap voltage",
                "The voltage on the tap without a load.",
                &tap,
            ),
            Figure::new(
                "Top voltage",
                "The voltage that the divider divides.",
                &self.volts,
            ),
            Figure::new(
                "Ratio",
                "The tap voltage as a share of the top voltage.",
                &self.by_ohms(Unit::One, |r| chain.ratio(r)),
            ),
            Figure::new(
                "Coefficient",
                "The factor from the tap voltage back to the top voltage, for the firmware that reads the tap.",
                &self.by_ohms(Unit::One, |r| 1.0 / chain.ratio(r)),
            ),
            Figure::new(
                "Source impedance",
                "The resistance that the pin on the tap sees: both sides of the divider in parallel.",
                &self.by_ohms(Unit::Ohm, |r| chain.source_ohms(r)),
            ),
            Figure::new(
                "Divider current",
                "The current that the divider takes from the net on its top.",
                &current,
            ),
            Figure::new(
                "Shift by leakage",
                "How far the leakage current of the pins on the tap can move the tap voltage, up or down.",
                &shift,
            ),
            Figure::new(
                "Highest voltage, resistors",
                "The highest top voltage at which no resistor is over its working voltage or its power, with the tolerances at their worst.",
                by_resistors,
            ),
            Figure::new(
                "Highest voltage, pins",
                "The highest top voltage at which no pin on the tap is over the voltage it may see, with the tolerances at their worst.",
                by_pins,
            ),
        ]
    }

    /// Whether the resistor at a place is a 0 Ω link
    fn is_link(&self, at: usize) -> bool {
        self.ohms[at]
            .as_ref()
            .is_ok_and(|known| known.spread.nominal == 0.0)
    }

    /// The highest top voltage that one resistor takes: by its working voltage and its rated power
    fn limit(&self, at: usize) -> Reading {
        let part = self.parts[at];
        let ratings = [
            (PassiveParam::WorkingVoltage, Unit::Volt),
            (PassiveParam::Power, Unit::Watt),
        ];
        let [volts, watts] =
            ratings.map(|(param, unit)| self.cx.param(part, param, unit, f64::min));
        let share = |r: &[f64]| self.chain.share(r, at);
        let by_volts = self.by_ohms_and(Unit::Volt, &volts, |v, r| v / share(r));
        // P = U² / R at the resistor
        let by_watts = self.by_ohms_and(Unit::Volt, &watts, |p, r| (p * r[at]).sqrt() / share(r));
        lowest(vec![worst(by_volts), worst(by_watts)], "It has no rating.")
    }

    /// The highest top voltage at which every pin behind the tap is in its range
    fn limit_of_pins(&self) -> Reading {
        let cx = self.cx;
        if self.volts.as_ref().is_ok_and(|v| v.spread.nominal < 0.0) {
            return Err(Missing::new(
                "The top voltage is negative, and part data only states how high a pin may go.",
            ));
        }
        let limit = |pin: &PinId| {
            let model = cx.pins.get(*pin);
            let supply = model.and_then(|m| m.supply.as_ref());
            // A limit such as the supply plus 0.3 V is lowest with the supply at its lowest
            let supply = supply.and_then(|net| cx.volts(net.value).ok());
            let highest = model
                .and_then(|m| m.highest_volts(supply.map(|v| v.spread.low)))
                .ok_or_else(|| {
                    Missing::new(format!(
                        "No source states the highest voltage of {}: a part file for its MPN would.",
                        cx.pin_name(*pin)
                    ))
                })?;
            let name = format!("{} highest voltage", cx.pin_name(*pin));
            let spread = Spread::exact(highest.value);
            Ok(Known::input(name, spread, Unit::Volt, highest.source))
        };
        let limits = self.readers.iter().map(limit).collect();
        let pin = lowest(limits, "No pin is on the tap.");
        worst(self.by_ohms_and(Unit::Volt, &pin, |v, r| v / self.chain.ratio(r)))
    }

    /// The leakage of all pins behind the tap together
    fn leakage(&self) -> Reading {
        let of_pin = |pin: &PinId| {
            let name = self.cx.pin_name(*pin);
            let model = self.cx.pins.get(*pin);
            let fact = model.and_then(|m| m.leakage.as_ref()).ok_or_else(|| {
                Missing::new(format!(
                    "No source states the leakage current of {name}: a part file for its MPN would."
                ))
            })?;
            let spread = Spread::exact(fact.value);
            let name = format!("{name} leakage");
            Ok(Known::input(
                name,
                spread,
                Unit::Ampere,
                fact.source.clone(),
            ))
        };
        let pins: Vec<Reading> = self.readers.iter().map(of_pin).collect();
        let pins: Vec<&Reading> = pins.iter().collect();
        compute(Unit::Ampere, &pins, |amps| amps.iter().sum())
    }

    fn resistors(&self, limits: &[Reading]) -> Table {
        let mut table = Table::new(
            "Resistors",
            &[
                ("Part", "From the top down to the ground"),
                ("Value", "The resistance"),
                ("Voltage", "The voltage across it"),
                ("Power", "The power it turns into heat"),
                (
                    "Highest top voltage",
                    "The top voltage that brings this resistor to its working voltage or its rated power",
                ),
            ],
        );
        for (at, part) in self.parts.iter().enumerate() {
            let share = |r: &[f64]| self.chain.share(r, at);
            let volts = self.by_ohms_and(Unit::Volt, &self.volts, |v, r| v * share(r));
            let watts = match self.is_link(at) {
                true => volts.clone().map(|known| Known {
                    unit: Unit::Watt,
                    ..known
                }),
                false => self.by_ohms_and(Unit::Watt, &self.volts, |v, r| {
                    (v * share(r)).powi(2) / r[at]
                }),
            };
            let limit = match self.is_link(at) {
                true => Value::text("no limit").into(),
                false => Cell::from(limits[at].clone()),
            };
            table.row(vec![
                Cell::item(Item::Part(*part)),
                self.ohms[at].clone().into(),
                volts.into(),
                watts.into(),
                limit,
            ]);
        }
        table
    }

    /// The tap voltage over the top voltage, with the tolerances as two more lines
    fn curve(&self) -> Option<Curve> {
        let top = self.volts.as_ref().ok()?.spread;
        let ratio = self
            .by_ohms(Unit::One, |r| self.chain.ratio(r))
            .ok()?
            .spread;
        if top.nominal == 0.0 {
            return None;
        }
        let end = top.nominal * CURVE_PAST;
        let over = (end.min(0.0), end.max(0.0), 2);
        let x = Axis::linear("Top voltage", Unit::Volt);
        let mut curve = Curve::new("Tap voltage", x, Axis::linear("Tap voltage", Unit::Volt)).line(
            "Nominal",
            over,
            |v| v * ratio.nominal,
        );
        if !ratio.is_exact() {
            curve = curve
                .line("Lowest", over, |v| v * ratio.low)
                .line("Highest", over, |v| v * ratio.high);
        }
        Some(curve.mark("On this board", top.nominal, top.nominal * ratio.nominal))
    }

    fn notes(&self, by_resistors: &Reading, by_pins: &Reading) -> Vec<String> {
        let cx = self.cx;
        let mut notes = Vec::new();
        for (limit, what) in [
            (by_resistors, "the resistors take"),
            (by_pins, "the pins on the tap may see"),
        ] {
            if let (Ok(top), Ok(limit)) = (&self.volts, limit)
                && top.spread.peak() > limit.spread.nominal
            {
                notes.push(format!("The top voltage is higher than {what}."));
            }
        }
        let names = |parts: Vec<PartId>| {
            let names: Vec<&str> = parts.iter().map(|p| cx.part_name(*p)).collect();
            names.join(", ")
        };
        for branch in &self.divider.branches {
            let through = names(branch.resistors().map(|r| r.part).collect());
            notes.push(format!(
                "The tap also connects to {} through {through}. The figures assume that no current flows there.",
                cx.net_name(branch.end),
            ));
        }
        notes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} is not {b}");
    }

    #[test]
    fn a_divider_of_two_resistors() {
        let chain = Chain {
            top: vec![1],
            bottom: vec![1],
        };
        let ohms = [30e3, 10e3];
        close(chain.ratio(&ohms), 0.25);
        close(chain.source_ohms(&ohms), 7500.0);
        close(chain.total_ohms(&ohms), 40e3);
        close(chain.share(&ohms, 0), 0.75);
        close(chain.share(&ohms, 1), 0.25);
    }

    #[test]
    fn a_chain_with_two_in_parallel() {
        // 1 MΩ, 1 MΩ, 1.99 MΩ over 20 kΩ parallel to 20 kΩ: 10 kΩ of 4 MΩ
        let chain = Chain {
            top: vec![1, 1, 1],
            bottom: vec![2],
        };
        let ohms = [1e6, 1e6, 1.99e6, 20e3, 20e3];
        close(chain.ratio(&ohms), 0.0025);
        close(chain.share(&ohms, 2), 0.4975);
        close(chain.share(&ohms, 3), 0.0025);
        close(chain.share(&ohms, 4), 0.0025);
    }
}
