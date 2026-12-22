//! The pin model (NET-7): what each pin of a fitted part is for, how it drives, which supply it refers to and what
//! it stands.
//!
//! Each statement is a [`Fact`]: from the project's part internals, the part database, the pin's name or its
//! electrical type, in that order. What no source states is `None`. A generic value (0.7 and 0.3 of the supply for
//! a CMOS input) is marked assumed, so a finding that rests on it is an estimate.

mod channels;
mod context;
mod family;
mod grammar;
mod levels;
mod model;
mod pin_text;
#[cfg(test)]
mod tests;
mod words;

pub use channels::TransistorPins;

use crate::class::PartClasses;
use crate::power::Power;
use erc_model::part_data::{InnerPull, Level, McuPins, PartEntry, ResetState, WhenOpen};
use erc_model::{Fact, NetId, PartId, PinId, View};
use pin_text::{Same, same_pin};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The pins of a part that one of `names` names, as a datasheet writes them: the pins of exactly that name, else
/// those with it among their functions (`RT` and `RT/SYNC`). Case, separators and active-low marks do not count.
pub fn named_pins(view: View, part: PartId, names: &[String]) -> Vec<PinId> {
    let b = view.board;
    let found: Vec<(Same, PinId)> = b
        .part(part)
        .pins
        .iter()
        .filter_map(|pin| {
            let agreement = names
                .iter()
                .filter_map(|name| same_pin(name, &b.pin(*pin).name))
                .max()?;
            Some((agreement, *pin))
        })
        .collect();
    let best = found.iter().map(|(agreement, _)| *agreement).max();
    found
        .into_iter()
        .filter(|(agreement, _)| Some(*agreement) == best)
        .map(|(_, pin)| pin)
        .collect()
}

/// What a pin is for
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PinUse {
    /// Takes the part's supply
    Supply,
    Ground,
    /// Gives power: a regulator's or load switch's output
    PowerOutput,
    /// A converter's switching node (SW, LX, PH)
    SwitchNode,
    /// The supply of a high-side gate driver (BST, BOOT, CBOOT)
    Bootstrap,
    /// Turns the part or its output on
    Enable {
        active_low: bool,
    },
    OutputEnable {
        active_low: bool,
    },
    Reset {
        active_low: bool,
    },
    ChipSelect {
        active_low: bool,
    },
    WriteProtect {
        active_low: bool,
    },
    Hold {
        active_low: bool,
    },
    /// Standby, sleep or shutdown
    Standby {
        active_low: bool,
    },
    PowerGood,
    /// An interrupt, alert, fault or ready flag to a controller
    Interrupt,
    /// Read once at reset to set a mode or address
    Strap,
    Address,
    /// A mode, frequency or direction input read all the time
    Mode,
    Direction,
    Feedback,
    Compensation,
    SoftStart,
    /// Sets a current, frequency or time by a resistor or capacitor (ISET, RT, RBIAS, ILIM)
    Setting,
    /// An output for a capacitor of the part's internal regulator (VCAP, VCORE, INTVCC, REGOUT)
    InternalSupply,
    Reference,
    Sense,
    AnalogInput,
    AnalogOutput,
    CrystalIn,
    CrystalOut,
    ClockIn,
    ClockOut,
    Thermistor,
    /// A digital signal: a line of a bus with its clock and strobes, a logic gate's input or output
    Data,
    Gpio,
    Gate,
    Drain,
    Source,
    Base,
    Collector,
    Emitter,
    Anode,
    Cathode,
    /// A signal terminal of an analog switch or multiplexer: joined to another one, never driven by the part
    Channel,
    ExposedPad,
    NoConnect,
}

impl PinUse {
    /// Turns a part or its output on and off: an enable or a shutdown pin
    pub fn is_enable(self) -> bool {
        matches!(self, PinUse::Enable { .. } | PinUse::Standby { .. })
    }

