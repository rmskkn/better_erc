//! `LIB-21` Symbol or its footprint in a library outside the project's allowed set

use crate::meta::*;
use crate::text::first_of;
use crate::{Ctx, Finding};
use erc_model::{PartId, Provenance, View, natural_cmp};
use std::collections::BTreeMap;

pub struct Lib21;

/// The setting with the allowed libraries
const ALLOWED: &str = "libraries.allowed";

static META: CheckMeta = CheckMeta {
    id: "LIB-21",
    category: "LIB",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Project(ALLOWED)],
    overlaps: &[],
    params: &[Param {
        name: ALLOWED,
        default: 0.0,
        unit: TEXT,
        doc: "the libraries that symbols and footprints may come from, by nickname, separated by commas; a `*` at the end stands for any ending",
        choices: &[],
    }],
};

/// Designators written out in a message; the finding carries every part
const NAMES_MAX: usize = 8;

/// What a part takes from a library
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Item {
    Symbol,
    Footprint,
}

impl Item {
    fn name(self) -> &'static str {
        match self {
            Item::Symbol => "symbol",
            Item::Footprint => "footprint",
        }
    }
}

/// The parts that take an item from one library, each with the source of its library name
type Users = Vec<(PartId, Provenance)>;

/// The nickname in `Lib:Name`; `None` for a name without a library and for one a text variable is part of
fn nickname(id: &str) -> Option<&str> {
    let (library, _) = id.trim().split_once(':')?;
    (!library.is_empty() && !library.contains("${")).then_some(library)
}

/// Whether a nickname is one of the patterns: the same name, or its start for a pattern that ends in `*`
fn allowed(library: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|p| match p.strip_suffix('*') {
        Some(start) => library.starts_with(start),
        None => library == *p,
    })
}

/// The libraries outside `patterns` that the parts of the board take their symbols and footprints from
fn outside<'a>(cx: &Ctx<'a>, patterns: &[&str]) -> BTreeMap<(Item, &'a str), Users> {
    let b = cx.board();
    let mut out: BTreeMap<(Item, &'a str), Users> = BTreeMap::new();
    for part in cx.components() {
        let p = b.part(part);
        let drawn = Provenance::Schematic {
            file: b.sheet(p.sheet).file.clone(),
        };
        let symbol = nickname(&p.lib_id).map(|library| (Item::Symbol, library, drawn));
        let footprint = View::base(b)
            .field_fact(part, "Footprint")
            .and_then(|f| Some((Item::Footprint, nickname(&f.value)?, f.source.clone())));
        for (item, library, source) in symbol.into_iter().chain(footprint) {
            if !allowed(library, patterns) {
                out.entry((item, library)).or_default().push((part, source));
            }
        }
    }
    out
}

impl Check for Lib21 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each library that is not one of `libraries.allowed` and that parts take their symbol from, or their
    /// `Footprint` field names: one finding per library, over all its parts
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let setting = cx.config().text(ALLOWED).unwrap_or_default();
        let patterns: Vec<&str> = setting
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .collect();
        if patterns.is_empty() {
            return Vec::new();
        }
        outside(cx, &patterns)
            .into_iter()
            .map(|((item, library), users)| {
                let item = item.name();
                let mut names: Vec<&str> = users
                    .iter()
                    .map(|(p, _)| b.part(*p).designator.as_str())
                    .collect();
                names.sort_by(|x, y| natural_cmp(x, y));
                let start = cx
                    .finding(&META)
                    .parts(users.iter().map(|(p, _)| *p))
                    // The symbols and the footprints of the same parts can both be outside
                    .key(format!("{item} {library}"))
                    .message(format!(
                        "{}: {item} from the library {library}, which is not one of the project's ({})",
                        first_of(&names, NAMES_MAX),
                        patterns.join(", ")
                    ));
                users
                    .iter()
                    .take(NAMES_MAX)
                    .fold(start, |f, (p, source)| {
                        f.fact(
                            format!("{} {item} library", b.part(*p).designator),
                            library,
                            source.clone(),
                        )
                    })
                    .fact(
                        ALLOWED,
                        setting,
                        Provenance::ProjectFile {
                            file: cx.config().file.clone().unwrap_or_default(),
                            key: ALLOWED.to_owned(),
                        },
                    )
                    .input(format!("{item} library"), library)
                    .fix(format!(
                        "take the {item} from one of the allowed libraries, or add {library} to `{ALLOWED}`"
                    ))
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Lib21));

#[cfg(test)]
mod tests {
    use super::{allowed, nickname};

    // R1, R2: symbol and footprint from stock libraries. R3: only the footprint. J1: only the symbol. R4 and J2:
    // both from allowed ones (right). R5: an allowed symbol, a footprint without a library (right).
    #[test]
    fn libraries_outside_the_set() {
        assert_eq!(
            crate::testing::fingerprints(&super::Lib21, "lib-21_other_libraries"),
            [
                "LIB-21:part J1",
                "LIB-21:part R1|part R2",
                "LIB-21:part R1|part R2|part R3",
            ]
        );
    }

    #[test]
    fn not_run_without_the_setting() {
        let report = crate::testing::report_with(
            &super::Lib21,
            "lib-21_other_libraries",
            &crate::RunOptions::default(),
        );
        assert!(report.findings.is_empty());
        let not_run = report
            .checks
            .iter()
            .any(|c| c.id == "LIB-21" && matches!(c.status, crate::Status::NotRun(_)));
        assert!(not_run);
    }

    #[test]
    fn names_and_patterns() {
        assert_eq!(nickname("Device:R"), Some("Device"));
        assert_eq!(nickname("R_0603"), None);
        assert_eq!(nickname("${LIB}:R"), None);
        let patterns = ["Own_*", "power"];
        for library in ["Own_Device", "Own_", "power"] {
            assert!(allowed(library, &patterns), "{library}");
        }
        for library in ["Device", "power_extra", "own_Device"] {
            assert!(!allowed(library, &patterns), "{library}");
        }
    }
}
