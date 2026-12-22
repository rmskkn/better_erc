//! What `RATE-17`, `RATE-19` and `RATE-31` share: the technology of a capacitor that is not a ceramic one, the
//! rated voltage its MPNs or its fields state, and which parts another check already reports, so that a capacitor
//! has one finding on its rating.

use crate::component::{self, Candidate};
use crate::meta::Check;
use crate::{Availability, Ctx};
use erc_analysis::value::format_si;
use erc_model::{PartId, Provenance, Subject, Unit};
use std::collections::BTreeSet;

/// The parts snapshot's key of a voltage rating
const RATED_VOLTAGE: &str = "rated_voltage";

/// A capacitor technology that ages, leaks or fails by its voltage in a way a ceramic one does not
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Technology {
    /// With a manganese dioxide cathode
    Tantalum,
    TantalumPolymer,
    /// Aluminium polymer
    Polymer,
    Electrolytic,
    /// A supercapacitor
    DoubleLayer,
}

impl Technology {
    /// The technology a text names; `None` for a ceramic or film one and for a text that names none
    fn read(text: &str) -> Option<Technology> {
        let text = text.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
        let tantalum = has(&["tantal"])
            || text
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|w| w == "tant");
        Some(if tantalum && has(&["polymer"]) {
            Technology::TantalumPolymer
        } else if tantalum {
            Technology::Tantalum
        } else if has(&[
            "supercap",
            "ultracap",
            "edlc",
            "double layer",
            "double-layer",
        ]) {
            Technology::DoubleLayer
        } else if has(&["polymer"]) {
            Technology::Polymer
        } else if has(&[
            "electrolytic",
            "aluminium",
            "aluminum",
            "cp_elec",
            "cp_radial",
            "cp_axial",
        ]) {
            Technology::Electrolytic
        } else {
            return None;
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Technology::Tantalum => "solid tantalum",
            Technology::TantalumPolymer => "tantalum polymer",
            Technology::Polymer => "aluminium polymer",
            Technology::Electrolytic => "aluminium electrolytic",
            Technology::DoubleLayer => "supercapacitor",
        }
    }

    /// The derating key of the rated voltage; none for a supercapacitor
    pub fn derating_key(self) -> Option<&'static str> {
        match self {
            Technology::Tantalum => Some("tantalum_capacitor_v"),
            Technology::TantalumPolymer => Some("tantalum_polymer_capacitor_v"),
            Technology::Polymer => Some("polymer_capacitor_v"),
            Technology::Electrolytic => Some("electrolytic_capacitor_v"),
            Technology::DoubleLayer => None,
        }
    }
}

/// A capacitor's technology and what says so
pub(crate) struct Known {
    pub technology: Technology,
    pub source: Provenance,
}

/// The technology of a capacitor: from the parts snapshot, else from its symbol, `Description` and value, else, as an
/// assumption, from its footprint. `None` for a ceramic capacitor and for one that nothing names.
pub(crate) fn technology(cx: &Ctx, part: PartId) -> Option<Known> {
    let mut listed = false;
    for candidate in component::candidates(cx, part) {
        let Some(text) = candidate.text("technology") else {
            continue;
        };
        if let Some(technology) = Technology::read(text) {
            return Some(Known {
                technology,
                source: candidate.source("technology"),
            });
        }
        listed = true;
    }
    if listed {
        return None;
    }
    let b = cx.board();
    if let Some(symbol) = b.part(part).symbol.map(|s| &b.symbols[s.index()])
        && let Some(technology) =
            Technology::read(&format!("{} {}", symbol.description, symbol.keywords))
    {
        return Some(Known {
            technology,
            source: Provenance::Derived {
                rule: format!("the library symbol says {}", technology.name()),
            },
        });
    }
    for name in ["Description", "Value"] {
        if let Some(field) = component::field(cx, part, name)
            && let Some(technology) = Technology::read(&field.text)
        {
            return Some(Known {
                technology,
                source: field.source,
            });
        }
    }
    let footprint = component::field(cx, part, "Footprint")?;
    let technology = Technology::read(&footprint.text)?;
    Some(Known {
        technology,
        source: Provenance::Assumed {
            rule: format!("{}: {}", footprint.text, technology.name()),
        },
    })
}

