//! The voltages that the resistor checks work with

use crate::Ctx;
use crate::project_file::nets::toml_key;
use erc_model::system::primary_name;
use erc_model::{NetId, Provenance};

/// The highest voltage of a net against ground and where it is from: 0 V for a ground, a rail's, else what the project
/// file states for the net
pub(super) fn volts(cx: &Ctx, net: NetId) -> Option<(f64, Provenance)> {
    if cx.power().is_ground(net) {
        let rule = "a ground is 0 V".to_owned();
        return Some((0.0, Provenance::Derived { rule }));
    }
    if let Some(rail) = cx.power_tree().voltage(net) {
        return Some((rail.value.0.max, rail.source.clone()));
    }
    let stated = cx.project_net(net)?.voltage?;
    let key = toml_key(primary_name(&cx.board().net(net).name));
    Some((
        stated.max,
        Provenance::ProjectFile {
            file: cx.config().file.clone().unwrap_or_default(),
            key: format!("nets.{key}.voltage"),
        },
    ))
}
