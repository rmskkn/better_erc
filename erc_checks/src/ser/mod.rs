//! `SER` - serial buses: CAN split termination; CAN lines by pin name ([`erc_analysis::interface`])

mod bus_control;
mod bus_termination;
mod bus_transceiver;
pub(crate) mod can_links;
mod ser_11;
mod ser_13;
mod ser_14;
mod ser_15;
mod ser_17;
mod ser_18;
mod ser_19;
mod ser_7;
mod ser_9;
pub(crate) mod spi_lines;
