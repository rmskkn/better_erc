//! Logic truth tables (RPT-14). The truth tables of logic ICs, across several ICs where they are connected.

use crate::circuit::Circuit;
use crate::input::Inputs;
use crate::registry::{Answer, Calculation};

/// The truth tables of logic ICs, across several ICs where they are connected.
pub static CALC: Calculation = Calculation {
    name: "logic",
    title: "Logic truth tables",
    summary: "The truth tables of logic ICs, across several ICs where they are connected.",
    features: &["RPT-14"],
    inputs: &[],
    run,
};

fn run(_cx: &Circuit, _inputs: &Inputs) -> Answer {
    Answer::not_written()
}
