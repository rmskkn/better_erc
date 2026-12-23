//! Decoupling (RPT-1). The capacitance on each rail, derated at its working voltage.

use crate::circuit::Circuit;
use crate::input::Inputs;
use crate::registry::{Answer, Calculation};

/// The capacitance on each rail, derated at its working voltage.
pub static CALC: Calculation = Calculation {
    name: "decoupling",
    title: "Decoupling",
    summary: "The capacitance on each rail, derated at its working voltage.",
    features: &["RPT-1"],
    inputs: &[],
    run,
};

fn run(_cx: &Circuit, _inputs: &Inputs) -> Answer {
    Answer::not_written()
}
