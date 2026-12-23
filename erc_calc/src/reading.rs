//! A value as a calculation works with it: nominal, lowest and highest, with every input it rests on; or the reason
//! why there is none. [`compute`] does the arithmetic, so that a calculation neither loses a source nor turns an
//! unknown into a number.

use crate::entry::{Input, Value};
use crate::unit::Unit;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Up to this many inputs with a tolerance, every combination of their ends is computed; the number doubles with each
const CORNER_INPUTS_MAX: usize = 12;

/// A nominal value and what the tolerances make of it, in the base unit
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spread {
    pub low: f64,
    pub nominal: f64,
    pub high: f64,
}

impl Spread {
    /// A value without a tolerance
    pub fn exact(value: f64) -> Spread {
        Spread {
            low: value,
            nominal: value,
            high: value,
        }
    }

    /// The span of three values in any order, `nominal` the one to compute with
    pub fn new(a: f64, nominal: f64, b: f64) -> Spread {
        Spread {
            low: a.min(b).min(nominal),
            nominal,
            high: a.max(b).max(nominal),
        }
    }

    /// `nominal` with a tolerance of `percent` both ways
    pub fn tolerance(nominal: f64, percent: f64) -> Spread {
        let off = nominal * percent / 100.0;
        Spread::new(nominal - off, nominal, nominal + off)
    }

    pub fn is_exact(self) -> bool {
        self.low == self.high
    }

    /// The largest of the three without its sign
    pub fn peak(self) -> f64 {
        self.low.abs().max(self.high.abs())
    }

    fn is_finite(self) -> bool {
        self.low.is_finite() && self.nominal.is_finite() && self.high.is_finite()
    }
}

/// Why a value is not known, as a sentence: what is missing and what would give it
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Missing(pub String);

impl Missing {
    pub fn new(reason: impl Into<String>) -> Missing {
        Missing(reason.into())
    }
}

impl fmt::Display for Missing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Missing {}

/// A value that is known, with every input it rests on
#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    pub spread: Spread,
    pub unit: Unit,
    pub inputs: Vec<Input>,
}

/// A value, or why there is none
pub type Reading = Result<Known, Missing>;

impl Known {
    /// A value that is an input by itself, called `name` where the sources are listed
    pub fn input(
        name: impl Into<String>,
        spread: Spread,
        unit: Unit,
        source: erc_model::Provenance,
    ) -> Known {
        Known {
            spread,
            unit,
            inputs: vec![Input::new(name, Value::number(spread, unit), source)],
        }
    }

    /// A value that no source gives and the calculation assumes: `rule` says what is assumed and why
    pub fn assumed(
        name: impl Into<String>,
        spread: Spread,
        unit: Unit,
        rule: impl Into<String>,
    ) -> Known {
        let source = erc_model::Provenance::Assumed { rule: rule.into() };
        Known::input(name, spread, unit, source)
    }
}

/// Computes a value from others. `formula` gets one number for each of `from`, in their order. It is computed at the
/// nominal values, and at the ends of the tolerances for the lowest and highest result.
///
/// The ends are right for a formula that only rises or only falls with each input, which holds for the formulas of
/// circuits short of a resonance. Give each physical value once, so that it does not vary against itself:
/// `r2 / (r1 + r2)` from `[r1, r2]`, not from `[r2, r1 + r2]`.
///
/// # Errors
///
/// The first of `from` that is missing, or a result that is no finite number.
pub fn compute(unit: Unit, from: &[&Reading], formula: impl Fn(&[f64]) -> f64) -> Reading {
    let mut known = Vec::with_capacity(from.len());
    for reading in from {
        known.push(reading.as_ref().map_err(Clone::clone)?);
    }
    let spreads: Vec<Spread> = known.iter().map(|k| k.spread).collect();
    let spread = at_ends(&spreads, formula);
    if !spread.is_finite() {
        return Err(Missing::new(
            "The result is no finite number: an input is zero or out of the range of the formula.",
        ));
    }
    let mut inputs: Vec<Input> = Vec::new();
    for input in known.iter().flat_map(|k| &k.inputs) {
        if !inputs.contains(input) {
            inputs.push(input.clone());
        }
    }
    Ok(Known {
        spread,
        unit,
        inputs,
    })
}

