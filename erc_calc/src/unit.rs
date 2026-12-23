//! The units of figures and axes, and how a value is written in them.

use serde::{Deserialize, Serialize};

/// How many significant digits a value is written with
const DIGITS: usize = 4;

/// The SI prefixes from the largest down
const PREFIXES: &[(f64, &str)] = &[
    (1e9, "G"),
    (1e6, "M"),
    (1e3, "k"),
    (1.0, ""),
    (1e-3, "m"),
    (1e-6, "µ"),
    (1e-9, "n"),
    (1e-12, "p"),
];

/// The unit of a value. Values are in the base unit: 4700 for 4.7 kΩ, 5 for 5 %.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    /// A ratio or a count
    One,
    Ohm,
    Farad,
    Henry,
    Volt,
    Ampere,
    Watt,
    Hertz,
    Second,
    Joule,
    /// Charge, the gate charge of a MOSFET
    Coulomb,
    /// A temperature
    Celsius,
    /// A difference of temperatures
    Kelvin,
    Percent,
    Ppm,
    Decibel,
    /// An angle, the phase of a filter
    Degree,
    Hour,
    Year,
}

impl Unit {
    /// The sign after a value; empty for [`Unit::One`]
    pub fn symbol(self) -> &'static str {
        match self {
            Unit::One => "",
            Unit::Ohm => "Ω",
            Unit::Farad => "F",
            Unit::Henry => "H",
            Unit::Volt => "V",
            Unit::Ampere => "A",
            Unit::Watt => "W",
            Unit::Hertz => "Hz",
            Unit::Second => "s",
            Unit::Joule => "J",
            Unit::Coulomb => "C",
            Unit::Celsius => "°C",
            Unit::Kelvin => "K",
            Unit::Percent => "%",
            Unit::Ppm => "ppm",
            Unit::Decibel => "dB",
            Unit::Degree => "°",
            Unit::Hour => "h",
            Unit::Year => "years",
        }
    }

    /// Whether a value takes an SI prefix (`4.7 kΩ`); no other unit does
    fn has_prefix(self) -> bool {
        !matches!(
            self,
            Unit::One
                | Unit::Celsius
                | Unit::Kelvin
                | Unit::Percent
                | Unit::Ppm
                | Unit::Decibel
                | Unit::Degree
                | Unit::Hour
                | Unit::Year
        )
    }

    /// A value in this unit to four significant digits: `4.7 kΩ`, `-3.01 dB`, `0.25`
    pub fn show(self, value: f64) -> String {
        let rounded = round(value);
        let (scale, prefix) = match self.has_prefix() && rounded != 0.0 {
            true => PREFIXES
                .iter()
                .find(|(scale, _)| rounded.abs() >= *scale * (1.0 - f64::EPSILON))
                .copied()
                .unwrap_or((1e-12, "p")),
            false => (1.0, ""),
        };
        let number = plain(round(rounded / scale));
        match self {
            Unit::One => number,
            Unit::Degree => format!("{number}°"),
            _ => format!("{number} {prefix}{}", self.symbol()),
        }
    }
}

impl From<erc_model::Unit> for Unit {
    fn from(unit: erc_model::Unit) -> Unit {
        match unit {
            erc_model::Unit::Ohm => Unit::Ohm,
            erc_model::Unit::Farad => Unit::Farad,
            erc_model::Unit::Henry => Unit::Henry,
            erc_model::Unit::Volt => Unit::Volt,
            erc_model::Unit::Ampere => Unit::Ampere,
            erc_model::Unit::Hertz => Unit::Hertz,
            erc_model::Unit::Watt => Unit::Watt,
        }
    }
}

/// To [`DIGITS`] significant digits
fn round(value: f64) -> f64 {
    // Through the text, so that the result is the number nearest to its digits
    format!("{value:.*e}", DIGITS - 1)
        .parse()
        .expect("a number reads back from its own text")
}

/// A number without trailing zeros, very small and very large ones with an exponent
fn plain(value: f64) -> String {
    let size = value.abs();
    if value == 0.0 {
        "0".to_owned()
    } else if (1e-4..1e7).contains(&size) {
        format!("{value}")
    } else {
        format!("{value:e}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_with_their_unit() {
        for (unit, value, want) in [
            (Unit::Ohm, 4700.0, "4.7 kΩ"),
            (Unit::Ohm, 0.0, "0 Ω"),
            (Unit::Ohm, 999.96, "1 kΩ"),
            (Unit::Farad, 100e-9, "100 nF"),
            (Unit::Volt, -3.33333, "-3.333 V"),
            (Unit::Ampere, 1.5e-13, "0.15 pA"),
            (Unit::Percent, 0.123456, "0.1235 %"),
            (Unit::Celsius, 85.0, "85 °C"),
            (Unit::One, 1.0 / 3.0, "0.3333"),
            (Unit::One, 12346.0, "12350"),
            (Unit::One, 2.5e-6, "2.5e-6"),
            (Unit::Decibel, -3.0103, "-3.01 dB"),
            (Unit::Degree, -45.0, "-45°"),
        ] {
            assert_eq!(unit.show(value), want);
        }
    }
}