    /// Whether the pin is high while the part works: enabled, out of reset, awake, its outputs on. `None` for a
    /// use without such a level.
    pub fn runs_high(self) -> Option<bool> {
        match self {
            PinUse::Enable { active_low } | PinUse::OutputEnable { active_low } => {
                Some(!active_low)
            }
            PinUse::Reset { active_low } | PinUse::Standby { active_low } => Some(active_low),
            _ => None,
        }
    }
}

/// How a pin drives its net
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Drive {
    /// Never drives
    Input,
    PushPull,
    OpenDrain,
    /// Pulls up only
    OpenSource,
    /// Drives both ways, or not at all, as told
    Tristate,
    Bidirectional,
}

/// One pin
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pin {
    pub what: Option<Fact<PinUse>>,
    pub drive: Option<Fact<Drive>>,
    /// The net of the supply its levels refer to
    pub supply: Option<Fact<NetId>>,
    pub vih: Option<Fact<Level>>,
    pub vil: Option<Fact<Level>>,
    pub abs_max: Option<Fact<Level>>,
    pub operating_max: Option<Fact<Level>>,
    pub when_open: Option<Fact<WhenOpen>>,
    pub pull: Option<Fact<InnerPull>>,
    /// From power-up until firmware sets it (NET-9)
    pub reset: Option<Fact<ResetState>>,
    pub fail_safe: Option<Fact<bool>>,
    /// The highest leakage current while the pin reads or is off, A
    pub leakage: Option<Fact<f64>>,
    /// The highest current it sinks with its low level still at 0.4 V or less, A
    pub sink_current: Option<Fact<f64>>,
    /// The absolute maximum of its output current, A
    pub current_max: Option<Fact<f64>>,
    /// Whether it may supply a load such as an LED, where the datasheet says so
    pub current_source: Option<Fact<bool>>,
}

impl Pin {
    /// The highest voltage the pin may see: its operating maximum, else its absolute maximum, with its supply at
    /// `supply` volts. `None` without data, or when the limit depends on a supply that is not known.
    pub fn highest_volts(&self, supply: Option<f64>) -> Option<Fact<f64>> {
        [&self.operating_max, &self.abs_max]
            .into_iter()
            .flatten()
            .find_map(|limit| {
                let volts = limit.value.volts(supply)?;
                Some(limit.clone().map(|_| volts))
            })
    }
}

/// The pins of a board's fitted parts
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pins {
    pins: BTreeMap<PinId, Pin>,
}

impl Pins {
    pub fn of(
        view: View,
        classes: &PartClasses,
        power: &Power,
        data: &BTreeMap<PartId, PartEntry>,
        mcu: &McuPins,
    ) -> Pins {
        let board = model::Sources {
            view,
            classes,
            power,
            data,
            mcu,
        };
        Pins {
            pins: view
                .fitted_components()
                .flat_map(|part| board.part_pins(part))
                .collect(),
        }
    }

    /// A pin's model; `None` for a part not fitted
    pub fn get(&self, pin: PinId) -> Option<&Pin> {
        self.pins.get(&pin)
    }

    /// What a pin is for, when a source says so
    pub fn what(&self, pin: PinId) -> Option<PinUse> {
        self.get(pin)?.what.as_ref().map(|f| f.value)
    }

    pub fn drive(&self, pin: PinId) -> Option<Drive> {
        self.get(pin)?.drive.as_ref().map(|f| f.value)
    }

    /// The pins of a part with a use, in pin order
    pub fn of_part<'a>(
        &'a self,
        view: View<'a>,
        part: PartId,
        wanted: impl Fn(PinUse) -> bool + 'a,
    ) -> impl Iterator<Item = PinId> + 'a {
        view.board
            .part(part)
            .pins
            .iter()
            .copied()
            .filter(move |p| self.what(*p).is_some_and(&wanted))
    }

    /// The transistors of a part, each control pin with its source or emitter and drain or collector pins. Empty
    /// where the pins of several transistors cannot be told apart.
    pub fn transistors(&self, view: View, part: PartId) -> Vec<TransistorPins> {
        channels::transistors(self, view, part)
    }
}
