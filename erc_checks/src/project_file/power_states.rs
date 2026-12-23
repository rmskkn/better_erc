//! `[power_states.NAME]`: a state of the product the schematic does not tell (NET-8), such as sleep or a removed
//! battery: the rails that are off in it and the voltages of the rails that differ.
//!
//! ```toml
//! [power_states.sleep]
//! off = ["+3V3_SENS"]
//! voltages = { "+3V3" = 1.8, VBAT = { min = 3.0, max = 4.2 } }
//! ```
//!
//! A rail the state does not name is unknown to it, unless what the state says decides it: one fed only from rails that
//! are off is off as well.

use super::nets::{NetVoltage, toml_key};
use super::{ProjectFileError, Reader, kind, read_voltage};
use crate::ctx::Config;
use erc_analysis::power_states::{EVERYTHING_ON, GivenState};
use erc_analysis::power_tree::Span;
use erc_model::system::primary_name;
use erc_model::{Board, Design, NetId, Provenance};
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
        if name == EVERYTHING_ON {
            let why = "this is the state with every supply present, which the schematic gives";
            return Err(r.err(&path, why));
        }
        let state = read_one(r, &path, v)?;
        states.insert(name.clone(), state);
    }
    Ok(())
}

/// The states of the project file for the power analysis of a board. A net of linked boards goes by its name on the
/// first of them, as in `[nets]`. A name the board has no net of is left out: [`absent_nets`] tells of it.
pub fn given(config: &Config, board: &Board) -> Vec<GivenState> {
    if config.power_states.is_empty() {
        return Vec::new();
    }
    let nets: BTreeMap<&str, NetId> = board
        .nets
        .iter()
        .enumerate()
        .map(|(i, net)| (primary_name(&net.name), NetId::from_index(i)))
        .collect();
    let states = config.power_states.iter();
    states
        .map(|(name, def)| GivenState {
            name: name.clone(),
            off: def
                .off
                .iter()
                .filter_map(|net| nets.get(net.as_str()).copied())
                .collect(),
            volts: def
                .voltages
                .iter()
                .filter_map(|(net, volts)| Some((*nets.get(net.as_str())?, span(volts))))
                .collect(),
            source: Provenance::ProjectFile {
                file: config.file.clone().unwrap_or_default(),
                key: format!("{TABLE}.{}", toml_key(name)),
            },
        })
        .collect()
}

/// The voltage to compute with is the middle of a range that states none
fn span(volts: &NetVoltage) -> Span {
    Span {
        min: volts.min,
        nominal: volts.nominal.unwrap_or((volts.min + volts.max) / 2.0),
        max: volts.max,
    }
}

/// The nets of the power states that no board has, one message each
pub fn absent_nets(config: &Config, design: &Design) -> Vec<String> {
    let boards = design.boards.iter();
    let names: BTreeSet<&str> = boards
        .flat_map(|b| b.nets.iter().map(|n| n.name.as_str()))
        .collect();
    let mut out = Vec::new();
    for (state, def) in &config.power_states {
        let absent = def.off.iter().chain(def.voltages.keys());
        out.extend(absent.filter(|net| !names.contains(net.as_str())).map(|net| {
            format!(
                "{TABLE}.{}: no board has a net {net}",
                toml_key(state)
            )
        }));
    }
    out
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project_file::ProjectFile;
    use erc_model::{Facts, Net, NetKind};

    fn config(text: &str) -> Config {
        ProjectFile::parse("t.berc.toml", text).unwrap().config
    }

    #[test]
    fn a_net_no_board_has_is_told() {
        let config =
            config("[power_states.sleep]\noff = [\"+1V8\"]\nvoltages = { \"+3V3\" = 1.8 }\n");
        assert_eq!(
            absent_nets(&config, &Design::default()),
            [
                "power_states.sleep: no board has a net +1V8",
                "power_states.sleep: no board has a net +3V3",
            ]
        );
    }

    #[test]
    fn a_state_of_the_file_comes_with_its_nets_and_its_key() {
        let config = config(
            "[power_states.sleep]\noff = [\"+1V8\", \"GONE\"]\nvoltages = { \"+3V3\" = { min = 3.0, max = 3.6 } }\n",
        );
        let net = |name: &str| Net {
            name: name.to_owned(),
            kind: NetKind::Power,
            class: Facts::default(),
            pins: Vec::new(),
            labels: Vec::new(),
        };
        let board = Board {
            nets: vec![net("+1V8"), net("+3V3 = sensor/+3V3")],
            ..Default::default()
        };
        let states = given(&config, &board);
        let [state] = states.as_slice() else {
            panic!("{states:?}");
        };
        assert_eq!(state.off, BTreeSet::from([NetId::from_index(0)]));
        let volts = state.volts[&NetId::from_index(1)];
        assert!((volts.nominal - 3.3).abs() < 1e-9);
        assert_eq!(
            state.source,
            Provenance::ProjectFile {
                file: "t.berc.toml".to_owned(),
                key: "power_states.sleep".to_owned(),
            }
        );
    }

    #[test]
    fn the_name_of_everything_on_is_refused() {
        let text = "[power_states.\"everything on\"]\noff = [\"+1V8\"]\n";
        let e = ProjectFile::parse("t.berc.toml", text).unwrap_err();
        assert!(e.to_string().contains("every supply present"), "{e}");
    }
}
