//! `BOM-15` MPN not recommended for new designs, on its last order or obsolete

use crate::component::{self, Candidate};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_model::{PartId, Provenance, Subject};
use erc_parts::lock::PartKey;
use std::collections::BTreeMap;

pub struct Bom15;

static META: CheckMeta = CheckMeta {
    id: "BOM-15",
    category: "BOM",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartsLock],
    overlaps: &[],
    params: &[],
};

/// The snapshot's key of a part's status
const LIFECYCLE: &str = "lifecycle";

/// Where a part is in its life
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Production,
    NotForNewDesigns,
    LastBuy,
    Obsolete,
}

impl Status {
    /// Reads a distributor's or maker's words. `None` for others, and for a part that one distributor stopped
    /// selling (`Discontinued at DigiKey`): that says nothing about its maker.
    fn read(text: &str) -> Option<Status> {
        let plain: String = text
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_lowercase())
            .collect();
        Some(match plain.as_str() {
            "active" | "production" | "inproduction" => Status::Production,
            "nrnd"
            | "notfornewdesign"
            | "notfornewdesigns"
            | "notrecommendedfornewdesign"
            | "notrecommendedfornewdesigns" => Status::NotForNewDesigns,
            // TI's `LIFEBUY`: a lifetime-buy period is in effect
            "lastbuy" | "lasttimebuy" | "lifebuy" | "lifetimebuy" => Status::LastBuy,
            "obsolete" | "discontinued" | "endoflife" | "eol" => Status::Obsolete,
            _ => return None,
        })
    }

    fn describe(self) -> &'static str {
        match self {
            Status::Production => "in production",
            Status::NotForNewDesigns => "not recommended for new designs",
            Status::LastBuy => "on its last orders",
            Status::Obsolete => "obsolete",
        }
    }
}

/// An MPN that is on its way out, and the parts that carry it
struct Ending {
    status: Status,
    /// The source's word for it and the day it was read
    stated: String,
    source: Provenance,
    parts: Vec<PartId>,
    /// Those of `parts` with no other MPN known to be in production
    alone: Vec<PartId>,
}

/// The status of one MPN of a part
fn status_of(candidate: &Candidate) -> Option<Status> {
    Status::read(candidate.text(LIFECYCLE)?)
}

/// `Obsolete, 2026-11-25`: a status grows old, so the finding says of when it is
fn stated(candidate: &Candidate) -> String {
    let text = candidate.text(LIFECYCLE).unwrap_or_default();
    let day = candidate
        .part
        .fact(LIFECYCLE)
        .and_then(|f| f.at.split('T').next())
        .unwrap_or_default();
    if day.is_empty() {
        text.to_owned()
    } else {
        format!("{text}, {day}")
    }
}

impl Check for Bom15 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Every MPN of the fitted parts with a status in the parts snapshot other than in production: one finding per
    /// MPN (and maker), on the parts carrying it, that says which of them name no other MPN in production
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(lock) = cx.parts() else {
            return Vec::new();
        };
        let asked = lock.keys.iter().any(|k| k == LIFECYCLE);
        if !asked || lock.unknown_keys.iter().any(|k| k == LIFECYCLE) {
            cx.note(format!(
                "{}: the parts snapshot says of no part whether it is still made: refresh it from a source that knows",
                META.id
            ));
            return Vec::new();
        }
        let mut endings: BTreeMap<PartKey, Ending> = BTreeMap::new();
        for p in cx.view().fitted_components() {
            let candidates = component::candidates(cx, p);
            let alone = !candidates
                .iter()
                .any(|c| status_of(c) == Some(Status::Production));
            for c in &candidates {
                let Some(status) = status_of(c).filter(|s| *s != Status::Production) else {
                    continue;
                };
                let ending = endings.entry(c.part.key()).or_insert_with(|| Ending {
                    status,
                    stated: stated(c),
                    source: c.source(LIFECYCLE),
                    parts: Vec::new(),
                    alone: Vec::new(),
                });
                if !ending.parts.contains(&p) {
                    ending.parts.push(p);
                    if alone {
                        ending.alone.push(p);
                    }
                }
            }
        }
        endings
            .into_iter()
            .map(|(key, ending)| finding(cx, &key, &ending))
            .collect()
    }
}

/// The finding on one MPN
fn finding(cx: &Ctx, key: &PartKey, e: &Ending) -> Finding {
    let mpn = key.describe();
    let others = if e.alone.is_empty() {
        let who = if e.parts.len() == 1 {
            "it"
        } else {
            "each of them"
        };
        format!("{who} also names an MPN in production")
    } else {
        format!(
            "{} {} no other MPN known to be in production",
            designators(cx, e.alone.iter().copied()),
            if e.alone.len() == 1 { "names" } else { "name" }
        )
    };
    let fix = if e.alone.is_empty() {
        "take the MPN off the parts, or order what production needs of it"
    } else {
        "choose a part in production, or add one as another MPN of the part"
    };
    let mut f = cx.finding(&META).parts(e.parts.iter().copied());
    // Two MPNs of one part are two findings: the MPN is in the fingerprint
    if let Some(first) = e.parts.first() {
        f = f.item(Subject::Part(cx.board_id, *first), mpn.clone());
    }
    f.message(format!(
        "MPN {mpn} on {} is {}: {others}",
        designators(cx, e.parts.iter().copied()),
        e.status.describe()
    ))
    .fact(format!("{mpn} status"), &e.stated, e.source.clone())
    .input("mpn", &mpn)
    .input("status", e.status.describe())
    .fix(fix)
    .build()
}

inventory::submit!(Registered(&Bom15));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{fingerprints, fingerprints_with, with_lock};

    const SCH: &str = "bom-15_lifecycle";

    #[test]
    fn words() {
        for (text, wanted) in [
            ("Active", Some(Status::Production)),
            ("Not For New Designs", Some(Status::NotForNewDesigns)),
            ("Last Time Buy", Some(Status::LastBuy)),
            ("LastBuy", Some(Status::LastBuy)),
            ("LIFEBUY", Some(Status::LastBuy)),
            (
                "Not Recommended for New Design",
                Some(Status::NotForNewDesigns),
            ),
            ("Obsolete", Some(Status::Obsolete)),
            ("Discontinued at DigiKey", None),
            ("Preview", None),
        ] {
            assert_eq!(Status::read(text), wanted, "{text}");
        }
    }

    // R1: its only MPN is obsolete. C1, C2: one MPN not for new designs, which C1 has an active one beside. U1: a last
    // time buy, R6: TI's word for one. R7: not recommended for new design, in the singular. Right: R2 (active), R3 (one distributor stopped selling it), R4 (no status known), R5 (obsolete, not
    // fitted).
    #[test]
    fn parts_on_their_way_out() {
        let found = fingerprints_with(&Bom15, SCH, &with_lock(SCH));
        assert_eq!(
            found,
            [
                "BOM-15:item CAP-NRND|part C1|part C2",
                "BOM-15:item IC-LTB|part U1",
                "BOM-15:item RES-LIFEBUY|part R6",
                "BOM-15:item RES-NRND|part R7",
                "BOM-15:item RES-OBS|part R1",
            ],
            "{found:?}"
        );
    }

    // Without a snapshot nothing is said
    #[test]
    fn no_snapshot() {
        let found = fingerprints(&Bom15, SCH);
        assert!(found.is_empty(), "{found:?}");
    }
}
