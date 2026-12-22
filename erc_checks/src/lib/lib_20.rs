//! `LIB-20` Board places a footprint other than the one its symbol's `Footprint` field names

use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::{Board, PartId, Provenance, View};
use std::collections::BTreeSet;

pub struct Lib20;

static META: CheckMeta = CheckMeta {
    id: "LIB-20",
    category: "LIB",
    severity: Severity::Info,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Layout],
    overlaps: &[],
    params: &[],
};

/// The library and the name of a `Lib:Name`; `None` for a bare name
fn split(id: &str) -> Option<(&str, &str)> {
    id.split_once(':')
        .filter(|(library, name)| !library.is_empty() && !name.is_empty())
}

/// Whether the board's `placed` footprint is the one `named` by the symbol; a field without a library is compared
/// by the footprint's name alone
fn same(placed: &str, name: &str, named: &str) -> bool {
    if split(named).is_some() {
        placed == named
    } else {
        name == named
    }
}

/// The footprint the symbol of `part` names and where: the placed symbol's field, else the one of the schematic's
/// copy of the library symbol
fn named(b: &Board, part: PartId) -> Option<(&str, Provenance)> {
    let own = View::base(b)
        .field_fact(part, "Footprint")
        .map(|f| (f.value.trim(), f.source.clone()))
        .filter(|(text, _)| !text.is_empty());
    own.or_else(|| {
        let p = b.part(part);
        let def = &b.symbols[p.symbol?.index()];
        let (_, text) = def.fields.iter().find(|(name, _)| name == "Footprint")?;
        let file = b.sheet(p.sheet).file.clone();
        Some((text.trim(), Provenance::Schematic { file })).filter(|(text, _)| !text.is_empty())
    })
}

impl Check for Lib20 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each board footprint with a library whose part's symbol names another one. A name with a text variable is
    /// not resolved and left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref() else {
            return Vec::new();
        };
        let components: BTreeSet<PartId> = cx.components().collect();
        let mut seen: BTreeSet<PartId> = BTreeSet::new();
        let mut out = Vec::new();
        for f in &layout.footprints {
            let Some(part) = f.part.filter(|p| components.contains(p)) else {
                continue;
            };
            let placed = f.lib_id.trim();
            let Some((_, name)) = split(placed) else {
                continue;
            };
            let Some((field, source)) = named(b, part) else {
                continue;
            };
            if field.contains("${") || same(placed, name, field) || !seen.insert(part) {
                continue;
            }
            out.push(
                cx.finding(&META)
                    .part(part)
                    .message(format!(
                        "{}: the board places {placed}, its symbol names {field}",
                        b.part(part).designator
                    ))
                    .fact(
                        "placed footprint",
                        placed,
                        Provenance::Board {
                            file: layout.file.clone(),
                        },
                    )
                    .fact("Footprint field", field, source)
                    .input("placed", placed)
                    .input("Footprint", field)
                    .fix(
                        "set the symbol's Footprint field to what the board places, or update the board from the \
                         schematic",
                    )
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Lib20));

#[cfg(test)]
mod tests {
    // J1: the same footprint (right). J2: another library on the board. J3: placed without a library (right). J4:
    // an empty field on the placed symbol, another footprint in the library symbol's. J5: a field without a
    // library, the same name (right).
    #[test]
    fn overridden_footprints() {
        assert_eq!(
            crate::testing::fingerprints(&super::Lib20, "lib-20_board_footprint"),
            ["LIB-20:part J2", "LIB-20:part J4"]
        );
    }
}
