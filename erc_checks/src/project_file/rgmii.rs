//! `rgmii_delay` of `[parts.REF]`: which side delays the clock of an RGMII link, in each direction (ETH-2)

use super::{ProjectFileError, Reader, show};
use serde::{Deserialize, Serialize};
use toml::Value;

/// What delays the clock against the data in one direction of an RGMII link
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DelaySide {
    /// The controller, by its registers or device tree
    Mac,
    /// The PHY, by its straps or registers
    Phy,
    /// A longer clock trace
    Trace,
}

impl DelaySide {
    /// The side a name in the project file means
    pub fn from_name(name: &str) -> Option<DelaySide> {
        Some(match name {
            "mac" => DelaySide::Mac,
            "phy" => DelaySide::Phy,
            "trace" => DelaySide::Trace,
            _ => return None,
        })
    }

    /// The name in the project file
    pub fn name(self) -> &'static str {
        match self {
            DelaySide::Mac => "mac",
            DelaySide::Phy => "phy",
            DelaySide::Trace => "trace",
        }
    }
}

/// The delaying side per direction, named from the controller: `tx` towards the PHY
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RgmiiDelay {
    pub tx: DelaySide,
    pub rx: DelaySide,
}

/// `"phy"` for both directions, or `{ tx = "mac", rx = "phy" }`
pub(super) fn read(r: &mut Reader, path: &str, v: &Value) -> Result<RgmiiDelay, ProjectFileError> {
    let side = |r: &Reader, path: &str, v: &Value| {
        v.as_str()
            .and_then(DelaySide::from_name)
            .ok_or_else(|| r.err(path, format!("mac, phy or trace, not {}", show(v))))
    };
    let Value::Table(t) = v else {
        let both = side(r, path, v)?;
        return Ok(RgmiiDelay { tx: both, rx: both });
    };
    let (mut tx, mut rx) = (None, None);
    for (key, v) in t {
        let p = format!("{path}.{key}");
        match key.as_str() {
            "tx" => tx = Some(side(r, &p, v)?),
            "rx" => rx = Some(side(r, &p, v)?),
            _ => r.unknown(&p),
        }
    }
    match (tx, rx) {
        (Some(tx), Some(rx)) => Ok(RgmiiDelay { tx, rx }),
        _ => Err(r.err(path, "both directions, tx and rx, or one side for both")),
    }
}
