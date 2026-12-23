//! Passive calculators (RPT-26). Leakage, life, drift, self-heating and pulse energy of a passive part.

use crate::circuit::Circuit;
use crate::input::Inputs;
use crate::registry::{Answer, Calculation};

/// Leakage, life, drift, self-heating and pulse energy of a passive part.
pub static CALC: Calculation = Calculation {
    name: "passive",
    title: "Passive calculators",
    summary: "Leakage, life, drift, self-heating and pulse energy of a passive part.",
    features: &["RPT-26"],
    inputs: &[],
    run,
};

fn run(_cx: &Circuit, _inputs: &Inputs) -> Answer {
    Answer::not_written()
}
