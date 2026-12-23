//! Currents in the power stage of a step-down or step-up converter: the ripple in its inductor, and the RMS current
//! that its input and output capacitors carry between them.
//!
//! The formulas hold while the inductor current does not stop within a period (continuous conduction). The duty cycle
//! is that of a converter without losses; a real one is on a little longer. All values are in SI units.

use std::f64::consts::PI;

/// Which way a converter moves the voltage
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topology {
    Buck,
    Boost,
}

/// The working point of a converter
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    pub topology: Topology,
    /// V
    pub input: f64,
    /// V
    pub output: f64,
    /// The output current, A
    pub load: f64,
}

impl Stage {
    /// `None` when a value is not positive, or the output is not on the side of the input that the topology needs
    pub fn of(topology: Topology, input: f64, output: f64, load: f64) -> Option<Stage> {
        let positive = [input, output, load].iter().all(|v| *v > 0.0);
        let reaches = match topology {
            Topology::Buck => output < input,
            Topology::Boost => output > input,
        };
        (positive && reaches).then_some(Stage {
            topology,
            input,
            output,
            load,
        })
    }

    /// The share of a period that the switch is on, without losses: `Vout / Vin` for a step-down converter,
    /// `1 - Vin / Vout` for a step-up one (TI SLVA477C, equation 1, and SLVA372D, equation 1, at an efficiency of 1)
    pub fn duty(&self) -> f64 {
        match self.topology {
            Topology::Buck => self.output / self.input,
            Topology::Boost => 1.0 - self.input / self.output,
        }
    }

    /// The mean inductor current, A: the load of a step-down converter, `Iout / (1 - D)` in a step-up one
    pub fn inductor_mean(&self) -> f64 {
        match self.topology {
            Topology::Buck => self.load,
            Topology::Boost => self.load / (1.0 - self.duty()),
        }
    }

    /// The ripple of the inductor current from peak to peak, A: `(Vin - Vout) · D / (f · L)` in a step-down converter
    /// (TI SLVA477C, equation 2), `Vin · D / (f · L)` in a step-up one (TI SLVA372D, equation 2). It does not depend on
    /// the load. `None` for a frequency or an inductance that is not positive.
    pub fn inductor_ripple(&self, hertz: f64, henries: f64) -> Option<f64> {
        let across = match self.topology {
            Topology::Buck => self.input - self.output,
            Topology::Boost => self.input,
        };
        (hertz > 0.0 && henries > 0.0).then(|| across * self.duty() / (hertz * henries))
    }

    /// Whether the inductor current stays above zero with a ripple of `ripple` from peak to peak: only then do the
    /// RMS currents hold for a converter that does not let its current reverse
    pub fn is_continuous(&self, ripple: f64) -> bool {
        ripple / 2.0 <= self.inductor_mean()
    }

    /// The shape of the current in the input capacitors
    pub fn input_wave(&self) -> Wave {
        match self.topology {
            Topology::Buck => Wave::Pulses,
            Topology::Boost => Wave::Triangle,
        }
    }

    /// The shape of the current in the output capacitors
    pub fn output_wave(&self) -> Wave {
        match self.topology {
            Topology::Buck => Wave::Triangle,
            Topology::Boost => Wave::Pulses,
        }
    }

    /// The RMS current in all the input capacitors together, A, when they carry the whole ripple.
    ///
    /// A step-down converter takes its current in pulses: `sqrt(Iout² · D · (1 - D) + D · ΔI² / 12)` (TI SLYT670,
    /// equation 3). A step-up one takes the inductor current, whose triangle has `ΔI / sqrt(12)` (as TI SLVA057 has it
    /// for the same triangle at the output of a step-down converter). A `ripple` of zero gives the least that it can
    /// be.
    pub fn input_rms(&self, ripple: f64) -> f64 {
        match self.topology {
            Topology::Buck => pulsed(self.load, self.duty(), ripple),
            Topology::Boost => triangle(ripple),
        }
    }

    /// The RMS current in all the output capacitors together, A, when they carry the whole ripple.
    ///
    /// A step-down converter gives them the triangle of the inductor current, `ΔI / sqrt(12)` (TI SLVA057, component
    /// selection, output capacitance). A step-up one charges them in pulses: `Iout · sqrt(D / (1 - D))` (TI SLVA061,
    /// component selection, output capacitance), and the ripple on top of the pulses as SLYT670 adds it. A `ripple`
    /// of zero gives the least that it can be.
    pub fn output_rms(&self, ripple: f64) -> f64 {
        match self.topology {
            Topology::Buck => triangle(ripple),
            Topology::Boost => pulsed(self.inductor_mean(), 1.0 - self.duty(), ripple),
        }
    }
}

/// The shape of the alternating current in the capacitors of a converter
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wave {
    /// The current that a switch lets through while it is on
    Pulses,
    /// The ripple of the inductor
    Triangle,
}

/// How many harmonics [`Wave::share`] adds up one by one; the current above them is shared as the last of them is
const HARMONICS: u32 = 40;

