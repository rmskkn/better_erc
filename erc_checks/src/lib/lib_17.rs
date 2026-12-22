//! `LIB-17` Symbol or footprint link out of date

use super::model_files::refs;
use crate::libraries::{Libraries, LibraryGap, READ};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::{EcadPinType, PartId, PinId, Provenance, SymbolDef, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lib17;

static META: CheckMeta = CheckMeta {
    id: "LIB-17",
    category: "LIB",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Libraries],
    overlaps: &[],
    params: &[READ],
};

/// The most pin differences a message names
const NAMED_MAX: usize = 4;

/// What a link names
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Symbol,
    Footprint,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Symbol => "symbol",
            Kind::Footprint => "footprint",
        }
    }
}

/// One thing to fix: a library that cannot be had takes every link into it along
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Cause {
    Library {
        kind: Kind,
        nick: String,
        why: String,
    },
    NoLibrary {
        kind: Kind,
        id: String,
    },
    NotInLibrary {
        kind: Kind,
        id: String,
    },
    /// The placed copy of a symbol has other pins than the library's
    Outdated {
        id: String,
        pins: Vec<PinChange>,
    },
}

/// A pin number that differs between a placed symbol and its library, and how
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct PinChange {
    number: String,
    how: String,
}

impl Cause {
    fn of(kind: Kind, id: &str, gap: &LibraryGap) -> Cause {
        let id = id.to_owned();
        match gap {
            LibraryGap::NoLibrary => Cause::NoLibrary { kind, id },
            LibraryGap::NotInLibrary => Cause::NotInLibrary { kind, id },
            LibraryGap::Library { nick, why } => Cause::Library {
                kind,
                nick: nick.clone(),
                why: why.clone(),
            },
        }
    }

    /// The link the finding is about, as the design writes it
    fn link(&self) -> (&'static str, &str) {
        match self {
            Cause::Library { kind, nick, .. } => (kind.name(), nick),
            Cause::NoLibrary { kind, id } | Cause::NotInLibrary { kind, id } => (kind.name(), id),
            Cause::Outdated { id, .. } => (Kind::Symbol.name(), id),
        }
    }

    fn message(&self, refs: &str) -> String {
        match self {
            Cause::Library { kind, nick, why } => {
                format!("{} library {nick} of {refs} {why}", kind.name())
            }
            Cause::NoLibrary { kind, id } => {
                format!("{} {id} of {refs} names no library", kind.name())
            }
            Cause::NotInLibrary { kind, id } => {
                format!("{} {id} of {refs} is not in its library", kind.name())
            }
            Cause::Outdated { id, pins } => {
                let shown: Vec<&str> = pins
                    .iter()
                    .take(NAMED_MAX)
                    .map(|p| p.how.as_str())
                    .collect();
                let more = match pins.len().saturating_sub(NAMED_MAX) {
                    0 => String::new(),
                    n => format!("; and {n} more"),
                };
                format!(
                    "symbol {id} of {refs} differs from its library: {}{more}",
                    shown.join("; ")
                )
            }
        }
    }

    fn fix(&self) -> &'static str {
        match self {
            Cause::Library { .. } => {
                "add the library to the project's library table, or change the link to one that is there"
            }
            Cause::NoLibrary { .. } | Cause::NotInLibrary { .. } => {
                "change the link to what the library calls it now, or put it back in the library"
            }
            Cause::Outdated { .. } => "update the symbol from the library and review the changes",
        }
    }
}

