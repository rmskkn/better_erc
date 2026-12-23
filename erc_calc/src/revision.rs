//! Revision resistors (RPT-19). The voltage of each revision resistor and the revision it stands for.

use crate::circuit::Circuit;
use crate::input::Inputs;
use crate::registry::{Answer, Calculation};

/// The voltage of each revision resistor and the revision it stands for.
pub static CALC: Calculation = Calculation {
    name: "revision",
    title: "Revision resistors",
    summary: "The voltage of each revision resistor and the revision it stands for.",
    features: &["RPT-19"],
    inputs: &[],
    run,
};

fn run(_cx: &Circuit, _inputs: &Inputs) -> Answer {
    Answer::not_written()
}
