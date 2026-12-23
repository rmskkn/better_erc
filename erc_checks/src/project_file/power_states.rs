//! `[power_states.NAME]`: a state of the product the schematic does not tell (NET-8), such as sleep or a removed
//! battery: the rails that are off in it and the voltages of the rails that differ.
//!
//! ```toml
//! [power_states.sleep]
//! off = ["+3V3_SENS"]
//! voltages = { "+3V3" = 1.8, VBAT = { min = 3.0, max = 4.2 } }
//! ```
//!
//! A rail the state does not name is unknown to it: neither off nor known to be on.

use super::nets::{NetVoltage, toml_key};
use super::{ProjectFileError, Reader, kind, read_voltage};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use toml::Value;

/// The table of the project file
pub const TABLE: &str = "power_states";

/// One state as the project file gives it, nets by name
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PowerStateDef {
    /// The rails without power
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub off: BTreeSet<String>,
    /// The rails whose voltage differs from the one with everything on
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub voltages: BTreeMap<String, NetVoltage>,
}

/// Every `[power_states.NAME]` table
pub(super) fn read(
    r: &mut Reader,
    v: &Value,
    states: &mut BTreeMap<String, PowerStateDef>,
) -> Result<(), ProjectFileError> {
    for (name, v) in r.table(TABLE, v)? {
        let path = format!("{TABLE}.{}", toml_key(name));
        if name.trim().is_empty() {
            return Err(r.err(&path, "a power state needs a name"));
        }
        let state = read_one(r, &path, v)?;
        states.insert(name.clone(), state);
    }
    if !states.is_empty() {
        r.warnings.push(format!(
            "{}: {TABLE} is read, but no analysis uses it yet (NET-8)",
            r.file
        ));
    }
    Ok(())
}

fn read_one(r: &mut Reader, path: &str, v: &Value) -> Result<PowerStateDef, ProjectFileError> {
    let mut state = PowerStateDef::default();
    for (key, v) in r.table(path, v)? {
        let path = format!("{path}.{key}");
        match key.as_str() {
            "off" => {
                let names = v
                    .as_array()
                    .ok_or_else(|| r.err(&path, format!("a list of nets, not {}", kind(v))))?;
                for name in names {
                    state.off.insert(r.string(&path, name)?.to_owned());
                }
            }
            "voltages" => {
                for (net, v) in r.table(&path, v)? {
                    let volts = read_voltage(r, &format!("{path}.{}", toml_key(net)), v)?;
                    state.voltages.insert(net.clone(), volts);
                }
            }
            _ => r.unknown(&path),
        }
    }
    if let Some(net) = state.voltages.keys().find(|n| state.off.contains(*n)) {
        return Err(r.err(path, format!("{net} is off and has a voltage")));
    }
    Ok(state)
}