/// The formula at the nominal values and the lowest and highest of what it gives at the ends
fn at_ends(from: &[Spread], formula: impl Fn(&[f64]) -> f64) -> Spread {
    let nominal: Vec<f64> = from.iter().map(|s| s.nominal).collect();
    let middle = formula(&nominal);
    let loose: Vec<usize> = (0..from.len()).filter(|i| !from[*i].is_exact()).collect();
    let end = |i: usize, is_high: bool| if is_high { from[i].high } else { from[i].low };
    let mut results = vec![middle];
    if loose.len() <= CORNER_INPUTS_MAX {
        for corner in 0..1usize << loose.len() {
            let mut at = nominal.clone();
            for (bit, i) in loose.iter().enumerate() {
                at[*i] = end(*i, corner >> bit & 1 == 1);
            }
            results.push(formula(&at));
        }
    } else {
        // Too many corners: each input goes to the end where it alone raises the result, then to the other
        let (mut lowest, mut highest) = (nominal.clone(), nominal.clone());
        for i in loose {
            let alone = |is_high: bool| {
                let mut at = nominal.clone();
                at[i] = end(i, is_high);
                formula(&at)
            };
            let rises = alone(true) >= alone(false);
            highest[i] = end(i, rises);
            lowest[i] = end(i, !rises);
        }
        results.extend([formula(&lowest), formula(&highest)]);
    }
    // A result that is no number stays one, where `min` and `max` would drop it
    if results.iter().any(|r| !r.is_finite()) {
        return Spread::exact(f64::NAN);
    }
    Spread {
        low: results.iter().copied().fold(middle, f64::min),
        nominal: middle,
        high: results.iter().copied().fold(middle, f64::max),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ohms(name: &str, nominal: f64, percent: f64) -> Reading {
        let spread = Spread::tolerance(nominal, percent);
        Ok(Known::assumed(name, spread, Unit::Ohm, "test"))
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} is not {b}");
    }

    #[test]
    fn the_ends_of_a_ratio() {
        let (top, bottom) = (ohms("R1", 30e3, 1.0), ohms("R2", 10e3, 1.0));
        let ratio = compute(Unit::One, &[&top, &bottom], |r| r[1] / (r[0] + r[1])).unwrap();
        close(ratio.spread.nominal, 0.25);
        // 9.9 kΩ under 30.3 kΩ, and 10.1 kΩ under 29.7 kΩ
        close(ratio.spread.low, 9.9 / 40.2);
        close(ratio.spread.high, 10.1 / 39.8);
        assert_eq!(ratio.inputs.len(), 2);
    }

    #[test]
    fn many_inputs_have_the_same_ends() {
        let many: Vec<Reading> = (0..CORNER_INPUTS_MAX + 3)
            .map(|i| ohms(&format!("R{i}"), 1e3, 5.0))
            .collect();
        let many: Vec<&Reading> = many.iter().collect();
        let last = many.len() - 1;
        let share = |r: &[f64]| r[last] / r.iter().sum::<f64>();
        let found = compute(Unit::One, &many, share).unwrap().spread;
        let others = last as f64;
        close(found.low, 950.0 / (950.0 + others * 1050.0));
        close(found.high, 1050.0 / (1050.0 + others * 950.0));
    }

    #[test]
    fn a_missing_input_gives_its_reason() {
        let missing = Err(Missing::new("R2 has no value."));
        let found = compute(Unit::Ohm, &[&ohms("R1", 1.0, 0.0), &missing], |r| {
            r[0] + r[1]
        });
        assert_eq!(found, Err(Missing::new("R2 has no value.")));
    }

    #[test]
    fn a_division_by_zero_is_unknown() {
        let zero = ohms("R1", 0.0, 0.0);
        assert!(compute(Unit::Ampere, &[&zero], |r| 5.0 / r[0]).is_err());
        assert!(compute(Unit::One, &[&zero], |r| r[0] / r[0]).is_err());
    }
}
