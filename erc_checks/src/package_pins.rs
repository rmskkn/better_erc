//! The pins of a package: how many the footprint's name states, and what the part data says of the exposed pad.

use crate::Ctx;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{PinUse, named_pins};
use erc_model::part_data::{PartEntry, RequiredKind, RequiredTo, WhenOpen};
use erc_model::{NetId, PartId, PinId, Provenance};

/// Endings of the names of package families whose leads are numbered from 1 without a gap
const FAMILIES: &[&str] = &[
    "QFN", "DFN", "SON", "QFP", "SOIC", "SOP", "DIP", "LCC", "LFCSP", "MLF", "SOJ", "SSO",
];

/// Families whose names have a number of their own before the pin count
const NUMBERED_FAMILIES: &[&str] = &[
    "TSOT-23-",
    "SOT-23-",
    "SC-70-",
    "SC-74-",
    "SC-74A-",
    "TSOP-I-",
    "TSOP-II-",
    "LFCSP-WD-",
    "LFCSP-VQ-",
    "LFCSP-UQ-",
];

/// The fewest leads of a package that is looked at
const LEADS_MIN: u32 = 3;

/// The leads and exposed pads a footprint's name states
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PackagePins {
    pub leads: u32,
    /// Exposed pads (`-1EP`)
    pub pads: u32,
}

impl PackagePins {
    /// Reads a footprint name as KiCad's libraries write it: `QFN-24-1EP_4x4mm_P0.5mm`, `SOIC-8_3.9x4.9mm_P1.27mm`,
    /// `SOT-23-5`. `None` for any other name, and for a package with leads left out (`MSOP-12-16_3x4mm`).
    pub fn of_footprint(footprint: &str) -> Option<PackagePins> {
        let name = footprint.rsplit(':').next()?;
        name.split('_').find_map(PackagePins::of_word)
    }

    fn of_word(word: &str) -> Option<PackagePins> {
        let numbered = NUMBERED_FAMILIES
            .iter()
            .find_map(|family| word.strip_prefix(family));
        let counts = match numbered {
            Some(counts) => counts,
            None => {
                let (family, counts) = word.split_once('-')?;
                let known = family == "SO" || FAMILIES.iter().any(|f| family.ends_with(f));
                known.then_some(counts)?
            }
        };
        let (leads, pads) = match counts.split_once('-') {
            Some((leads, pads)) => (leads, pads.strip_suffix("EP")?.parse().ok()?),
            None => (counts, 0),
        };
        // `SOIC-16W`, the wide body
        let leads: u32 = leads.strip_suffix('W').unwrap_or(leads).parse().ok()?;
        (leads >= LEADS_MIN).then_some(PackagePins { leads, pads })
    }
}

/// The names datasheets and symbols give an exposed pad, without separators
const PAD_NAMES: &[&str] = &[
    "EP",
    "EPAD",
    "EXP",
    "DAP",
    "PAD",
    "PPAD",
    "POWERPAD",
    "THERMALPAD",
    "EXPOSEDPAD",
    "EXPOSEDTHERMALPAD",
];

fn is_pad_name(name: &str) -> bool {
    let plain: String = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    PAD_NAMES.contains(&plain.as_str())
}

fn all_pad_names(names: &[String]) -> bool {
    !names.is_empty() && names.iter().all(|n| is_pad_name(n))
}

/// Where the datasheet wants an exposed pad
#[derive(Clone, Copy, Debug)]
pub(crate) enum Wanted<'c> {
    /// Connected there
    Tied(&'c RequiredTo),
    /// Connected to nothing
    Open,
    /// The datasheet leaves it to the designer, or the data does not say
    Free,
}

/// An exposed pad the part data describes
pub(crate) struct ExposedPad<'c> {
    /// The symbol's pins for it
    pub pins: Vec<PinId>,
    pub wanted: Wanted<'c>,
    /// The document and the place in it
    pub doc: &'c str,
    pub source: Provenance,
}

/// The part database as the source of a fact
pub(crate) fn from_entry(entry: &PartEntry) -> Provenance {
    Provenance::PartDb {
        file: entry.file.clone(),
        entry: entry.entry.clone(),
    }
}

