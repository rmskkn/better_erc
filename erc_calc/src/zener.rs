//! Zeners across dividers (RPT-8). How a zener or a TVS across a divider shifts the measured voltage.

use crate::circuit::Circuit;
use crate::input::Inputs;
use crate::registry::{Answer, Calculation};

/// How a zener or a TVS across a divider shifts the measured voltage.
pub static CALC: Calculation = Calculation {
    name: "zener",
    title: "Zeners across dividers",
    summary: "How a zener or a TVS across a divider shifts the measured voltage.",
    features: &["RPT-8"],
    inputs: &[],
    run,
};

fn run(_cx: &Circuit, _inputs: &Inputs) -> Answer {
    Answer::not_written()
}
