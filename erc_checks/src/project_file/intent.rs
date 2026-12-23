//! `[intent]` and `[connectors.REF]`: what the design is for and what its connectors meet, which no schematic says
//! (CFG-2)

use super::nets::toml_key;
use super::{ProjectFileError, Reader, kind, measure, show};
use crate::ctx::Config;
use erc_model::{Design, Unit};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use toml::Value;

/// Absolute zero, °C: no ambient is below it
const ABSOLUTE_ZERO: f64 = -273.15;

/// Something about the place a product works in that decides which parts last there, as `environment` lists it
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Environment {
    /// In a road vehicle
    Automotive,
    /// In a plant, a machine or outdoors
    Industrial,
    /// Sulfur compounds in the air: near rubber, engines, sewage, livestock
    Sulfur,
    /// The board shakes or takes knocks
    Vibration,
}

impl Environment {
    pub const ALL: [Environment; 4] = [
        Environment::Automotive,
        Environment::Industrial,
        Environment::Sulfur,
        Environment::Vibration,
    ];

    /// The name in the project file
    pub fn name(self) -> &'static str {
        match self {
            Environment::Automotive => "automotive",
            Environment::Industrial => "industrial",
            Environment::Sulfur => "sulfur",
            Environment::Vibration => "vibration",
        }
    }
}

/// `[intent]`
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Intent {
    /// Ambient temperature range, °C
    pub ambient: Option<(f64, f64)>,
    /// The voltage an isolation barrier must hold, volts RMS
    pub isolation_voltage: Option<f64>,
    /// Firmware is updated in the field
    pub field_updatable: Option<bool>,
    /// The product knows the time of day, also after its power was off
    pub keeps_time: Option<bool>,
    /// Where the product works; an empty set states that nothing of [`Environment`] applies
    pub environment: Option<BTreeSet<Environment>>,
    /// The product records or plays sound, or stands where a noise of its own is heard
    pub audio: Option<bool>,
    /// What keeps the bounce of buttons from the firmware
    pub debounce: Option<Debounce>,
    /// How long the product must work, years of operation
    pub life_years: Option<f64>,
}

impl Intent {
    /// Whether the project states `key`, a key of `[intent]`
    pub fn sets(&self, key: &str) -> bool {
        match key {
            "ambient" => self.ambient.is_some(),
            "isolation_voltage" => self.isolation_voltage.is_some(),
            "field_updatable" => self.field_updatable.is_some(),
            "keeps_time" => self.keeps_time.is_some(),
            "environment" => self.environment.is_some(),
            "audio" => self.audio.is_some(),
            "debounce" => self.debounce.is_some(),
            "life_years" => self.life_years.is_some(),
            _ => false,
        }
    }

    /// Whether the project says the product works in such a place; false when it states no environment
    pub fn is_in(&self, place: Environment) -> bool {
        self.environment
            .as_ref()
            .is_some_and(|e| e.contains(&place))
    }

    /// `other` over this: what it states wins, the rest stays
    pub fn overlay(&mut self, other: &Intent) {
        self.ambient = other.ambient.or(self.ambient);
        self.isolation_voltage = other.isolation_voltage.or(self.isolation_voltage);
        self.field_updatable = other.field_updatable.or(self.field_updatable);
        self.keeps_time = other.keeps_time.or(self.keeps_time);
        self.audio = other.audio.or(self.audio);
        self.debounce = other.debounce.or(self.debounce);
        self.life_years = other.life_years.or(self.life_years);
        if other.environment.is_some() {
            self.environment.clone_from(&other.environment);
        }
    }
}

/// What keeps the bounce of buttons from the firmware, as `debounce` states it
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Debounce {
    /// A capacitor at each button
    Hardware,
    Software,
}

impl Debounce {
    /// The way a name in the project file means
    pub fn from_name(name: &str) -> Option<Debounce> {
        Some(match name {
            "hardware" => Debounce::Hardware,
            "software" => Debounce::Software,
            _ => return None,
        })
    }
}

