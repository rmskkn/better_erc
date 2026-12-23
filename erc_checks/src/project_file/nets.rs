//! `[nets."NAME"]`: what the project states about a net, ranked above what the schematic implies. The power
//! analysis reads it through [`ProjectNets`], an [`erc_analysis::power::NetSource`].

use crate::ctx::Config;
use erc_analysis::power::{
    DeclaredRole, GroundKind, NameRole, NetDecl, NetSource, RailKind, read_name,
};
use erc_model::{Board, Fact, NetId, Provenance};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// The facts of one net
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NetFacts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voltage: Option<NetVoltage>,
    /// The largest current the net carries, amperes
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<f64>,
    /// What the net is, where its name and parts do not say
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<NetUse>,
    /// The bit rate or clock of the signal, hertz
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<f64>,
    /// The level the signal rests at while the product sleeps
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sleep: Option<SleepLevel>,
    /// The impedance the trace must have, ohms: of one line, or of the pair for a line of a differential pair
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub impedance: Option<f64>,
}

impl NetFacts {
    /// The keys of a `[nets."NAME"]` table
    pub const KEYS: &'static [&'static str] =
        &["voltage", "current", "kind", "speed", "sleep", "impedance"];

    /// Whether the project states the fact `key`, one of [`NetFacts::KEYS`]
    pub fn sets(&self, key: &str) -> bool {
        match key {
            "voltage" => self.voltage.is_some(),
            "current" => self.current.is_some(),
            "kind" => self.kind.is_some(),
            "speed" => self.speed.is_some(),
            "sleep" => self.sleep.is_some(),
            "impedance" => self.impedance.is_some(),
            _ => false,
        }
    }

    /// `other` over this: the facts it states win, the rest stay
    pub fn overlay(&mut self, other: &NetFacts) {
        self.voltage = other.voltage.or(self.voltage);
        self.current = other.current.or(self.current);
        self.kind = other.kind.or(self.kind);
        self.speed = other.speed.or(self.speed);
        self.sleep = other.sleep.or(self.sleep);
        self.impedance = other.impedance.or(self.impedance);
    }
}

/// The level of a signal while the product sleeps, as `sleep` states it
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SleepLevel {
    Low,
    High,
}

impl SleepLevel {
    /// The level a name in the project file means
    pub fn from_name(name: &str) -> Option<SleepLevel> {
        Some(match name {
            "low" => SleepLevel::Low,
            "high" => SleepLevel::High,
            _ => return None,
        })
    }

    /// The name in the project file
    pub fn name(self) -> &'static str {
        match self {
            SleepLevel::Low => "low",
            SleepLevel::High => "high",
        }
    }
}

/// What a net is, as `kind` states it
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NetUse {
    Battery,
    Usb,
    /// Power from outside the board
    External,
    /// A signal noise and leakage matter on
    Analog,
}

impl NetUse {
    /// The use a name in the project file means
    pub fn from_name(name: &str) -> Option<NetUse> {
        Some(match name {
            "battery" => NetUse::Battery,
            "usb" => NetUse::Usb,
            "external" => NetUse::External,
            "analog" => NetUse::Analog,
            _ => return None,
        })
    }

    /// The rail a net of this use is, `named` when its name says which; `None` for a signal
    fn rail(self, named: Option<RailKind>) -> Option<RailKind> {
        match self {
            NetUse::Battery => Some(RailKind::Battery),
            NetUse::Usb => Some(RailKind::Usb),
            NetUse::External => Some(named.unwrap_or(RailKind::Supply)),
            NetUse::Analog => None,
        }
    }
}

/// A net's voltage: one value, or a range with an optional nominal value, in volts
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NetVoltage {
    /// The value to compute with: the one value, or the stated nominal of a range
    pub nominal: Option<f64>,
    pub min: f64,
    pub max: f64,
}

impl NetVoltage {
    /// One value
    pub fn fixed(v: f64) -> NetVoltage {
        NetVoltage {
            nominal: Some(v),
            min: v,
            max: v,
        }
    }

    /// A range rather than one value
    pub fn is_range(&self) -> bool {
        self.min != self.max
    }

    /// The largest magnitude the net reaches, for a rating
    pub fn peak(&self) -> f64 {
        self.min.abs().max(self.max.abs())
    }
}

/// `3.3 V`, `3 to 4.2 V`, or `3.7 V (3 to 4.2 V)` with a nominal value in the range
impl fmt::Display for NetVoltage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let NetVoltage { nominal, min, max } = self;
        match nominal {
            Some(nominal) if !self.is_range() => write!(f, "{nominal} V"),
            Some(nominal) => write!(f, "{nominal} V ({min} to {max} V)"),
            None => write!(f, "{min} to {max} V"),
        }
    }
}

