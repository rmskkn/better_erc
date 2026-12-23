//! Finds the interfaces besides I2C (NET-28).
//!
//! A net is a line of an interface when its name says so, when a pin on it does (`TXD`, or `D` on a CAN
//! transceiver), or when the vendor data says what a controller's port is from reset on (`PA13`). Lines belong
//! together when their names differ in the signal alone (`SPI1_SCK`, `SPI1_MOSI`), when one part has them as one port
//! (the four lines of a flash), or when a series part joins them. Only fitted parts count.

mod group;
mod parts;
mod reader;
mod termination;
mod words;

use super::{Inputs, Interfaces};
use erc_model::natural_cmp;
use reader::Reader;

/// The interfaces of the parts the variant fits
pub(super) fn interfaces(inputs: Inputs<'_>) -> Interfaces {
    let reader = Reader::new(inputs);
    let mut found = Interfaces::default();
    for lines in group::together(&reader, reader.lines()) {
        match group::interface(&reader, lines) {
            Ok(Some(interface)) => found.interfaces.push(interface),
            Ok(None) => {}
            Err(note) => found.notes.push(note),
        }
    }
    found.interfaces.sort_by(|a, b| {
        let name = |name: &Option<String>| name.clone().unwrap_or_default();
        (a.kind.cmp(&b.kind)).then_with(|| natural_cmp(&name(&a.name), &name(&b.name)))
    });
    found.notes.sort_by(|a, b| natural_cmp(a, b));
    found
}
