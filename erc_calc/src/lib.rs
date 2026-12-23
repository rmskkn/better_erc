//! Calculations on the circuits of a board. A [`Calculation`] finds its circuits by itself and gives an [`Entry`] for
//! each: figures with tolerances and sources, tables, curves and notes. Whoever shows an entry does not have to know
//! the calculation.
//!
//! | Need | Item |
//! |---|---|
//! | What a calculation reads: the board, its analyses, the power state | [`Circuit`] |
//! | A value with its tolerance and sources, and arithmetic on it | [`Known`], [`Reading`], [`compute`] |
//! | What a calculation returns | [`Answer`], [`Entry`], [`Figure`], [`Table`], [`Curve`] |
//! | Which entries say nothing, and what they lack | [`Entry::has_known`], [`Gaps`] |
//! | What a person can give a calculation | [`InputSpec`], [`Inputs`] |
//! | The list | [`calculations`], [`calculation`] |
//!
//! What cannot be computed is [`Value::Unknown`] with the reason, never a zero.
//!
//! A new calculation is one file with a `pub static CALC: Calculation` and one line in [`registry`]. [`divider`] is
//! the one to copy: plain formulas first, then the search on the board.

pub mod circuit;
pub mod entry;
pub mod gaps;
pub mod input;
pub mod reading;
pub mod registry;
#[cfg(feature = "test-support")]
pub mod test_support;
pub mod unit;

pub mod consumption;
pub mod dcdc;
pub mod decoupling;
pub mod divider;
pub mod filter;
pub mod logic;
pub mod opamp;
pub mod passive;
pub mod resistance;
pub mod revision;
pub mod sag;
pub mod shunt;
pub mod zener;

pub use circuit::{Circuit, FindError, ProjectFacts};
pub use entry::{
    Axis, Cell, Column, Curve, Entry, Figure, Input, Item, Line, Mark, Scale, Table, Value,
};
pub use gaps::{Gaps, Names};
pub use input::{Choice, Given, InputError, InputKind, InputSpec, Inputs};
pub use reading::{Known, Missing, Reading, Spread, compute};
pub use registry::{Answer, Calculation, calculation, calculations};
pub use unit::Unit;
