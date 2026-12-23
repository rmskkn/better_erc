//! Resistance between nets (RPT-12). The resistance between two nets through resistors, connectors, FETs and switches.

use crate::circuit::Circuit;
use crate::input::{InputKind, InputSpec, Inputs};
use crate::registry::{Answer, Calculation};

/// The resistance between two nets through resistors, connectors, FETs and switches.
pub static CALC: Calculation = Calculation {
    name: "resistance",
    title: "Resistance between nets",
    summary: "The resistance between two nets through resistors, connectors, FETs and switches.",
    features: &["RPT-12"],
    inputs: INPUTS,
    run,
};

const INPUTS: &[InputSpec] = &[
    InputSpec {
        key: "from",
        title: "From net",
        help: "The net where the resistance starts. Without both nets there is no resistance to compute.",
        kind: InputKind::Net,
    },
    InputSpec {
        key: "to",
        title: "To net",
        help: "The net where the resistance ends. Without both nets there is no resistance to compute.",
        kind: InputKind::Net,
    },
];

fn run(_cx: &Circuit, _inputs: &Inputs) -> Answer {
    Answer::not_written()
}
