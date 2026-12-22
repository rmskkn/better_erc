//! The voltage a connector is rated for, for `CONN-12` and `RATE-19`

use crate::Ctx;
use crate::project_file::nets::toml_key;
use crate::rate::rate_17_capacitors::{RatedVoltage, listed_voltage};
use erc_model::{PartId, Provenance};

/// The rated voltage of a connector: `connectors.REF.rated_voltage` of the project file, else the lowest the parts
/// snapshot has for its MPNs
pub(crate) fn connector_voltage(cx: &Ctx, part: PartId) -> Option<RatedVoltage> {
    let reference = &cx.board().part(part).designator;
    let stated = cx
        .config()
        .connectors
        .get(reference)
        .and_then(|facts| facts.rated_voltage);
    match stated {
        Some(volts) => Some(RatedVoltage {
            volts,
            name: "rated_voltage".to_owned(),
            source: connector_fact(cx, part, "rated_voltage"),
        }),
        None => listed_voltage(cx, part),
    }
}

/// Where the project file states the fact `key` of a connector
pub(crate) fn connector_fact(cx: &Ctx, part: PartId, key: &str) -> Provenance {
    Provenance::ProjectFile {
        file: cx.config().file.clone().unwrap_or_default(),
        key: format!(
            "connectors.{}.{key}",
            toml_key(&cx.board().part(part).designator)
        ),
    }
}
