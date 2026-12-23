//! Passive roles (NET-23): what each fitted resistor, capacitor, inductor and ferrite bead is for, read from the
//! pins it serves and the parts around it. The PAS checks key on them.
//!
//! A part may have several roles, and each element of an array has its own. A role is a [`Fact`]: one that rests on
//! a pin's function, a converter or the part's own value is derived, one read from the shape of the circuit alone
//! is assumed, and one the part database asks for names its entry. A part whose circuit shows no role has none.

mod amplifiers;
mod capacitors;
mod circuit;
mod dividers;
mod inductors;
mod ledger;
mod networks;
mod resistors;
#[cfg(test)]
mod tests;

pub use circuit::Circuit;

use erc_model::{Fact, PartId, PinId};
use ledger::Ledger;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a passive is for
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PassiveRole {
    /// A capacitor on a converter's output
    OutputCap,
    /// A capacitor on a converter's supply input
    InputCap,
    /// A capacitor on a rail that enters the board at a connector
    InputBulk,
    /// A large or polarized capacitor on a rail
    Bulk,
    /// A small capacitor on a rail, beside the supply pins it feeds
    Decoupling,
    /// The capacitor of a part's internal regulator (VCAP, INTVCC)
    InternalSupply,
    /// A capacitor at a reference pin or on a reference rail
    RefDecoupling,
    /// A capacitor at a regulator's noise-reduction or bypass pin
    NoiseFilter,
    /// A capacitor across the resistor that sets a regulator's output
    SetBypass,
    SoftStart,
    /// A capacitor that sets a time or a frequency
    Timing,
    /// The supply capacitor of a high-side gate driver
    Bootstrap,
    /// The capacitor a charge pump switches between two of its pins
    FlyingCap,
    CrystalLoad,
    /// The resistor between an oscillator's output and its crystal, or across the crystal
    OscillatorResistor,
    /// Shapes the loop of a converter or an error amplifier
    Compensation,
    /// The loop filter of a PLL
    LoopFilter,
    /// A capacitor from a converter's output to its feedback pin
    FeedForward,
    /// A capacitor beside the feedback resistor of an op-amp
    FeedbackCap,
    /// A capacitor alone between an op-amp's output and its inverting input
    Integrator,
    /// A series capacitor that blocks DC in a signal
    Coupling,
    /// Damps a switching node: a resistor and a capacitor in series, or a capacitor alone
    Snubber,
    /// A resistor and a capacitor in series across a rail
    Damping,
    /// A capacitor at a transistor's gate or base
    GateCap,
    /// Holds a supply when the source is gone, or a sampled voltage
    Hold,
    PeakDetector,
    /// A capacitor or a series part of a low-pass filter in a signal
    FilterCorner,
    /// A capacitor or a series part on a line that leaves the board
    EmiFilter,
    /// A capacitor directly across a battery
    BatteryDirect,
    /// Between two mains lines
    MainsX,
    /// Across an isolation barrier
    BarrierY,
    /// Joins two grounds
    GroundLink,
    PowerInductor,
    /// A bead, an inductor or a small resistor between two rails, or in front of a supply pin
    RailFilter,
    /// An inductor that feeds DC into a line that carries a signal
    BiasTee,
    CommonModeChoke,
    /// Measures a current
    Shunt,
    /// Sets a converter's output voltage
    FeedbackDivider,
    /// Divides a voltage for an ADC
    AdcDivider,
    /// Makes a reference voltage
    RefDivider,
    /// Another voltage divider: an enable or undervoltage threshold, a level
    Divider,
    /// A resistor to a setting pin (ILIM, RT, RBIAS)
    SetResistor,
    /// Sets the gain of an op-amp
    Gain,
    /// From a comparator's output back to its non-inverting input
    Hysteresis,
    LedResistor,
    /// Holds a net at a level when nothing drives it
    Pull,
    /// In series with a transistor's gate or base
    GateResistor,
    /// Small and in series from one chip to another, at the driver of a fast line
    SeriesTermination,
    /// Across a differential pair, or from a line to a supply or ground, at the line's impedance
    BusTermination,
    /// In series between a connector pin and the board
    ConnectorSeries,
    /// Limits the current that charges a rail at power-up
    InrushLimiter,
    /// Discharges a rail
    Discharge,
    /// Measures a temperature, or biases the thermistor that does
    TemperatureSense,
    /// A 0 Ω resistor
    Link,
    /// In series between two nets, its purpose not known
    Series,
}

