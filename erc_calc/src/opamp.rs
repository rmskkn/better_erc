//! Op-amps (RPT-10). The mode, gain, offset and output range of each op-amp stage.

use crate::circuit::Circuit;
use crate::input::Inputs;
use crate::registry::{Answer, Calculation};

/// The mode, gain, offset and output range of each op-amp stage.
pub static CALC: Calculation = Calculation {
    name: "opamp",
    title: "Op-amps",
    summary: "The mode, gain, offset and output range of each op-amp stage.",
    features: &["RPT-10"],
    inputs: &[],
    run,
};

fn run(_cx: &Circuit, _inputs: &Inputs) -> Answer {
    Answer::not_written()
}
