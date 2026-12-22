//! What the part database (CFG-5) holds about a part: the figures, pins and required networks its datasheet
//! states. The types only; `erc_parts::db` reads the files and matches a board's parts against them.
//!
//! Every number names the document it was read from. A figure the datasheet does not state is absent, never a guess.

use crate::{PartClass, PartId, PinId};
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
    /// The datasheet asks for it: the pin must not be connected
    Required,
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

/// The level a strap pin is read at
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrapLevel {
    Low,
    High,
}

impl StrapLevel {
    pub fn name(self) -> &'static str {
        match self {
            StrapLevel::Low => "low",
            StrapLevel::High => "high",
        }
    }
}

impl From<PullSide> for StrapLevel {
    /// The level a pull holds an otherwise open pin at
    fn from(side: PullSide) -> StrapLevel {
        match side {
            PullSide::Up => StrapLevel::High,
            PullSide::Down => StrapLevel::Low,
        }
    }
}

/// What a strap pin sets, where a check reads it
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrapSets {
    /// This bit of an Ethernet PHY's MDIO address, 1 when the pin is high
    PhyAddress(u8),
    /// The RMII interface in place of MII, at this level
    Rmii(StrapLevel),
    /// The PHY gives the 50 MHz RMII reference clock instead of taking it, at this level
    RefClkOut(StrapLevel),
    /// The part starts with nothing set up and waits for a controller to configure it over a bus, at this level
    HostConfig(StrapLevel),
}

/// A pin whose level at reset configures the part
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Strap {
    /// Absent for a setting no check reads
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sets: Option<StrapSets>,
    /// The pin drives an LED after reset, active low when it was strapped high and active high when strapped low
    #[serde(default)]
    pub led_follows: bool,
    /// The datasheet asks for an external resistor when the pin is connected to a load, whatever the internal pull
    #[serde(default)]
    pub resistor_with_load: bool,
}

/// Which way an Ethernet PHY's pin carries the 50 MHz RMII reference clock
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RefClkPin {
    In,
    Out,
}

/// One line of an LVDS receiver's input pair
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LvdsInput {
    /// The other line's pin, by name
    pub pair: String,
    /// The resistor the datasheet asks for between the two lines, ohms; absent when the part has it inside
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub termination: Option<Figure>,
}

/// What the datasheet says of DC at an RF pin
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RfDc {
    /// The part has the series capacitor inside: the pin takes a DC voltage, up to its `abs_max`
    Blocked,
    /// The pin needs a series capacitor on the board
    MustBlock,
    /// The pin needs a series capacitor on the board, or a line at 0 V
    BlockOrZero,
    /// The part takes its supply through the pin, over a choke, and the signal goes on through a series capacitor
    Supplied,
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
    /// A setting of the part exchanges this pin with the other line of its differential pair
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polarity_swap: Option<bool>,
    /// The pin is read at reset to configure the part
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strap: Option<Strap>,
    /// A reset that the datasheet wants held until every supply of the part is valid
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_until_powered: Option<bool>,
    /// The chip select of the memory a boot ROM starts the part from, where it has no flash of its own
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boot_select: Option<bool>,
    /// A Type-C CC pin that shows Rd to the port while the part has no supply
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dead_battery_rd: Option<bool>,
    /// The switching node of a converter that is not synchronous: it needs a rectifier diode outside the part
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_rectifier: Option<bool>,
    /// The pin takes or gives an Ethernet PHY's 50 MHz RMII reference clock
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rmii_ref_clk: Option<RefClkPin>,
    /// The highest leakage current, into or out of the pin, while it reads or is off, A
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leakage: Option<f64>,
    /// The highest current the pin sinks with its low level still at 0.4 V or less, A
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sink_current: Option<f64>,
    /// The absolute maximum of the pin's output current, sunk or sourced, A
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_max: Option<f64>,
    /// `false` when the datasheet rules the pin out as a current source, such as for an LED
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_source: Option<bool>,
    /// The raised low that an I2C bus buffer drives on the pin, typically, to tell it from a low of another part: it
    /// takes no level as high as this for a low of its bus
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_low: Option<Level>,
    /// The pin is one line of an LVDS receiver's input
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lvds_input: Option<LvdsInput>,
    /// What the datasheet says of DC at an RF pin
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rf_dc: Option<RfDc>,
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

/// A resistor to ground that a strap pin of an I2C address is read by
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddressResistor {
    pub ohms: f64,
    /// What it adds to the address
    pub adds: u8,
}

/// A pin that sets a share of an I2C address: what each connection the datasheet lists adds to it
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddressStrap {
    pub pin: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub low: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub high: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<u8>,
    /// Connected to the part's own SDA
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sda: Option<u8>,
    /// Connected to the part's own SCL
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scl: Option<u8>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resistors: Vec<AddressResistor>,
}

impl AddressStrap {
    /// Every share the pin can add
    pub fn shares(&self) -> impl Iterator<Item = u8> + '_ {
        [self.low, self.high, self.open, self.sda, self.scl]
            .into_iter()
            .flatten()
            .chain(self.resistors.iter().map(|r| r.adds))
    }
}