impl PassiveRole {
    /// The role in words (`output capacitor`)
    pub fn name(self) -> &'static str {
        use PassiveRole as R;
        match self {
            R::OutputCap => "output capacitor",
            R::InputCap => "input capacitor",
            R::InputBulk => "input bulk capacitor",
            R::Bulk => "bulk capacitor",
            R::Decoupling => "decoupling capacitor",
            R::InternalSupply => "internal supply capacitor",
            R::RefDecoupling => "reference capacitor",
            R::NoiseFilter => "noise filter capacitor",
            R::SetBypass => "set pin bypass capacitor",
            R::SoftStart => "soft-start capacitor",
            R::Timing => "timing capacitor",
            R::Bootstrap => "bootstrap capacitor",
            R::FlyingCap => "flying capacitor",
            R::CrystalLoad => "crystal load capacitor",
            R::OscillatorResistor => "oscillator resistor",
            R::Compensation => "compensation",
            R::LoopFilter => "loop filter",
            R::FeedForward => "feed-forward capacitor",
            R::FeedbackCap => "feedback capacitor",
            R::Integrator => "integrator capacitor",
            R::Coupling => "coupling capacitor",
            R::Snubber => "snubber",
            R::Damping => "rail damping",
            R::GateCap => "gate capacitor",
            R::Hold => "hold capacitor",
            R::PeakDetector => "peak detector capacitor",
            R::FilterCorner => "signal filter",
            R::EmiFilter => "EMI filter",
            R::BatteryDirect => "capacitor across a battery",
            R::MainsX => "mains X capacitor",
            R::BarrierY => "barrier Y capacitor",
            R::GroundLink => "ground link",
            R::PowerInductor => "power inductor",
            R::RailFilter => "rail filter",
            R::BiasTee => "bias choke",
            R::CommonModeChoke => "common-mode choke",
            R::Shunt => "current-sense resistor",
            R::FeedbackDivider => "feedback divider",
            R::AdcDivider => "ADC divider",
            R::RefDivider => "reference divider",
            R::Divider => "voltage divider",
            R::SetResistor => "setting resistor",
            R::Gain => "gain resistor",
            R::Hysteresis => "hysteresis resistor",
            R::LedResistor => "LED resistor",
            R::Pull => "pull resistor",
            R::GateResistor => "gate resistor",
            R::SeriesTermination => "series termination",
            R::BusTermination => "line termination",
            R::ConnectorSeries => "connector series resistor",
            R::InrushLimiter => "inrush limiter",
            R::Discharge => "discharge resistor",
            R::TemperatureSense => "temperature sensing",
            R::Link => "0 Ω link",
            R::Series => "series resistor",
        }
    }
}

/// A role of one element of a passive, and what it serves
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Assignment {
    pub role: PassiveRole,
    /// The passive's own two pins that have the role: an array has a pair per element
    pub pins: (PinId, PinId),
    /// The part it serves, when it is one
    pub part: Option<PartId>,
    /// The pins it serves, of one part or several; empty when only the nets around it tell the role
    pub serves: Vec<PinId>,
}

/// The roles of a board's passives as one variant mounts it
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PassiveRoles {
    roles: BTreeMap<PartId, Vec<Fact<Assignment>>>,
    /// The fitted passives, with a role or without
    passives: usize,
}

impl PassiveRoles {
    /// The roles of every fitted passive of the board
    pub fn of(circuit: Circuit) -> PassiveRoles {
        let mut ledger = Ledger::new(circuit);
        amplifiers::assign(&mut ledger);
        dividers::assign(&mut ledger);
        networks::assign(&mut ledger);
        inductors::assign(&mut ledger);
        capacitors::assign(&mut ledger);
        // Last: a resistor in front of a filter capacitor is part of the filter
        resistors::assign(&mut ledger);
        PassiveRoles {
            roles: ledger.roles,
            passives: circuit.passives().len(),
        }
    }

    /// The roles of a part, the surest evidence first; empty for a part without one
    pub fn get(&self, part: PartId) -> &[Fact<Assignment>] {
        self.roles.get(&part).map_or(&[], Vec::as_slice)
    }

    /// Whether any element of a part has a role
    pub fn has(&self, part: PartId, role: PassiveRole) -> bool {
        self.find(part, role).is_some()
    }

    /// The first statement that a part has a role
    pub fn find(&self, part: PartId, role: PassiveRole) -> Option<&Fact<Assignment>> {
        self.get(part).iter().find(|f| f.value.role == role)
    }

    /// Every role on the board, in part order
    pub fn iter(&self) -> impl Iterator<Item = (PartId, &Fact<Assignment>)> {
        self.roles
            .iter()
            .flat_map(|(part, facts)| facts.iter().map(|f| (*part, f)))
    }

    /// The passives with a role, in part order
    pub fn with_role(
        &self,
        role: PassiveRole,
    ) -> impl Iterator<Item = (PartId, &Fact<Assignment>)> {
        self.iter().filter(move |(_, f)| f.value.role == role)
    }

    /// The passives that serve a part, in part order
    pub fn serving(&self, part: PartId) -> impl Iterator<Item = (PartId, &Fact<Assignment>)> {
        self.iter().filter(move |(_, f)| f.value.part == Some(part))
    }

    /// The fitted passives with a role, of all fitted passives
    pub fn coverage(&self) -> (usize, usize) {
        (self.roles.len(), self.passives)
    }
}
