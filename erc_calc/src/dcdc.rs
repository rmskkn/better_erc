//! DC-DC converters (RPT-3, RPT-4). The capacitors, inductor current and MOSFET losses of each DC-DC converter.

use crate::circuit::Circuit;
use crate::input::Inputs;
use crate::registry::{Answer, Calculation};

/// The capacitors, inductor current and MOSFET losses of each DC-DC converter.
pub static CALC: Calculation = Calculation {
    name: "dcdc",
    title: "DC-DC converters",
    summary: "The capacitors, inductor current and MOSFET losses of each DC-DC converter.",
    features: &["RPT-3", "RPT-4"],
    inputs: &[],
    run,
};

fn run(_cx: &Circuit, _inputs: &Inputs) -> Answer {
    Answer::not_written()
}