/// What a USB port is on the bus, as `usb_role` states it
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsbRole {
    Device,
    Host,
    /// Host or device, by the plug: On-The-Go
    Otg,
}

impl UsbRole {
    /// The role a name in the project file means
    pub fn from_name(name: &str) -> Option<UsbRole> {
        Some(match name {
            "device" => UsbRole::Device,
            "host" => UsbRole::Host,
            "otg" => UsbRole::Otg,
            _ => return None,
        })
    }
}

/// What a Type-C port carries beside power, as `usb_uses` lists it
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UsbUse {
    /// USB 2.0 data on D+ and D-
    Usb2,
    /// SuperSpeed lanes
    Usb3,
    /// DisplayPort, Thunderbolt or USB4: SuperSpeed lanes and SBU
    AlternateMode,
    /// A protocol of the board's own on SBU
    Sideband,
}

impl UsbUse {
    pub const ALL: [UsbUse; 4] = [
        UsbUse::Usb2,
        UsbUse::Usb3,
        UsbUse::AlternateMode,
        UsbUse::Sideband,
    ];

    /// The name in the project file
    pub fn name(self) -> &'static str {
        match self {
            UsbUse::Usb2 => "usb2",
            UsbUse::Usb3 => "usb3",
            UsbUse::AlternateMode => "alternate_mode",
            UsbUse::Sideband => "sideband",
        }
    }
}

/// `[connectors.REF]`
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConnectorFacts {
    /// The cable length, metres
    pub cable_length: Option<f64>,
    /// Plugged with power on
    pub hot_plug: Option<bool>,
    /// The current each contact is rated for, amperes
    pub contact_current: Option<f64>,
    /// The voltage the connector is rated for, volts
    pub rated_voltage: Option<f64>,
    /// What a USB port is on the bus
    pub usb_role: Option<UsbRole>,
    /// What a Type-C port carries
    pub usb_uses: Option<BTreeSet<UsbUse>>,
    /// This board ends the bus the connector carries (CAN, RS-485)
    pub bus_end: Option<bool>,
    /// How many nodes the bus the connector carries has, this board among them
    pub bus_nodes: Option<u32>,
    /// The board tests what is plugged in here by itself
    pub self_test: Option<bool>,
    /// The number of the pin the positive pole of the battery pack comes in on
    pub positive_pin: Option<String>,
}

impl ConnectorFacts {
    /// The keys of a `[connectors.REF]` table
    pub const KEYS: &'static [&'static str] = &[
        "cable_length",
        "hot_plug",
        "contact_current",
        "rated_voltage",
        "usb_role",
        "usb_uses",
        "bus_end",
        "bus_nodes",
        "self_test",
        "positive_pin",
    ];

    /// Whether the project states the fact `key`, one of [`ConnectorFacts::KEYS`]
    pub fn sets(&self, key: &str) -> bool {
        match key {
            "cable_length" => self.cable_length.is_some(),
            "hot_plug" => self.hot_plug.is_some(),
            "contact_current" => self.contact_current.is_some(),
            "rated_voltage" => self.rated_voltage.is_some(),
            "usb_role" => self.usb_role.is_some(),
            "usb_uses" => self.usb_uses.is_some(),
            "bus_end" => self.bus_end.is_some(),
            "bus_nodes" => self.bus_nodes.is_some(),
            "self_test" => self.self_test.is_some(),
            "positive_pin" => self.positive_pin.is_some(),
            _ => false,
        }
    }

    /// `other` over this: the facts it states win, the rest stay
    pub fn overlay(&mut self, other: &ConnectorFacts) {
        self.cable_length = other.cable_length.or(self.cable_length);
        self.hot_plug = other.hot_plug.or(self.hot_plug);
        self.contact_current = other.contact_current.or(self.contact_current);
        self.rated_voltage = other.rated_voltage.or(self.rated_voltage);
        self.bus_end = other.bus_end.or(self.bus_end);
        self.usb_role = other.usb_role.or(self.usb_role);
        if other.usb_uses.is_some() {
            self.usb_uses.clone_from(&other.usb_uses);
        }
        self.bus_nodes = other.bus_nodes.or(self.bus_nodes);
        self.self_test = other.self_test.or(self.self_test);
        if other.positive_pin.is_some() {
            self.positive_pin.clone_from(&other.positive_pin);
        }
    }
}