/// The voltage a part is rated for
pub(crate) struct RatedVoltage {
    pub volts: f64,
    /// What states it: `Mpn1.rated_voltage`, `Voltage`, `Value`
    pub name: String,
    pub source: Provenance,
}

/// The lowest rated voltage the parts snapshot has for the part's MPNs
pub(crate) fn listed_voltage(cx: &Ctx, part: PartId) -> Option<RatedVoltage> {
    component::candidates(cx, part)
        .iter()
        .filter_map(|c| {
            Some(RatedVoltage {
                volts: c.number(RATED_VOLTAGE)?,
                name: format!("{}.{RATED_VOLTAGE}", c.field),
                source: c.source(RATED_VOLTAGE),
            })
        })
        .min_by(|a, b| a.volts.total_cmp(&b.volts))
}

/// The rated voltage of a capacitor: from the parts snapshot, else its `Voltage` field, else the rating in its value
/// (`10u 16V`)
pub(crate) fn rated_voltage(cx: &Ctx, part: PartId) -> Option<RatedVoltage> {
    if let Some(listed) = listed_voltage(cx, part) {
        return Some(listed);
    }
    if let Some(field) = component::field(cx, part, "Voltage")
        && let Some(volts) = component::quantity(&field.text, Unit::Volt)
    {
        return Some(RatedVoltage {
            volts,
            name: field.from,
            source: field.source,
        });
    }
    let value = cx.values().get(part);
    let rated = value.ratings.iter().find(|r| r.unit == Unit::Volt)?;
    Some(RatedVoltage {
        volts: rated.value,
        name: value.field.clone()?,
        source: value.source.clone()?,
    })
}

/// Whether the parts snapshot has what `RATE-1` needs to judge one of the part's MPNs
pub(crate) fn listed_for_rate_1(cx: &Ctx, part: PartId) -> bool {
    let complete = |c: &Candidate| {
        c.number(RATED_VOLTAGE).is_some()
            && (c.text("technology").is_some() || c.text("dielectric").is_some())
    };
    component::candidates(cx, part).iter().any(complete)
}

/// The parts another check of ratings reports in this run: those of its findings that rest on inputs. Empty when the
/// check is turned off or lacks its data.
pub(crate) fn reported(cx: &Ctx, check: &dyn Check) -> BTreeSet<PartId> {
    let meta = check.meta();
    let missing = |need| matches!(cx.availability(need), Availability::Missing { .. });
    if cx.config().disabled.contains(meta.id) || meta.needs.iter().any(|n| missing(*n)) {
        return BTreeSet::new();
    }
    check
        .run(cx)
        .into_iter()
        .filter(|f| f.input_hash.is_some())
        .flat_map(|f| f.subjects)
        .filter_map(|s| match s.subject {
            Subject::Part(_, part) => Some(part),
            _ => None,
        })
        .collect()
}

pub(crate) fn volts(value: f64) -> String {
    format_si(value, Unit::Volt)
}

#[cfg(test)]
mod tests {
    use super::Technology;

    #[test]
    fn technologies() {
        let read = Technology::read;
        assert_eq!(read("10u 16V TANT"), Some(Technology::Tantalum));
        assert_eq!(
            read("Capacitor_Tantalum_SMD:CP_EIA-3528-21_Kemet-B"),
            Some(Technology::Tantalum)
        );
        assert_eq!(read("tantalum polymer"), Some(Technology::TantalumPolymer));
        assert_eq!(read("aluminium polymer"), Some(Technology::Polymer));
        assert_eq!(
            read("Capacitor_SMD:CP_Elec_6.3x7.7"),
            Some(Technology::Electrolytic)
        );
        assert_eq!(read("Supercapacitor, EDLC"), Some(Technology::DoubleLayer));
        assert_eq!(read("mlcc"), None);
        assert_eq!(read("Polarized capacitor"), None);
    }
}
