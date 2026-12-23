//! Consumption (RPT-2). The current of each supply in the chosen power state.

use crate::circuit::Circuit;
use crate::input::Inputs;
use crate::registry::{Answer, Calculation};

/// The current of each supply in the chosen power state.
pub static CALC: Calculation = Calculation {
    name: "consumption",
    title: "Consumption",
    summary: "The current of each supply in the chosen power state.",
    features: &["RPT-2"],
    inputs: &[],
    run,
};

fn run(_cx: &Circuit, _inputs: &Inputs) -> Answer {
    Answer::not_written()
}