/// The exposed pads that the part data describes and the symbol has a pin for
pub(crate) fn exposed_pads<'c>(cx: &'c Ctx<'_>, part: PartId) -> Vec<ExposedPad<'c>> {
    let Some(entry) = cx.part_data().get(part) else {
        return Vec::new();
    };
    let ties = entry
        .data
        .required
        .iter()
        .filter(|r| r.kind == RequiredKind::Tie && all_pad_names(&r.pins))
        .map(|r| (&r.pins, Wanted::Tied(&r.to), r.doc.as_str()));
    let mut described: Vec<(&Vec<String>, Wanted, &str)> = ties.collect();
    if described.is_empty() {
        let pins = entry.data.pins.iter().filter(|d| all_pad_names(&d.names));
        described.extend(pins.map(|d| {
            let wanted = if d.when_open == Some(WhenOpen::Required) {
                Wanted::Open
            } else {
                Wanted::Free
            };
            (&d.names, wanted, d.doc.as_str())
        }));
    }
    described
        .into_iter()
        .filter_map(|(names, wanted, doc)| {
            let pins = pad_pins(cx, part, names);
            (!pins.is_empty()).then(|| ExposedPad {
                pins,
                wanted,
                doc,
                source: from_entry(entry),
            })
        })
        .collect()
}

/// The symbol's pins for an exposed pad: by the datasheet's name, else by a name of its own (`EP_GND`), else by the
/// numbers after the package's leads
fn pad_pins(cx: &Ctx, part: PartId, names: &[String]) -> Vec<PinId> {
    let named = named_pins(cx.view(), part, names);
    if !named.is_empty() {
        return named;
    }
    let used: Vec<PinId> = cx
        .pins()
        .of_part(cx.view(), part, |u| u == PinUse::ExposedPad)
        .collect();
    if !used.is_empty() {
        return used;
    }
    let Some(package) = cx
        .view()
        .field(part, "Footprint")
        .and_then(PackagePins::of_footprint)
    else {
        return Vec::new();
    };
    let b = cx.board();
    let pads = package.leads + 1..=package.leads + package.pads;
    b.part(part)
        .pins
        .iter()
        .copied()
        .filter(|p| {
            b.pin(*p)
                .number
                .parse::<u32>()
                .is_ok_and(|n| pads.contains(&n))
        })
        .collect()
}

/// The net of a pin that is connected to a rail, a ground or a pin other than `own`
pub(crate) fn connected(cx: &Ctx, pin: PinId, own: &[PinId]) -> Option<NetId> {
    let b = cx.board();
    b.pin(pin).net.filter(|net| {
        let symbol = b
            .net(*net)
            .labels
            .iter()
            .any(|l| b.label(*l).kind.is_power());
        symbol || net_pins(b, *net).any(|p| !own.contains(&p))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_in_footprint_names() {
        let read = |name: &str| PackagePins::of_footprint(name).map(|p| (p.leads, p.pads));
        for (name, wanted) in [
            (
                "Package_DFN_QFN:QFN-24-1EP_4x4mm_P0.5mm_EP2.6x2.6mm",
                Some((24, 1)),
            ),
            ("Package_SO:SOIC-16W_7.5x10.3mm_P1.27mm", Some((16, 0))),
            ("Package_TO_SOT_SMD:SOT-23-5", Some((5, 0))),
            ("Package_TO_SOT_SMD:SOT-353_SC-70-5", Some((5, 0))),
            (
                "Package_CSP:LFCSP-WD-8-1EP_3x3mm_P0.65mm_EP1.6x2.44mm",
                Some((8, 1)),
            ),
            ("Package_CSP:LFCSP-16_3x3mm_P0.5mm", Some((16, 0))),
            ("Package_SO:TSOP-II-54_22.2x10.16mm_P0.8mm", Some((54, 0))),
            ("Package_SO:MSOP-12-16_3x4mm_P0.5mm", None),
            ("Package_TO_SOT_SMD:SOT-23", None),
            ("Package_BGA:BGA-144_13.0x13.0mm", None),
            ("Vendor:VQFN-HR-14_4x3.5mm", None),
        ] {
            assert_eq!(read(name), wanted, "{name}");
        }
    }

    #[test]
    fn exposed_pad_names() {
        assert!(is_pad_name("Thermal Pad"));
        assert!(is_pad_name("PowerPAD"));
        assert!(!is_pad_name("GND"));
    }
}