/// The `[intent]` table
pub(super) fn read(r: &mut Reader, v: &Value, intent: &mut Intent) -> Result<(), ProjectFileError> {
    for (key, v) in r.table("intent", v)? {
        let p = format!("intent.{key}");
        match key.as_str() {
            "ambient" => intent.ambient = Some(ambient(r, &p, v)?),
            "isolation_voltage" => {
                intent.isolation_voltage = Some(measure::positive(r, &p, v, Unit::Volt)?);
            }
            "field_updatable" => intent.field_updatable = Some(r.boolean(&p, v)?),
            "keeps_time" => intent.keeps_time = Some(r.boolean(&p, v)?),
            "environment" => intent.environment = Some(environment(r, &p, v)?),
            "audio" => intent.audio = Some(r.boolean(&p, v)?),
            "debounce" => intent.debounce = Some(debounce(r, &p, v)?),
            "life_years" => intent.life_years = Some(years(r, &p, v)?),
            _ => r.unknown(&p),
        }
    }
    Ok(())
}

/// `["industrial", "sulfur"]`: the words of [`Environment::name`]
fn environment(
    r: &Reader,
    path: &str,
    v: &Value,
) -> Result<BTreeSet<Environment>, ProjectFileError> {
    let Value::Array(words) = v else {
        return Err(r.err(path, format!("an array of words, not {}", kind(v))));
    };
    let read = |word: &Value| {
        Environment::ALL
            .into_iter()
            .find(|place| word.as_str() == Some(place.name()))
            .ok_or_else(|| {
                let allowed = "automotive, industrial, sulfur or vibration";
                r.err(path, format!("{allowed}, not {}", show(word)))
            })
    };
    words.iter().map(read).collect()
}

/// `{ min = -20, max = 60 }`, °C
fn ambient(r: &mut Reader, path: &str, v: &Value) -> Result<(f64, f64), ProjectFileError> {
    let Value::Table(t) = v else {
        return Err(r.err(
            path,
            format!("a range in °C, {{ min, max }}, not {}", kind(v)),
        ));
    };
    let (mut min, mut max) = (None, None);
    for (key, v) in t {
        let p = format!("{path}.{key}");
        match key.as_str() {
            "min" => min = Some(r.number(&p, v)?),
            "max" => max = Some(r.number(&p, v)?),
            _ => r.unknown(&p),
        }
    }
    let (Some(min), Some(max)) = (min, max) else {
        return Err(r.err(path, "a range needs both min and max"));
    };
    if min > max {
        return Err(r.err(path, format!("min {min} °C is above max {max} °C")));
    }
    if min < ABSOLUTE_ZERO {
        return Err(r.err(path, format!("at least {ABSOLUTE_ZERO} °C, not {min}")));
    }
    Ok((min, max))
}