/// The buses that an I2C multiplexer or switch connects to its own
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct I2cChannels {
    /// The clock and the data pin of each channel
    pub pins: Vec<[String; 2]>,
    /// Several channels can be on at the same time: a switch, not a multiplexer
    pub together: bool,
    pub doc: String,
}

/// How a part answers on the I2C bus of its SCL and SDA pins, by 7-bit addresses
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct I2cData {
    /// The address with nothing added by the strap pins
    pub address: u8,
    /// How many addresses in a row the part answers to
    #[serde(default = "one")]
    pub count: u8,
    /// Addresses that all parts of the type answer to besides their own, as delivered
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shared: Vec<u8>,
    #[serde(default, rename = "strap", skip_serializing_if = "Vec::is_empty")]
    pub straps: Vec<AddressStrap>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channels: Option<I2cChannels>,
    pub doc: String,
}

fn one() -> u8 {
    1
}

/// What the card-detect contact of a memory card socket closes to
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DetectSwitch {
    /// The socket's metal shell
    Shell,
    /// A second contact of its own
    Contact,
}

/// The card-detect switch of a memory card socket
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardDetect {
    pub closes_to: DetectSwitch,
    /// How many solder pads the one contact has, for a switch to the shell
    #[serde(default = "one")]
    pub pads: u8,
    pub doc: String,
}

/// Where a radio module's RF signal goes
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModuleAntenna {
    /// To an antenna on the module
    Onboard,
    /// To a coaxial connector on the module
    Connector,
    /// To a pin, for an antenna on the board
    Pin,
}

/// The antenna of a radio module's part number
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RadioData {
    pub antenna: ModuleAntenna,
    /// The RF pins of the module and of the variants that share its symbol, by name
    pub ports: Vec<String>,
    pub doc: String,
}

/// Peripherals of an MCU that share a resource, so that only one of them runs at a time
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exclusive {
    /// As the vendor's pin data names them: `USB`, `CAN`
    pub peripherals: Vec<String>,
    /// What they share, to read after "share": `one 512-byte SRAM`
    pub share: String,
    pub doc: String,
}

/// Whether a gate driver has the diode that charges its bootstrap capacitor
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BootstrapDiode {
    /// Inside the driver
    Internal,
    /// The datasheet asks for one on the board
    External,
}

/// A high side of a gate driver that is supplied from a bootstrap capacitor
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BootstrapSupply {
    /// The supply pin of the high side (HB, VB, BOOT), by name
    pub pin: String,
    /// The pin at the source of the high-side transistor, where the capacitor returns (HS, VS), by name
    pub switch: String,
    pub diode: BootstrapDiode,
    pub doc: String,
}

/// What a gate driver IC drives and how its high sides are supplied
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateDriver {
    /// The output pins that drive a gate, by name
    pub outputs: Vec<String>,
    /// One for each high side that needs a bootstrap capacitor
    #[serde(default, rename = "bootstrap", skip_serializing_if = "Vec::is_empty")]
    pub bootstraps: Vec<BootstrapSupply>,
    pub doc: String,
}

