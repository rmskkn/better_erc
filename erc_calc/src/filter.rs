//! Filters (RPT-9, RPT-7). The corner frequencies of RC and LC filters and of dividers with a capacitor, with gain and phase over frequency.

use crate::circuit::Circuit;
use crate::input::Inputs;
use crate::registry::{Answer, Calculation};

/// The corner frequencies of RC and LC filters and of dividers with a capacitor, with gain and phase over frequency.
pub static CALC: Calculation = Calculation {
    name: "filter",
    title: "Filters",
    summary: "The corner frequencies of RC and LC filters and of dividers with a capacitor, with gain and phase over frequency.",
    features: &["RPT-9", "RPT-7"],
    inputs: &[],
    run,
};

fn run(_cx: &Circuit, _inputs: &Inputs) -> Answer {
    Answer::not_written()
}