/// Every `[connectors.REF]` table
pub(super) fn read_connectors(
    r: &mut Reader,
    v: &Value,
    config: &mut Config,
) -> Result<(), ProjectFileError> {
    for (reference, v) in r.table("connectors", v)? {
        let path = format!("connectors.{}", toml_key(reference));
        let mut facts = ConnectorFacts::default();
        for (key, v) in r.table(&path, v)? {
            let p = format!("{path}.{key}");
            match key.as_str() {
                "cable_length" => facts.cable_length = Some(measure::metres(r, &p, v)?),
                "hot_plug" => facts.hot_plug = Some(r.boolean(&p, v)?),
                "contact_current" => {
                    facts.contact_current = Some(measure::positive(r, &p, v, Unit::Ampere)?);
                }
                "rated_voltage" => {
                    facts.rated_voltage = Some(measure::positive(r, &p, v, Unit::Volt)?);
                }
                "bus_end" => facts.bus_end = Some(r.boolean(&p, v)?),
                "usb_role" => facts.usb_role = Some(usb_role(r, &p, v)?),
                "usb_uses" => facts.usb_uses = Some(usb_uses(r, &p, v)?),
                "bus_nodes" => facts.bus_nodes = Some(nodes(r, &p, v)?),
                "self_test" => facts.self_test = Some(r.boolean(&p, v)?),
                "positive_pin" => facts.positive_pin = Some(pin_number(r, &p, v)?),
                _ => r.unknown(&p),
            }
        }
        config.connectors.insert(reference.clone(), facts);
    }
    Ok(())
}

/// `"hardware"`: a word of [`Debounce::from_name`]
fn debounce(r: &Reader, path: &str, v: &Value) -> Result<Debounce, ProjectFileError> {
    v.as_str()
        .and_then(Debounce::from_name)
        .ok_or_else(|| r.err(path, format!("hardware or software, not {}", show(v))))
}

/// A time in years above 0
fn years(r: &Reader, path: &str, v: &Value) -> Result<f64, ProjectFileError> {
    v.as_float()
        .or_else(|| v.as_integer().map(|n| n as f64))
        .filter(|n| n.is_finite() && *n > 0.0)
        .ok_or_else(|| {
            let takes = "a number of years above 0";
            r.err(path, format!("{takes}, not {}", show(v)))
        })
}

/// A pin number as the symbol writes it: `"1"`, `"A4"`
fn pin_number(r: &Reader, path: &str, v: &Value) -> Result<String, ProjectFileError> {
    v.as_str()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| {
            let takes = "a pin number as text, like \"1\"";
            r.err(path, format!("{takes}, not {}", show(v)))
        })
}

/// A count of bus nodes: a whole number, this board among them
fn nodes(r: &Reader, path: &str, v: &Value) -> Result<u32, ProjectFileError> {
    v.as_integer()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| *n >= 1)
        .ok_or_else(|| r.err(path, format!("a whole number from 1, not {v}")))
}

/// `"device"`: a word of [`UsbRole::from_name`]
fn usb_role(r: &Reader, path: &str, v: &Value) -> Result<UsbRole, ProjectFileError> {
    v.as_str()
        .and_then(UsbRole::from_name)
        .ok_or_else(|| r.err(path, format!("device, host or otg, not {}", show(v))))
}

/// `["usb2", "usb3"]`: the words of [`UsbUse::name`]
fn usb_uses(r: &Reader, path: &str, v: &Value) -> Result<BTreeSet<UsbUse>, ProjectFileError> {
    let Value::Array(words) = v else {
        return Err(r.err(path, format!("an array of words, not {}", kind(v))));
    };
    let read = |word: &Value| {
        UsbUse::ALL
            .into_iter()
            .find(|usage| word.as_str() == Some(usage.name()))
            .ok_or_else(|| {
                let allowed = "usb2, usb3, alternate_mode or sideband";
                r.err(path, format!("{allowed}, not {}", show(word)))
            })
    };
    words.iter().map(read).collect()
}

/// The `[connectors.REF]` entries whose reference the design's own board has no part of, one message each. A linked
/// board has a project file of its own (NET-13), so its parts do not count.
pub fn absent_connectors(config: &Config, design: &Design) -> Vec<String> {
    let own = design.boards.first();
    config
        .connectors
        .keys()
        .filter(|r| own.is_none_or(|b| b.part_by_designator(r).is_none()))
        .map(|reference| {
            format!(
                "connectors.{}: no board has a part {reference}",
                toml_key(reference)
            )
        })
        .collect()
}