/// The lead of the battery that a fuel gauge measures the current in
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SenseLeg {
    /// The positive lead, between the battery and the load
    HighSide,
    /// The return, between the battery's negative terminal and the ground of the board
    LowSide,
}

/// How a battery fuel gauge measures the current through an external sense resistor
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FuelGauge {
    /// The sense input at the battery's end of the resistor (SRP), by name
    pub battery_pin: String,
    /// The sense input at the other end (SRN), by name
    pub load_pin: String,
    pub leg: SenseLeg,
    pub doc: String,
}

/// One entry of the part database, as matched to a part
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartData {
    /// What kind of part the datasheet describes, for a symbol that does not tell
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<PartClass>,
    /// Figures by key; `erc_parts::db::FIGURES` lists the keys with their units
    #[serde(default)]
    pub figures: BTreeMap<String, Figure>,
    #[serde(default, rename = "pin")]
    pub pins: Vec<PinData>,
    #[serde(default)]
    pub required: Vec<Required>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub i2c: Option<I2cData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate_driver: Option<GateDriver>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fuel_gauge: Option<FuelGauge>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_detect: Option<CardDetect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radio: Option<RadioData>,
    /// Peripherals of an MCU that cannot run at the same time
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclusive: Vec<Exclusive>,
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

/// What an MCU's pin does from reset on, before the firmware sets it up and with the option bytes or fuses as
/// delivered (NET-12)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ResetRole {
    /// The chip's reset input, active low
    Reset,
    /// Read at reset: high starts another memory than the flash, the ROM bootloader as delivered (STM32 BOOT0)
    Boot0,
    /// A BOOT0 pin that is not read until an option byte says so
    Boot0Ignored,
    /// Read at reset: low starts the ROM bootloader (RP2350 QSPI_SS)
    BootLow,
    /// SWDIO, or JTMS on a chip with JTAG
    Swdio,
    /// SWCLK, or JTCK on a chip with JTAG
    Swclk,
    Jtdi,
    Jtdo,
    Jtrst,
}

impl ResetRole {
    /// Whether the pin is a debug port from reset on
    pub fn is_debug(self) -> bool {
        matches!(
            self,
            ResetRole::Swdio
                | ResetRole::Swclk
                | ResetRole::Jtdi
                | ResetRole::Jtdo
                | ResetRole::Jtrst
        )
    }
}

/// The pins of the MCUs on a board, by board pin (NET-12)
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct McuPins {
    pub pins: BTreeMap<PinId, McuPin>,
    /// The pins with a role at reset, dedicated pins (`NRST`, `BOOT0`) included
    #[serde(default)]
    pub reset_roles: BTreeMap<PinId, Vec<ResetRole>>,
    /// The part numbers whose package has other GPIOs at some pin numbers than the symbol names there
    #[serde(default)]
    pub other_pinouts: Vec<OtherPinout>,
}

/// A part number the design gives an MCU that does not have the symbol's pinout
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OtherPinout {
    pub part: PartId,
    /// The part number as the design writes it
    pub number: String,
    pub pins: Vec<OtherPin>,
}

/// A pin number that does not carry the GPIO the symbol names there
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct OtherPin {
    pub pin: PinId,
    /// What the package has at the pin number (`PA9+PA11`, `NRST`); `None` for a pin that is no GPIO (a supply)
    pub has: Option<String>,
}

impl McuPins {
    /// What a pin does from reset on: several roles on a pin that shares them (PA14 of an STM32G0 is SWCLK and
    /// BOOT0). Empty for a plain GPIO, a pin without data, and the debug pins of an STM32C5, G5 or H7P, which the
    /// source lacks.
    pub fn at_reset(&self, pin: PinId) -> &[ResetRole] {
        self.reset_roles.get(&pin).map_or(&[], Vec::as_slice)
    }
}
