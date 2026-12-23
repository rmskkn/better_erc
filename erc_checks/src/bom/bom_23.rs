//! `BOM-23` Order codes of one part that are not the same part

use crate::component::{self, SAME_REL};
use crate::meta::*;
use crate::package_pins::PackagePins;
use crate::package_pins::from_entry;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::part_data::{Figure, PartEntry};
use erc_model::{PartId, Provenance, Unit};
use erc_parts::db::entries_of;
use erc_parts::lock::PartKey;
use erc_parts::mpn::mpn_entries;
use std::collections::{BTreeMap, BTreeSet};

pub struct Bom23;

static META: CheckMeta = CheckMeta {
    id: "BOM-23",
    category: "BOM",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartDb],
    overlaps: &[],
    params: &[
        Param {
            name: "difference",
            default: 0.05,
            unit: "",
            doc: "how far the fixed output, gain, zener voltage or load capacitance of two order codes may be apart, \
                  as a share of the larger",
            choices: &[],
        },
        Param {
            name: "standoff_difference",
            default: 0.25,
            unit: "",
            doc: "how far the stand-off voltages of two TVS diodes may be apart, as a share of the larger",
            choices: &[],
        },
    ],
};

/// The snapshot's key of the package, as a distributor names it
const CASE: &str = "case";

/// A figure that is part of what a component is, not of how good it is
struct Trait {
    key: &'static str,
    name: &'static str,
    /// `None` for a ratio
    unit: Option<Unit>,
    /// The setting for how far two of it may be apart
    limit: &'static str,
}

const TRAITS: &[Trait] = &[
    Trait {
        key: "vout",
        name: "fixed output",
        unit: Some(Unit::Volt),
        limit: "difference",
    },
    Trait {
        key: "gain",
        name: "gain",
        unit: None,
        limit: "difference",
    },
    Trait {
        key: "zener_voltage",
        name: "zener voltage",
        unit: Some(Unit::Volt),
        limit: "difference",
    },
    Trait {
        key: "cap_load",
        name: "load capacitance",
        unit: Some(Unit::Farad),
        limit: "difference",
    },
    Trait {
        key: "standoff",
        name: "stand-off voltage",
        unit: Some(Unit::Volt),
        limit: "standoff_difference",
    },
];

/// What one order code has of a trait
struct Stated<'c> {
    code: &'c str,
    value: f64,
    source: Provenance,
}

/// The typical value of a figure, else the middle of its limits, else the one limit it has
fn nominal(figure: &Figure) -> Option<f64> {
    let middle = || Some((figure.min? + figure.max?) / 2.0);
    figure.typ.or_else(middle).or(figure.max).or(figure.min)
}

/// The number of leads a distributor's package name gives (`SOT-23-6`, `16-VFQFN Exposed Pad`,
/// `5-TSSOP, SC-70-5, SOT-353`, `SOIC-8`); `None` where it gives none or two
fn leads(case: &str) -> Option<u32> {
    let counts: BTreeSet<u32> = case.split(", ").filter_map(leads_of_name).collect();
    counts.first().copied().filter(|_| counts.len() == 1)
}

fn leads_of_name(name: &str) -> Option<u32> {
    let digits = |text: &str| {
        let end = text
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(text.len());
        text[..end].parse().ok()
    };
    for family in ["SOT-23-", "TSOT-23-", "SC-70-"] {
        if let Some(rest) = name.strip_prefix(family) {
            return digits(rest);
        }
    }
    // `SOIC-8`, `QFN-32-EP(5x5)`
    let plain = name.split_once('(').map_or(name, |(plain, _)| plain).trim();
    let plain = plain.strip_suffix("-EP").unwrap_or(plain);
    if let Some(package) = PackagePins::of_footprint(plain) {
        return Some(package.leads);
    }
    // `16-VFQFN`, not the case size `0402 (1005 Metric)` or a millimetre
    let (count, family) = name.split_once('-')?;
    let named = family.starts_with(|c: char| c.is_ascii_uppercase());
    count.parse().ok().filter(|_| named)
}

/// The stated values in groups that agree within `limit`, a share of the larger, in the order of the codes; `None`
/// when all of them agree
fn groups<'s, 'c>(stated: &'s [Stated<'c>], limit: f64) -> Option<Vec<Vec<&'s Stated<'c>>>> {
    let same = |a: f64, b: f64| {
        let larger = a.abs().max(b.abs());
        (a - b).abs() <= (limit + SAME_REL) * larger
    };
    let mut out: Vec<Vec<&Stated>> = Vec::new();
    for s in stated {
        match out.iter_mut().find(|g| same(g[0].value, s.value)) {
            Some(group) => group.push(s),
            None => out.push(vec![s]),
        }
    }
    (out.len() > 1).then_some(out)
}

/// A trait in which the order codes differ
struct Difference {
    /// `fixed output 3.3 V (EX100-33) and 1.8 V (EX100-18)`
    text: String,
    /// Per order code: what it is of, the value and its source
    facts: Vec<(String, String, Provenance)>,
}

impl Difference {
    fn of(name: &str, stated: &[Stated], limit: f64, show: impl Fn(f64) -> String) -> Option<Self> {
        let sides: Vec<String> = groups(stated, limit)?
            .iter()
            .map(|group| {
                let codes: Vec<&str> = group.iter().map(|s| s.code).collect();
                format!("{} ({})", show(group[0].value), codes.join(", "))
            })
            .collect();
        Some(Difference {
            text: format!("{name} {}", and_list(&sides)),
            facts: stated
                .iter()
                .map(|s| {
                    (
                        format!("{} {name}", s.code),
                        show(s.value),
                        s.source.clone(),
                    )
                })
                .collect(),
        })
    }
}

