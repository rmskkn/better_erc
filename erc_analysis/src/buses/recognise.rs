//! The recogniser of [`Interfaces`] (NET-28).

use super::{Inputs, Interfaces};

/// The interfaces of a board: none until NET-28 is there
pub(super) fn interfaces(_inputs: Inputs<'_>) -> Interfaces {
    Interfaces::default()
}
