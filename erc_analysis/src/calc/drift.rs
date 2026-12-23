//! What a resistor moves by: with temperature, over its life and by its own heat, and what that does to a ratio or to
//! the part it serves.
//!
//! All shares are fractions (0.01 for 1 %), all temperatures °C, all differences K.

use erc_model::part_data::Figure;

/// The temperature a resistance and its tolerance are given at, °C
pub const ROOM: f64 = 25.0;

/// Kelvins between 0 °C and absolute zero
const ZERO_CELSIUS: f64 = 273.15;

/// The farthest that a range of temperatures goes from [`ROOM`], K
pub fn swing(ambient: (f64, f64)) -> f64 {
    (ambient.0 - ROOM).abs().max((ambient.1 - ROOM).abs())
}

/// The change of a resistance over `kelvin` at a temperature coefficient of `ppm` per kelvin, and what it loses or
/// gains over its life, both to the same side
pub fn drift(ppm: f64, kelvin: f64, life: f64) -> f64 {
    ppm.abs() * 1e-6 * kelvin.abs() + life.abs()
}

/// How far a figure goes from its typical value, to the farther side. `None` without a typical value, or without a
/// limit.
pub fn own_error(figure: &Figure) -> Option<f64> {
    let typ = figure.typ.filter(|t| *t != 0.0)?;
    [figure.min, figure.max]
        .into_iter()
        .flatten()
        .map(|limit| ((limit - typ) / typ).abs())
        .reduce(f64::max)
}

/// How much of a small change of one resistor arrives at the ratio of a divider or at the gain of a feedback
/// network: `ratio` is the share of the voltage that the divider passes. A divider that passes nearly all of it hardly
/// feels its resistors.
pub fn into_ratio(ratio: f64) -> f64 {
    (1.0 - ratio).clamp(0.0, 1.0)
}

/// How much warmer than the air a part is that turns `watts` into heat, with its dissipation constant in W/K. `None`
/// for a constant that is no positive number.
pub fn self_heating(watts: f64, dissipation: f64) -> Option<f64> {
    (dissipation > 0.0).then(|| watts / dissipation)
}

/// The resistance of an NTC thermistor of `ohms` at 25 °C at another temperature, by its B value
pub fn ntc_ohms(ohms: f64, b: f64, celsius: f64) -> f64 {
    let inverse = |t: f64| 1.0 / (t + ZERO_CELSIUS);
    ohms * (b * (inverse(celsius) - inverse(ROOM))).exp()
}

/// The temperature at which that thermistor has a resistance of `wanted`, °C
pub fn ntc_celsius(ohms: f64, b: f64, wanted: f64) -> f64 {
    1.0 / (1.0 / (ROOM + ZERO_CELSIUS) + (wanted / ohms).ln() / b) - ZERO_CELSIUS
}

/// The power in one of two resistors in series, the one of `ohms`, with `volts` across both
pub fn divided_power(volts: f64, ohms: f64, partner: f64) -> f64 {
    let amps = volts / (ohms + partner);
    amps * amps * ohms
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-3 * b.abs().max(1e-9), "{a} is not {b}");
    }

    fn figure(min: Option<f64>, typ: Option<f64>, max: Option<f64>) -> Figure {
        Figure {
            min,
            typ,
            max,
            doc: "DS1 p. 1".to_owned(),
        }
    }

    #[test]
    fn drift_adds_temperature_and_life() {
        close(swing((-40.0, 85.0)), 65.0);
        close(swing((0.0, 85.0)), 60.0);
        close(drift(-100.0, 60.0, 0.0), 0.006);
        close(drift(25.0, 60.0, 0.0005), 0.002);
    }

    #[test]
    fn own_error_is_the_farther_side() {
        let vref = figure(Some(0.98), Some(1.0), Some(1.01));
        close(own_error(&vref).unwrap(), 0.02);
        assert_eq!(own_error(&figure(Some(0.98), None, Some(1.02))), None);
        assert_eq!(own_error(&figure(None, Some(1.0), None)), None);
    }

    #[test]
    fn a_ratio_near_one_hides_its_resistors() {
        close(into_ratio(0.8), 0.2);
        close(into_ratio(0.1), 0.9);
    }

    #[test]
    fn a_thermistor_warms_itself() {
        // 1 kΩ from 5 V through 1 kΩ: 6.25 mW
        let watts = divided_power(5.0, 1e3, 1e3);
        close(watts, 6.25e-3);
        close(self_heating(watts, 1e-3).unwrap(), 6.25);
        assert_eq!(self_heating(watts, 0.0), None);
        // A B value of 3435 K makes 10 kΩ about 4.1 kΩ at 50 °C
        close(ntc_ohms(10e3, 3435.0, 25.0), 10e3);
        let hot = ntc_ohms(10e3, 3435.0, 50.0);
        assert!((hot - 4.1e3).abs() < 100.0, "{hot}");
        close(ntc_celsius(10e3, 3435.0, hot), 50.0);
    }
}
