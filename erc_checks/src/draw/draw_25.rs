//! `DRAW-25` Hierarchical sheet without a meaningful name, or two sheets with the same one

use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_model::{SheetId, Subject};
use std::collections::{BTreeMap, BTreeSet};

pub struct Draw25;

static META: CheckMeta = CheckMeta {
    id: "DRAW-25",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[],
};

/// Words that name any sheet: a name of nothing else says nothing
const GENERIC: &[&str] = &[
    "copy",
    "hierarchical",
    "kicad",
    "new",
    "page",
    "sch",
    "schematic",
    "sheet",
    "subsheet",
    "unnamed",
    "untitled",
];

/// Whether a sheet name says nothing about the sheet: no letter in it, or only generic words with a number or a
/// letter (`Sheet1`, `Untitled Sheet`, `Page B`), or the default of old KiCad versions (`Sheet5A3F21C4`)
fn meaningless(name: &str) -> bool {
    let name = name.trim().to_lowercase();
    if !name.chars().any(char::is_alphabetic) {
        return true;
    }
    let stamped = name.strip_prefix("sheet").is_some_and(|rest| {
        rest.len() == 8
            && rest.bytes().all(|b| b.is_ascii_hexdigit())
            && rest.bytes().any(|b| b.is_ascii_digit())
    });
    let words: Vec<&str> = name
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| !w.is_empty())
        .collect();
    let generic = |w: &&str| GENERIC.contains(w);
    stamped
        || (words.iter().any(generic) && words.iter().all(|w| generic(w) || w.chars().count() == 1))
}

impl Check for Draw25 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The name of each sheet symbol, once per drawing it is in: one that says nothing, then names that sheets of
    /// different files share, case ignored. One sheet file placed several times is one drawing and may repeat a name.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let subject = |id: SheetId| Subject::Sheet(cx.board_id, id);
        let mut out = Vec::new();
        let mut seen: BTreeSet<(&str, &str, &str)> = BTreeSet::new();
        let mut named: BTreeMap<String, Vec<SheetId>> = BTreeMap::new();
        for (i, sheet) in b.sheets.iter().enumerate() {
            let Some(parent) = sheet.parent else {
                continue;
            };
            let drawn_in = b.sheet(parent).file.as_str();
            if !seen.insert((drawn_in, sheet.name.as_str(), sheet.file.as_str())) {
                continue;
            }
            let id = SheetId::from_index(i);
            if meaningless(&sheet.name) {
                out.push(
                    cx.finding(&META)
                        .subject(subject(id))
                        .message(format!(
                            "the sheet name \"{}\" does not say what is on the sheet",
                            sheet.name
                        ))
                        .fix("name the sheet after the function it holds")
                        .build(),
                );
            } else {
                let key = sheet.name.trim().to_lowercase();
                named.entry(key).or_default().push(id);
            }
        }
        for ids in named.values() {
            let files: BTreeSet<&str> = ids.iter().map(|id| b.sheet(*id).file.as_str()).collect();
            if files.len() < 2 {
                continue;
            }
            let paths: Vec<String> = ids.iter().map(|id| b.sheet_path(*id)).collect();
            let finding = ids
                .iter()
                .fold(cx.finding(&META), |f, id| f.subject(subject(*id)));
            out.push(
                finding
                    .message(format!(
                        "the sheets {} have the same name and are different drawings",
                        and_list(&paths)
                    ))
                    .fix("give each sheet a name of its own, such as the block it serves")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Draw25));

#[cfg(test)]
mod tests {
    use super::meaningless;

    #[test]
    fn names_that_say_nothing() {
        for n in [
            "",
            "1",
            "2.1",
            "Sheet1",
            "sheet_2",
            "Sheet5A3F21C4",
            "Untitled Sheet",
            "untitled.kicad_sch",
            "Page B",
            "New sheet",
        ] {
            assert!(meaningless(n), "{n}");
        }
        for n in [
            "MCU",
            "Power",
            "A",
            "Ch1",
            "Sheet metal",
            "Title page",
            "Copy protection",
            "USB 2",
            "µC",
        ] {
            assert!(!meaningless(n), "{n}");
        }
    }

    #[test]
    fn sheet_names() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw25, "draw-25_sheet_names"),
            [
                "DRAW-25:sheet /Analog/Supply/|sheet /Digital/Supply/",
                "DRAW-25:sheet /Sheet1/",
                "DRAW-25:sheet /Untitled Sheet/",
            ]
        );
    }
}
