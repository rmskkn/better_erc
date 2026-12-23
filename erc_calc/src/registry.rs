//! The list of the calculations. A new one is a file with a `pub static CALC` and a line in `ALL`.

use crate::circuit::Circuit;
use crate::entry::Entry;
use crate::input::{Given, InputError, InputSpec, Inputs};
use serde::Serialize;

/// What a stub answers until it is written
const NOT_WRITTEN: &str = "This calculation is not written yet.";

/// One calculation, as a `static` of its module
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Calculation {
    /// The word on the command line, that of its module: `divider`
    pub name: &'static str,
    /// The heading over its entries: `Voltage dividers`
    pub title: &'static str,
    /// What it works out, one sentence
    pub summary: &'static str,
    /// The features of `features/` it is: `RPT-6`
    pub features: &'static [&'static str],
    /// What a person can give it; empty for most
    pub inputs: &'static [InputSpec],
    /// Finds the circuits and works them out
    #[serde(skip)]
    pub run: fn(&Circuit, &Inputs) -> Answer,
}

impl Calculation {
    /// Runs it on a circuit with the inputs as a person wrote them
    ///
    /// # Errors
    ///
    /// An input that does not read on this circuit.
    pub fn run(&self, cx: &Circuit, given: &Given) -> Result<Answer, InputError> {
        let inputs = Inputs::read(self.inputs, given, cx)?;
        Ok((self.run)(cx, &inputs))
    }
}

/// What a calculation found on a board
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answer {
    pub entries: Vec<Entry>,
    /// What holds for all of it, each a sentence. Without entries they say why there are none.
    pub notes: Vec<String>,
}

impl Answer {
    /// The entries, or `none` as the reason when there are none
    pub fn of(entries: Vec<Entry>, none: impl Into<String>) -> Answer {
        let notes = match entries.is_empty() {
            true => vec![none.into()],
            false => Vec::new(),
        };
        Answer { entries, notes }
    }

    /// No entries, and why
    pub fn none(why: impl Into<String>) -> Answer {
        Answer::of(Vec::new(), why)
    }

    /// What a calculation that is only planned answers
    pub(crate) fn not_written() -> Answer {
        Answer::none(NOT_WRITTEN)
    }
}

/// Every calculation, in the order they are shown
static ALL: &[&Calculation] = &[
    &crate::divider::CALC,
    &crate::filter::CALC,
    &crate::opamp::CALC,
    &crate::shunt::CALC,
    &crate::zener::CALC,
    &crate::revision::CALC,
    &crate::dcdc::CALC,
    &crate::decoupling::CALC,
    &crate::sag::CALC,
    &crate::consumption::CALC,
    &crate::resistance::CALC,
    &crate::passive::CALC,
    &crate::logic::CALC,
];

/// Every calculation, in the order they are shown
pub fn calculations() -> &'static [&'static Calculation] {
    ALL
}

/// The calculation called `name`
pub fn calculation(name: &str) -> Option<&'static Calculation> {
    calculations().iter().copied().find(|c| c.name == name)
}