/// What a pin is to the circuit: its name, its type, and whether it is a hidden supply pin, which KiCad joins to
/// the net of its name
type PinSense = (String, &'static str, bool);

/// The pins of a symbol by number and unit
fn pins(s: &SymbolDef) -> BTreeMap<(&str, u32), BTreeSet<PinSense>> {
    let mut out: BTreeMap<(&str, u32), BTreeSet<PinSense>> = BTreeMap::new();
    for p in &s.pins {
        // In a symbol of one unit, a pin common to all units is a pin of that one
        let unit = if s.units <= 1 { 1 } else { p.unit };
        let name = if p.name == "~" { "" } else { p.name.as_str() };
        out.entry((p.number.as_str(), unit)).or_default().insert((
            name.to_owned(),
            p.etype.name(),
            p.hidden && p.etype == EcadPinType::PowerIn,
        ));
    }
    out
}

/// `power_in VDD`, `passive without a name`, `hidden power_in VDD`
fn told(senses: &BTreeSet<PinSense>) -> String {
    let one = |(name, etype, hidden): &PinSense| {
        let hidden = if *hidden { "hidden " } else { "" };
        if name.is_empty() {
            format!("{hidden}{etype} without a name")
        } else {
            format!("{hidden}{etype} {name}")
        }
    };
    senses.iter().map(one).collect::<Vec<_>>().join(" and ")
}

/// Where the pins of the placed copy differ from the library's, in natural order of their numbers
fn changes(placed: &SymbolDef, library: &SymbolDef) -> Vec<PinChange> {
    let (ours, theirs) = (pins(placed), pins(library));
    let keys: BTreeSet<&(&str, u32)> = ours.keys().chain(theirs.keys()).collect();
    let mut out: Vec<PinChange> = keys
        .into_iter()
        .filter_map(|key| {
            let how = match (ours.get(key), theirs.get(key)) {
                (Some(a), Some(b)) if a != b => {
                    format!("pin {} is {}, in the library {}", key.0, told(a), told(b))
                }
                (Some(_), None) => format!("pin {} is not in the library", key.0),
                (None, Some(b)) => format!("pin {} ({}) is only in the library", key.0, told(b)),
                _ => return None,
            };
            Some(PinChange {
                number: key.0.to_owned(),
                how,
            })
        })
        .collect();
    out.sort_by(|a, b| natural_cmp(&a.number, &b.number));
    out
}

/// What is wrong with the links of the board's parts, and the parts it is wrong on
fn broken(cx: &Ctx, libraries: &dyn Libraries) -> BTreeMap<Cause, Vec<PartId>> {
    let b = cx.board();
    let mut parts: Vec<PartId> = cx.components().collect();
    parts.sort_by(|x, y| natural_cmp(&b.part(*x).designator, &b.part(*y).designator));
    let symbol_of = |p: PartId| Some(b.part(p).lib_id.as_str()).filter(|id| !id.is_empty());
    let footprint_of = |p: PartId| {
        b.part(p)
            .field("Footprint")
            .map(str::trim)
            .filter(|id| !id.is_empty())
    };
    let symbols = libraries.symbols(&parts.iter().filter_map(|p| symbol_of(*p)).collect());
    let footprints =
        libraries.missing_footprints(&parts.iter().filter_map(|p| footprint_of(*p)).collect());
    let mut found: BTreeMap<Cause, Vec<PartId>> = BTreeMap::new();
    for p in parts {
        if let Some(id) = symbol_of(p) {
            let cause = match symbols.get(id) {
                Some(Err(gap)) => Some(Cause::of(Kind::Symbol, id, gap)),
                Some(Ok(library)) => b
                    .part(p)
                    .symbol
                    .map(|s| &b.symbols[s.index()])
                    // A netlist lists the pins of a symbol, not its copy
                    .filter(|placed| placed.hash.is_some())
                    .map(|placed| changes(placed, library))
                    .filter(|pins| !pins.is_empty())
                    .map(|pins| Cause::Outdated {
                        id: id.to_owned(),
                        pins,
                    }),
                None => None,
            };
            if let Some(cause) = cause {
                found.entry(cause).or_default().push(p);
            }
        }
        if let Some((id, gap)) = footprint_of(p).and_then(|id| Some((id, footprints.get(id)?))) {
            let cause = Cause::of(Kind::Footprint, id, gap);
            found.entry(cause).or_default().push(p);
        }
    }
    found
}

/// The placed pins a finding's message names
fn named_pins(cx: &Ctx, cause: &Cause, parts: &[PartId]) -> Vec<PinId> {
    let Cause::Outdated { pins, .. } = cause else {
        return Vec::new();
    };
    let b = cx.board();
    let named: Vec<&str> = pins
        .iter()
        .take(NAMED_MAX)
        .map(|p| p.number.as_str())
        .collect();
    parts
        .iter()
        .flat_map(|p| b.part(*p).pins.iter().copied())
        .filter(|p| named.contains(&b.pin(*p).number.as_str()))
        .collect()
}

impl Check for Lib17 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each part whose symbol or footprint is not where its library id says, or whose placed symbol has other pins
    /// than the library's: number, name, electrical type, unit, and hidden supply pins. One finding per library,
    /// symbol or footprint to fix, over all its parts. What only changes the drawing is left alone.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(libraries) = cx.libraries() else {
            return Vec::new();
        };
        let b = cx.board();
        broken(cx, libraries)
            .into_iter()
            .map(|(cause, parts)| {
                let message = cause.message(&refs(cx, &parts));
                let (kind, link) = cause.link();
                let file = parts
                    .first()
                    .map(|p| b.sheet(b.part(*p).sheet).file.clone())
                    .unwrap_or_default();
                cx.finding(&META)
                    .related_pins(named_pins(cx, &cause, &parts))
                    .parts(parts)
                    // A part can have a broken symbol link and a broken footprint link
                    .key(format!("{kind} {link}"))
                    .input(kind, link)
                    .input("differs", cause.message(""))
                    .fact(kind, link, Provenance::Schematic { file })
                    .message(message)
                    .fix(cause.fix())
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Lib17));

#[cfg(test)]
mod tests {
    // U1, U2: a copy with a pin's old name and type. U3: the copy the library has (right). U4: a derived symbol with
    // its parent's pins (right). U5: a symbol its library no longer has. U6: a symbol library in no table. R1: a
    // footprint its library does not have. R2, R3: a footprint library in no table. R4: a footprint field without a
    // library. R5: no footprint chosen yet, which is not this check's matter (right).
    #[test]
    fn stale_links() {
        assert_eq!(
            crate::testing::fingerprints(&super::Lib17, "lib-17_stale_links"),
            [
                "LIB-17:part R1",
                "LIB-17:part R2|part R3",
                "LIB-17:part R4",
                "LIB-17:part U1|part U2",
                "LIB-17:part U5",
                "LIB-17:part U6"
            ]
        );
    }

    #[test]
    fn a_change_names_both_sides() {
        let report = crate::testing::report_with(
            &super::Lib17,
            "lib-17_stale_links",
            &crate::testing::with_project("lib-17_stale_links"),
        );
        let f = report
            .findings
            .iter()
            .find(|f| f.fingerprint_names() == "LIB-17:part U1|part U2")
            .unwrap();
        assert_eq!(
            f.message,
            "symbol Fixture:SENSOR3 of U1, U2 differs from its library: pin 3 is passive IO3, in the library \
             bidirectional IO3-BOOT"
        );
    }
}
