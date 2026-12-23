//! Analyses over the better_erc board model ([`erc_model`]): what checks build on and the views of a design show.
//!
//! - [`analog`]: op-amp and comparator channels, current-sense inputs and analog input names, by pin name.
//! - [`access`]: where a probe reaches a net (test points, connector pins, one series part away), 0 Ω groups.
//! - [`connector`]: shell and mounting pins, Type-C contacts by number or name, plugs.
//! - [`class`]: part classes (resistor, P-channel MOSFET, buck regulator) with the rule that decided each.
//! - [`value`]: each part's Value field read in its class's unit, as a variant mounts it, with tolerance,
//!   ratings and E-series.
//! - [`feed`]: power feeds: the source pins of each net (regulator and load-switch outputs, connectors,
//!   batteries) and the two-terminal parts that carry power between nets.
//! - [`graph`]: connectivity queries (parts on nets, nets of parts, chains of parts between two nets).
//! - [`buses`]: the interfaces besides I2C: kind, lines, members, termination.
//! - [`i2c`]: the I2C bus recogniser: buses, pull-ups, ties, translators, segments.
//! - [`interface`]: interface pins and nets by name: USB data, MDIO, CAN lines, SD and eMMC pins, DDR ZQ, reset
//!   and CKE, MIPI and multi-gigabit lanes.
//! - [`internal_pull`]: permanent internal pulls of known parts (STM32G0B1 NRST, USB2514B PRTPWR).
//! - [`pin_name`]: the debug, bus and control functions a pin name states (`PA13/JTMS-SWDIO`, `USART1_TX`).
//! - [`pins`]: what each pin of a fitted part is for, how it drives, its supply and its levels.
//! - [`power_tree`]: converters with their enables, rail voltages with what set them, the parts each rail feeds.
//! - [`power_states`]: which rails can be off while others are on, and why.
//! - [`passive_role`]: what each resistor, capacitor, inductor and ferrite bead is for.
//! - [`passive_tech`]: the technology and ratings of each passive, with the source of every figure.
//! - [`conduction`]: which nets conduct to which, through which parts.
//! - [`pull`]: the fitted pull-up and pull-down resistors on a net.
//! - [`power`]: rails and grounds by name grammar, power symbols and pins, ground groups, switching nodes.
//! - [`supply`]: power-input pins on a net and the capacitors from it to a ground.
//! - [`package`]: a part's package from its footprint: case size, SMD or through-hole, board side.
//! - [`names`]: the name grammar beyond power: active-low markers, differential halves, numbered families, GPIO
//!   numbers and UART lines of pin names, names normalised for comparison.
//! - [`divider`]: resistive voltage dividers with their ratios.
//! - [`fixed_output`]: the output voltage a regulator's part number states.
//! - [`i2c_address`]: the addresses a part answers at, from its straps and the part data.
//! - [`i2c_capacitance`]: the estimated capacitance of an I2C bus segment.
//! - [`drawing`]: labels with their scopes, sheet pins, no-connect flags.
//!
//! Each analysis is computed once per board and run (the check engine keeps them in its context) and is plain
//! data, serialisable for the views and the MCP server.

pub mod access;
pub mod analog;
pub mod buses;
pub mod calc;
pub mod class;
pub mod conduction;
pub mod connector;
pub mod divider;
pub mod drawing;
pub mod feed;
pub mod fixed_output;
pub mod graph;
pub mod i2c;
pub mod i2c_address;
pub mod i2c_capacitance;
pub mod interface;
pub mod internal_pull;
pub mod names;
pub mod outline;
pub mod package;
pub mod passive_role;
pub mod passive_tech;
pub mod pin_name;
pub mod pins;
pub mod power;
pub mod power_states;
pub mod power_tree;
pub mod pull;
pub mod scene;
pub mod supply;
pub mod value;

pub use buses::Interfaces;
pub use class::{ClassCoverage, ClassSource, PartClass, PartClasses};
pub use feed::Feeds;
pub use i2c::I2cBuses;
pub use power::{Ground, GroundGroup, GroundKind, Power, PowerOptions, Rail, RailKind};
pub use value::{PartValue, Values};
