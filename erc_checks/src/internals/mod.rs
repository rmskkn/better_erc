//! Part internals (CFG-11): what sits behind the pins of a connector or a module on headers, so checks see a fan's
//! tach as an open-collector output and a dev board's 3V3 pins as its own regulator's output.
//!
//! A part names its internals in a symbol field, `Internals`, which survives re-annotation:
//!
//! | Field | Meaning |
//! |---|---|
//! | `pc-fan-4pin` | the part is that connector; pins pair by number |
//! | `bluepill:P4` | the part is header `P4` of the module's own schematic; its pins pair with P4's by number |
//! | `bluepill@B:P4` | the same, on the second Blue Pill of the board (instance `B`) |
//! | `bluepill` | the part is the whole module, numbered as the module entry numbers it |
//!
//! The entry is a built-in ([`builtin`]) or one the project file defines under `[internals.NAME]`. The project
//! file's `[parts.REF]` names internals for a part without the field and sets its own pin roles over them.
//! [`apply`] writes the result into each board's [`erc_model::Internals`] and, for pins whose role says how they
//! drive, a pin type fact, before the checks run.

pub mod apply;
pub mod builtin;
pub mod def;

pub use apply::apply;
pub use def::{InternalsDef, PinDef};

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// The symbol field that names a part's internals
pub const FIELD: &str = "Internals";

/// A reference to internals: `name[@instance][:header]`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spec {
    pub name: String,
    /// Tells apart two modules of one kind on a board
    pub instance: Option<String>,
    /// The designator of the header part in the module's own schematic
    pub header: Option<String>,
}

impl Spec {
    /// Reads `name[@instance][:header]`; `None` when it is not one
    pub fn parse(text: &str) -> Option<Spec> {
        let text = text.trim();
        let (rest, header) = match text.split_once(':') {
            Some((r, h)) => (r, Some(h)),
            None => (text, None),
        };
        let (name, instance) = match rest.split_once('@') {
            Some((n, i)) => (n, Some(i)),
            None => (rest, None),
        };
        let word = |s: &str| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        };
        if !word(name) || !instance.is_none_or(word) || !header.is_none_or(word) {
            return None;
        }
        Some(Spec {
            name: name.to_owned(),
            instance: instance.map(str::to_owned),
            header: header.map(str::to_owned),
        })
    }
}

impl fmt::Display for Spec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name)?;
        if let Some(i) = &self.instance {
            write!(f, "@{i}")?;
        }
        if let Some(h) = &self.header {
            write!(f, ":{h}")?;
        }
        Ok(())
    }
}

/// What the project file says about one part, `[parts.REF]`
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PartSettings {
    /// Internals for a part without the field, over the field when it has one (`name[@instance][:header]`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internals: Option<String>,
    /// Pin roles by pin number, over the internals'
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pins: BTreeMap<String, PinDef>,
    /// The Value the part had when these were written; a part with another one is reported
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// The Footprint the part had when these were written; a part with another one is reported
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footprint: Option<String>,
    /// How the part's pins pair with a linked board's header (NET-13); `None`: by number, or as the cable gives
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<erc_model::LinkMap>,
    /// The flat cable to a linked board's header, which gives the pin order (CONN-14)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<crate::link::cable::Cable>,
    /// Which side delays the clocks of the RGMII link of this Ethernet PHY (ETH-2)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rgmii_delay: Option<crate::project_file::rgmii::RgmiiDelay>,
}

impl PartSettings {
    /// The facts of a `[parts.REF]` table that a check needs by name
    pub const KEYS: &'static [&'static str] = &["rgmii_delay"];

    /// Whether the project states the fact `key`, one of [`PartSettings::KEYS`]
    pub fn sets(&self, key: &str) -> bool {
        key == "rgmii_delay" && self.rgmii_delay.is_some()
    }
}

/// The internals a part names and where the name came from (`project file parts.J5.internals`, `J5 field
/// Internals`): the project file's `[parts.REF]` over the field, on the host board (`host`) only
pub(crate) fn named(
    part: &erc_model::Part,
    config: &crate::ctx::Config,
    host: bool,
) -> Option<(String, String)> {
    let own = host
        .then(|| config.parts.get(&part.designator))
        .flatten()
        .and_then(|s| s.internals.as_deref());
    match (own, part.field(FIELD)) {
        (Some(t), _) => Some((
            t.to_owned(),
            format!("project file parts.{}.internals", part.designator),
        )),
        (None, Some(t)) if !t.trim().is_empty() => {
            Some((t.to_owned(), format!("{} field {FIELD}", part.designator)))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