/// Reads what [`NetVoltage`]'s `Display` writes; each `V` may be missing
impl FromStr for NetVoltage {
    type Err = VoltageError;

    fn from_str(text: &str) -> Result<NetVoltage, VoltageError> {
        let number = |text: &str| {
            let text = text.trim();
            let digits = text.strip_suffix(['V', 'v']).unwrap_or(text).trim_end();
            match digits.parse::<f64>() {
                Ok(v) if v.is_finite() => Ok(v),
                _ => Err(VoltageError::Number(text.to_owned())),
            }
        };
        let (nominal, range) = match text.trim().strip_suffix(')').map(|t| t.split_once('(')) {
            Some(Some((nominal, range))) => (Some(number(nominal)?), range),
            _ => (None, text),
        };
        let Some((min, max)) = range.split_once("to") else {
            return Ok(NetVoltage::fixed(number(text)?));
        };
        let v = NetVoltage {
            nominal,
            min: number(min)?,
            max: number(max)?,
        };
        let is_inside = nominal.is_none_or(|n| (v.min..=v.max).contains(&n));
        match v.min <= v.max && is_inside {
            true => Ok(v),
            false => Err(VoltageError::Order),
        }
    }
}

/// Why a text is not a voltage
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VoltageError {
    /// This part of it is no number of volts
    Number(String),
    /// The lowest voltage is above the highest, or the nominal one is outside them
    Order,
}

impl fmt::Display for VoltageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VoltageError::Number(text) => write!(f, "{text:?} is not a number of volts"),
            VoltageError::Order => {
                f.write_str("the lowest, nominal and highest voltage are not in order")
            }
        }
    }
}

impl std::error::Error for VoltageError {}

/// The project's nets as a source for the power analysis: a net with a voltage is a rail (of its stated `kind`, else
/// the kind its name says, a supply otherwise), or a ground when the voltage is 0 V and the name reads as one or nothing
/// says a rail. Without a voltage, a `kind` that is a source of power makes it a rail unless the name reads as a
/// ground; a current or speed alone says nothing here.
pub struct ProjectNets<'c> {
    pub config: &'c Config,
}

impl NetSource for ProjectNets<'_> {
    fn net(&self, board: &Board, net: NetId) -> Option<NetDecl> {
        // A joined net of linked boards takes what the project states about its first member (NET-13)
        let name = erc_model::system::primary_name(&board.net(net).name);
        let facts = self.config.nets.get(name)?;
        let source = |key: &str| Provenance::ProjectFile {
            file: self.config.file.clone().unwrap_or_default(),
            key: format!("nets.{}.{key}", toml_key(name)),
        };
        let read = read_name(name, false).role;
        let named = match read {
            NameRole::Rail(kind) => Some(kind),
            _ => None,
        };
        let stated = facts.kind.and_then(|k| k.rail(named));
        let Some(v) = facts.voltage else {
            return match (stated, read) {
                (None, _) | (_, NameRole::Ground(_)) => None,
                (Some(kind), _) => Some(NetDecl {
                    role: Fact::new(DeclaredRole::Rail(kind), source("kind")),
                    voltage: None,
                    range: None,
                }),
            };
        };
        let rail = stated.or(named);
        if v.peak() == 0.0 && (rail.is_none() || matches!(read, NameRole::Ground(_))) {
            let kind = match read {
                NameRole::Ground(kind) => kind,
                _ => GroundKind::Signal,
            };
            return Some(NetDecl {
                role: Fact::new(DeclaredRole::Ground(kind), source("voltage")),
                voltage: None,
                range: None,
            });
        }
        let kind = rail.unwrap_or(RailKind::Supply);
        let range = (v.min, v.max);
        let from = if stated.is_some() { "kind" } else { "voltage" };
        Some(NetDecl {
            role: Fact::new(DeclaredRole::Rail(kind), source(from)),
            voltage: v.nominal.map(|n| Fact::new(n, source("voltage"))),
            range: v.is_range().then(|| Fact::new(range, source("voltage"))),
        })
    }
}

/// A net name as a TOML key: bare when it can be, quoted otherwise (`"+3V3"`)
pub fn toml_key(name: &str) -> String {
    let bare = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if bare {
        name.to_owned()
    } else {
        toml::Value::String(name.to_owned()).to_string()
    }
}