impl Wave {
    /// The share of the RMS current that one of several parallel capacitors carries, for a switch that is on for
    /// `duty` of the period. `part` gives the share it has of the current at a harmonic, by its number: 1 is the
    /// switching frequency. The weight of each harmonic is its share of the power in the Fourier series of a
    /// rectangular or a triangular wave.
    pub fn share(self, duty: f64, part: impl Fn(f64) -> f64) -> f64 {
        let on = duty * (1.0 - duty);
        let mut left = 1.0;
        let mut squares = 0.0;
        for n in 1..=HARMONICS {
            let n = f64::from(n);
            let turn = n * PI;
            let sine = (turn * duty).sin();
            let weight = match self {
                Wave::Pulses => 2.0 * (sine / turn).powi(2) / on,
                Wave::Triangle => 6.0 * (sine / (turn * turn * on)).powi(2),
            };
            left -= weight;
            squares += weight * part(n).powi(2);
        }
        squares += left.max(0.0) * part(f64::from(HARMONICS)).powi(2);
        squares.sqrt()
    }
}

/// The RMS of a triangle around zero, by its height from peak to peak
fn triangle(ripple: f64) -> f64 {
    ripple / f64::sqrt(12.0)
}

/// The RMS of the alternating part of pulses that last `share` of the period, with a mean height of `amps` and a slope
/// of `ripple` on their top
fn pulsed(amps: f64, share: f64, ripple: f64) -> f64 {
    (amps * amps * share * (1.0 - share) + share * ripple * ripple / 12.0).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, rel: f64) {
        assert!((a - b).abs() <= rel * b.abs(), "{a} is not {b}");
    }

    #[test]
    fn step_down_input() {
        // The example of TI SLYT670: 1.2 V and 6 A at a duty cycle of 12.1 %, 1.97 A. The article does not state its
        // inductor, whose ripple is the 0.6 % that is missing here.
        let stage = Stage::of(Topology::Buck, 1.2 / 0.121, 1.2, 6.0).unwrap();
        near(stage.duty(), 0.121, 1e-9);
        near(stage.input_rms(0.0), 1.97, 0.01);
        assert!(stage.input_rms(2.0) > stage.input_rms(0.0));
        // Half the load at half the input
        let half = Stage::of(Topology::Buck, 12.0, 6.0, 5.0).unwrap();
        near(half.input_rms(0.0), 2.5, 1e-9);
    }

    #[test]
    fn step_down_ripple() {
        // 12 V to 3.3 V at 500 kHz with 4.7 µH: 8.7 V · 0.275 / 2.35 V·s/A
        let stage = Stage::of(Topology::Buck, 12.0, 3.3, 2.0).unwrap();
        let ripple = stage.inductor_ripple(500e3, 4.7e-6).unwrap();
        near(ripple, 1.018, 1e-3);
        near(stage.output_rms(ripple), 0.289 * ripple, 2e-3);
        assert!(stage.is_continuous(ripple));
        assert!(!stage.is_continuous(4.1));
        assert_eq!(stage.inductor_ripple(0.0, 4.7e-6), None);
    }

    #[test]
    fn step_up_output() {
        // The example of the TPS55288 datasheet (SLVSF01B, equation 15): 9 V to 20 V at 5 A, 5.5 A
        let stage = Stage::of(Topology::Boost, 9.0, 20.0, 5.0).unwrap();
        near(stage.output_rms(0.0), 5.5, 0.01);
        near(stage.inductor_mean(), 5.0 * 20.0 / 9.0, 1e-9);
        // 9 V · 0.55 / (400 kHz · 4.7 µH)
        let ripple = stage.inductor_ripple(400e3, 4.7e-6).unwrap();
        near(ripple, 2.633, 1e-3);
        near(stage.input_rms(ripple), 0.760, 1e-3);
        assert!(stage.output_rms(ripple) > stage.output_rms(0.0));
    }

    #[test]
    fn harmonics() {
        for wave in [Wave::Pulses, Wave::Triangle] {
            for duty in [0.1, 0.42, 0.5] {
                near(wave.share(duty, |_| 1.0), 1.0, 1e-4);
                near(wave.share(duty, |_| 0.25), 0.25, 1e-4);
            }
        }
        // At half the period the fundamental has 8/pi² of the power of a square wave, and 96/pi⁴ of a triangle's
        let first = |n: f64| if n < 1.5 { 1.0 } else { 0.0 };
        near(Wave::Pulses.share(0.5, first), 0.9003, 1e-3);
        near(Wave::Triangle.share(0.5, first), 0.9927, 1e-3);
    }

    #[test]
    fn no_stage() {
        assert_eq!(Stage::of(Topology::Buck, 3.3, 5.0, 1.0), None);
        assert_eq!(Stage::of(Topology::Boost, 5.0, 3.3, 1.0), None);
        assert_eq!(Stage::of(Topology::Buck, 12.0, 5.0, 0.0), None);
    }
}
