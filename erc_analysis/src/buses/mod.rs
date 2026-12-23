//! The interfaces of a board besides I2C ([`crate::i2c`] has that one): SPI, UART, CAN, USB and the others of
//! [`InterfaceKind`], each with its lines, the parts on it and its termination.
//!
//! [`Interfaces`] is what the recogniser gives; the Buses page draws it and the SER and HS checks judge it. The
//! recogniser (NET-28) is `recognise.rs`, which finds nothing yet.

mod recognise;

use crate::class::PartClasses;
use crate::conduction::Conduction;
use crate::pins::Pins;
use crate::power::Power;
use crate::value::Values;
use erc_model::part_data::McuPins;
use erc_model::{NetId, PartId, PinId, View};
use serde::{Deserialize, Serialize};

/// The kinds of interface, in the order the views list them
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterfaceKind {
    Spi,
    /// SPI with two, four or eight data lines
    Qspi,
    Uart,
    Rs485,
    Can,
    Lin,
    OneWire,
    I2s,
    Usb,
    Debug,
    Sd,
    Mdio,
    /// MII, RMII and RGMII between a controller and its PHY
    Rmii,
    Mipi,
    Ddr,
    /// Differential pairs of a gigabit link that names tell no more of
    HighSpeed,
}

impl InterfaceKind {
    /// Every kind, in order
    pub const ALL: [InterfaceKind; 16] = [
        InterfaceKind::Spi,
        InterfaceKind::Qspi,
        InterfaceKind::Uart,
        InterfaceKind::Rs485,
        InterfaceKind::Can,
        InterfaceKind::Lin,
        InterfaceKind::OneWire,
        InterfaceKind::I2s,
        InterfaceKind::Usb,
        InterfaceKind::Debug,
        InterfaceKind::Sd,
        InterfaceKind::Mdio,
        InterfaceKind::Rmii,
        InterfaceKind::Mipi,
        InterfaceKind::Ddr,
        InterfaceKind::HighSpeed,
    ];

    /// The name people know it by
    pub fn name(self) -> &'static str {
        match self {
            InterfaceKind::Spi => "SPI",
            InterfaceKind::Qspi => "QSPI",
            InterfaceKind::Uart => "UART",
            InterfaceKind::Rs485 => "RS-485",
            InterfaceKind::Can => "CAN",
            InterfaceKind::Lin => "LIN",
            InterfaceKind::OneWire => "1-Wire",
            InterfaceKind::I2s => "I2S",
            InterfaceKind::Usb => "USB",
            InterfaceKind::Debug => "SWD/JTAG",
            InterfaceKind::Sd => "SD/eMMC",
            InterfaceKind::Mdio => "MDIO",
            InterfaceKind::Rmii => "RMII/RGMII",
            InterfaceKind::Mipi => "MIPI",
            InterfaceKind::Ddr => "DDR",
            InterfaceKind::HighSpeed => "High-speed pairs",
        }
    }
}

/// The interfaces of a board
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Interfaces {
    /// By kind, then by name in natural order
    pub interfaces: Vec<Interface>,
    /// What the recogniser could not place, a sentence each
    pub notes: Vec<String>,
}

/// A recognised interface
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Interface {
    pub kind: InterfaceKind,
    /// What its nets or its port are called (`SPI1`); `None` when their names have nothing in common
    pub name: Option<String>,
    pub lines: Vec<Line>,
    pub members: Vec<Member>,
    pub termination: Termination,
}

/// A net of an interface
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// What the line does, as data sheets write it (`SCK`, `D3`, `CAN_H`)
    pub signal: String,
    pub net: NetId,
    /// The pins of the [`Interface::members`] on it
    pub pins: Vec<PinId>,
    pub told: Told,
}

/// What told that a net is a line of the interface
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Told {
    /// The net's own name
    NetName,
    /// The name of a pin on it (`USART1_TX`)
    PinName(PinId),
    /// What the part data or the part's class says of a pin on it
    Part(PinId),
    /// A series part to another line of the interface
    Series(PartId),
}

/// A part on an interface; one in series with a line is none
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub part: PartId,
    pub role: MemberRole,
}

/// What a part does on an interface
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemberRole {
    /// It drives the clock or starts the transfers
    Controller,
    Device,
    /// It turns the interface into another one (a UART into RS-485)
    Transceiver,
    Connector,
    TestPoint,
    /// Nothing says what it does
    Unknown,
}

/// How the ends of an interface are terminated
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Termination {
    /// Its kind has none
    NotNeeded,
    /// The parts that terminate it on this board
    Fitted(Vec<Terminator>),
    /// Its kind has one and the board has no part for it
    Missing,
    /// Why it is not known
    Unknown(String),
}

/// One termination
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Terminator {
    /// The resistors it is made of (two of 60 Ω for a split one)
    pub parts: Vec<PartId>,
    /// Their resistance together; `None` when a value does not read
    pub ohms: Option<f64>,
}

/// What the recogniser reads
#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    pub view: View<'a>,
    pub classes: &'a PartClasses,
    pub values: &'a Values,
    pub power: &'a Power,
    /// What each pin is for, from the part data and the pin names
    pub pins: &'a Pins,
    /// What the controllers' ports can be, from the vendor data (`PA13`: SWDIO)
    pub mcu: &'a McuPins,
    /// What joins two nets: series resistors, switches, diodes
    pub conduction: &'a Conduction,
}

impl Interfaces {
    /// Finds the interfaces of the parts the variant fits
    pub fn of(inputs: Inputs<'_>) -> Interfaces {
        recognise::interfaces(inputs)
    }
}
