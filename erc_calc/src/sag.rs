//! Rail sensitivity (RPT-5). What happens on a rail as its voltage falls, such as with a battery that runs empty.

use crate::circuit::Circuit;
use crate::input::Inputs;
use crate::registry::{Answer, Calculation};

/// What happens on a rail as its voltage falls, such as with a battery that runs empty.
pub static CALC: Calculation = Calculation {
    name: "sag",
    title: "Rail sensitivity",
    summary: "What happens on a rail as its voltage falls, such as with a battery that runs empty.",
    features: &["RPT-5"],
    inputs: &[],
    run,
};

fn run(_cx: &Circuit, _inputs: &Inputs) -> Answer {
    Answer::not_written()
}
