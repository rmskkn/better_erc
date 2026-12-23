//! Current shunts (RPT-11). The voltage, power and measured current range of each shunt, with its amplifier.

use crate::circuit::Circuit;
use crate::input::Inputs;
use crate::registry::{Answer, Calculation};

/// The voltage, power and measured current range of each shunt, with its amplifier.
pub static CALC: Calculation = Calculation {
    name: "shunt",
    title: "Current shunts",
    summary: "The voltage, power and measured current range of each shunt, with its amplifier.",
    features: &["RPT-11"],
    inputs: &[],
    run,
};

fn run(_cx: &Circuit, _inputs: &Inputs) -> Answer {
    Answer::not_written()
}
