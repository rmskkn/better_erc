//! What the part database (CFG-5) holds about a part: the figures, pins and required networks its datasheet
//! states. The types only; `erc_parts::db` reads the files and matches a board's parts against them.
//!
//! Every number names the document it was read from. A figure the datasheet does not state is absent, never a guess.

use crate::PinId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A datasheet figure in SI base units, with the place it was read at
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Figure {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typ: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// Document, table and page (`SLVSAG6 rev D table 6.5 p. 6`)
    pub doc: String,
}

/// A voltage limit or threshold of a pin
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// Volts against the part's ground
    Volts(f64),
    /// A share of the pin's supply (0.7 of VDD)
    OfSupply(f64),
    /// Volts above the pin's supply (VDD + 0.3 V)
    AboveSupply(f64),
}

impl Level {
    /// The level in volts at a supply voltage; `None` when it needs a supply that is not known
    pub fn volts(self, supply: Option<f64>) -> Option<f64> {
        match self {
            Level::Volts(v) => Some(v),
            Level::OfSupply(k) => supply.map(|s| s * k),
            Level::AboveSupply(d) => supply.map(|s| s + d),
        }
    }
}

/// What an open pin does, by the datasheet
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WhenOpen {
    /// Allowed: the part holds the pin itself or ignores it
    Allowed,
    /// The datasheet forbids it
    Forbidden,
}

/// Which way an internal pull holds a pin
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PullSide {
    Up,
    Down,
}

/// A pull inside the part
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InnerPull {
    pub side: PullSide,
    /// Ohms; absent where the datasheet gives a current or no number
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ohms: Option<Figure>,
    pub doc: String,
}

/// What a pin does from power-up until firmware sets it
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResetState {
    HighZ,
    Low,
    High,
    PullUp,
    PullDown,
    Analog,
}

/// The datasheet facts of some pins of a part
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PinData {
    /// Pin names as the datasheet writes them, compared without case, overbars and decoration
    pub names: Vec<String>,
    /// The part's own supply pin the levels refer to, by name
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply: Option<String>,
    /// Absolute maximum against ground
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abs_max: Option<Level>,
    /// The highest voltage of the recommended operating range
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operating_max: Option<Level>,
    /// Lowest input voltage guaranteed to read high
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vih: Option<Level>,
    /// Highest input voltage guaranteed to read low
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vil: Option<Level>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when_open: Option<WhenOpen>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<InnerPull>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset: Option<ResetState>,
    /// Input safe with the part's supply off (Ioff, fail-safe)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fail_safe: Option<bool>,
    /// Document, table and page of everything above that names none
    pub doc: String,
}

/// The kind of part a required network is made of
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequiredKind {
    Capacitor,
    Resistor,
    Inductor,
    /// A direct connection
    Tie,
}

/// Where the far end of a required part goes
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequiredTo {
    Ground,
    /// Any rail
    Supply,
    /// Another pin of the same part, by name
    Pin(String),
}

/// A part the datasheet requires at a pin (a bootstrap capacitor, an RBIAS resistor, a VCAP capacitor)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Required {
    /// Pin names, any of them
    pub pins: Vec<String>,
    pub kind: RequiredKind,
    pub to: RequiredTo,
    /// The allowed value, in farads, ohms or henries; absent for a tie
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Figure>,
    pub doc: String,
}

/// One entry of the part database, as matched to a part
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartData {
    /// Figures by key; `erc_parts::db::FIGURES` lists the keys with their units
    #[serde(default)]
    pub figures: BTreeMap<String, Figure>,
    #[serde(default, rename = "pin")]
    pub pins: Vec<PinData>,
    #[serde(default)]
    pub required: Vec<Required>,
}

/// The entry of a part and where it was found
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartEntry {
    /// The file the entry is in, for its provenance
    pub file: String,
    /// The entry's name
    pub entry: String,
    pub data: PartData,
}

/// A signal of a peripheral an MCU pin can carry
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PeripheralSignal {
    /// `USART1`, `ADC1`
    pub peripheral: String,
    /// `TX`, `IN3`
    pub signal: String,
    /// The alternate function number, none for analog and additional functions
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub af: Option<u8>,
}

/// What an MCU's pin can do, by the vendor's own data (NET-12)
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct McuPin {
    /// `PA9`
    pub gpio: String,
    pub signals: Vec<PeripheralSignal>,
}

/// The pins of the MCUs on a board, by board pin (NET-12)
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct McuPins {
    pub pins: BTreeMap<PinId, McuPin>,
}