/// What the order codes of `part` differ in, by the part database and the parts snapshot
fn differences(cx: &Ctx, part: PartId, codes: &[PartKey]) -> Vec<Difference> {
    let numbers: Vec<&str> = codes.iter().map(|c| c.mpn.as_str()).collect();
    let entries: Vec<Option<PartEntry>> = entries_of(&cx.config().part_files, &numbers);
    let mut out: Vec<Difference> = TRAITS
        .iter()
        .filter_map(|t| {
            let stated: Vec<Stated> = numbers
                .iter()
                .zip(&entries)
                .filter_map(|(code, entry)| {
                    let entry = entry.as_ref()?;
                    Some(Stated {
                        code,
                        value: nominal(entry.data.figures.get(t.key)?)?,
                        source: from_entry(entry),
                    })
                })
                .collect();
            Difference::of(t.name, &stated, cx.param(&META, t.limit), |v| {
                t.unit.map_or_else(|| v.to_string(), |u| format_si(v, u))
            })
        })
        .collect();
    let candidates = component::candidates(cx, part);
    let counts: Vec<Stated> = codes
        .iter()
        .filter_map(|code| {
            let c = candidates.iter().find(|c| c.mpn == code.mpn)?;
            Some(Stated {
                code: &code.mpn,
                value: f64::from(leads(c.text(CASE)?)?),
                source: c.source(CASE),
            })
        })
        .collect();
    out.extend(Difference::of("number of leads", &counts, 0.0, |v| {
        v.to_string()
    }));
    out
}

impl Check for Bom23 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Every fitted part with two order codes or more: what the part database and the parts snapshot say they are,
    /// compared with each other. One finding for all parts with the same codes.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut by_codes: BTreeMap<Vec<PartKey>, Vec<PartId>> = BTreeMap::new();
        for p in cx.view().fitted_components() {
            let mut codes: Vec<PartKey> = Vec::new();
            for e in mpn_entries(cx.view(), p) {
                if !codes.iter().any(|c| c.mpn == e.mpn) {
                    codes.push(e.key());
                }
            }
            if codes.len() > 1 {
                by_codes.entry(codes).or_default().push(p);
            }
        }
        by_codes
            .into_iter()
            .filter_map(|(codes, parts)| {
                let found = differences(cx, *parts.first()?, &codes);
                if found.is_empty() {
                    return None;
                }
                let texts: Vec<&str> = found.iter().map(|d| d.text.as_str()).collect();
                let refs = designators(cx, parts.iter().copied());
                let mut f = cx
                    .finding(&META)
                    .parts(parts)
                    .message(format!(
                        "the MPNs of {refs} are not the same part: {}",
                        texts.join("; ")
                    ))
                    .fix(
                        "keep the MPNs that fit the circuit and take the others off the part; a difference that a \
                         variant wants belongs in the variant's own fields",
                    );
                for (name, value, source) in found.into_iter().flat_map(|d| d.facts) {
                    f = f.input(&name, &value).fact(name, value, source);
                }
                Some(f.build())
            })
            .collect()
    }
}

inventory::submit!(Registered(&Bom23));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{fingerprints, fingerprints_with, with_lock};

    const SCH: &str = "bom-23_order_codes_differ";

    #[test]
    fn lead_counts() {
        for (case, wanted) in [
            ("SOT-23-6", Some(6)),
            ("SOT-23-6 Thin, TSOT-23-6", Some(6)),
            ("5-TSSOP, SC-70-5, SOT-353", Some(5)),
            ("3-SMD, SOT-23-3 Variant", Some(3)),
            ("TO-236-3, SC-59, SOT-23-3", Some(3)),
            ("16-VFQFN Exposed Pad", Some(16)),
            ("SOIC-8", Some(8)),
            ("TSSOP-16", Some(16)),
            ("QFN-32-EP(5x5)", Some(32)),
            ("8-SOIC (0.154\", 3.90mm Width)", Some(8)),
            ("0402 (1005 Metric)", None),
            ("SC-74A, SOT-753", None),
            ("4-SMD, 6-SMD", None),
        ] {
            assert_eq!(leads(case), wanted, "{case}");
        }
    }

    // U1: a 3.3 V and a 1.8 V regulator. U2: gains of 20 and 50. D1, D2: zeners of 5.6 V and 3.6 V. D3: TVS diodes for
    // 58 V and 36 V. U5: five and six leads. U7: `SOIC-8` and `10-MSOP`. Right: U3 (two order codes of one 3.3 V output), D4 (5.6 V by two codes),
    // U4 (one order code), U6 (one code the data does not know).
    #[test]
    fn codes_of_different_parts() {
        let found = fingerprints_with(&Bom23, SCH, &with_lock(SCH));
        assert_eq!(
            found,
            [
                "BOM-23:part D1|part D2",
                "BOM-23:part D3",
                "BOM-23:part U1",
                "BOM-23:part U2",
                "BOM-23:part U5",
                "BOM-23:part U7",
            ],
            "{found:?}"
        );
    }

    // The number of leads comes from the snapshot, the rest does not need it
    #[test]
    fn without_a_snapshot() {
        let found = fingerprints(&Bom23, SCH);
        assert_eq!(found.len(), 4, "{found:?}");
    }
}
