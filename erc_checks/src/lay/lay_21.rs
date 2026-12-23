//! `LAY-21` Silk without revision, date code or a blank for serial and assembly revision

use super::NM_PER_MM;
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_model::layout::{BoardText, Footprint, Geom, Layout, Shape};
use erc_model::{Board, Provenance, Subject};
use std::collections::BTreeMap;

pub struct Lay21;

static META: CheckMeta = CheckMeta {
    id: "LAY-21",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Layout],
    overlaps: &[],
    params: &[
        Param {
            name: "serial",
            default: 0.0,
            unit: "",
            doc: "whether a board needs a place for a serial number and its assembly revision",
            choices: &["optional", "required"],
        },
        Param {
            name: "blank",
            default: 40.0,
            unit: "mm²",
            doc: "area from which a rectangle on the silk is a blank to write on",
            choices: &[],
        },
    ],
};

/// The layers a person can read on the made board: silk, bare copper, openings in the mask
const READABLE: [&str; 3] = ["SilkS", "Cu", "Mask"];

/// KiCad's text variables that print no revision and no date
const SAYS_NOTHING: [&str; 9] = [
    "REFERENCE",
    "VALUE",
    "LAYER",
    "NET_NAME",
    "SHORT_NET_NAME",
    "NET_CLASS",
    "PIN_NAME",
    "FOOTPRINT_NAME",
    "FOOTPRINT_LIBRARY",
];

const MONTHS: [&str; 12] = [
    "JANUARY",
    "FEBRUARY",
    "MARCH",
    "APRIL",
    "MAY",
    "JUNE",
    "JULY",
    "AUGUST",
    "SEPTEMBER",
    "OCTOBER",
    "NOVEMBER",
    "DECEMBER",
];

/// What the texts of a board say about it
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Marks {
    revision: bool,
    date: bool,
    serial: bool,
}

impl Marks {
    fn and(self, other: Marks) -> Marks {
        Marks {
            revision: self.revision || other.revision,
            date: self.date || other.date,
            serial: self.serial || other.serial,
        }
    }
}

fn readable(layer: &str) -> bool {
    layer
        .split_once('.')
        .is_some_and(|(_, kind)| READABLE.contains(&kind))
}

/// `text` with the variables `values` knows replaced, and the names of the others
fn expand(text: &str, values: &BTreeMap<&str, &str>) -> (String, Vec<String>) {
    let (mut out, mut unknown) = (String::new(), Vec::new());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("${") {
        out.push_str(before);
        let Some((name, tail)) = after.split_once('}') else {
            rest = after;
            break;
        };
        match values.get(name) {
            Some(value) => out.push_str(value),
            None => unknown.push(name.to_uppercase()),
        }
        rest = tail;
    }
    out.push_str(rest);
    (out, unknown)
}

/// What a text variable without a known value may print: its name says so, else it could be anything
fn variable_marks(name: &str) -> Marks {
    let name = name.split(['(', ':']).next().unwrap_or(name);
    if SAYS_NOTHING.contains(&name) {
        return Marks::default();
    }
    let (revision, date) = (name.contains("REV"), name.contains("DATE"));
    let serial = name.contains("SERIAL");
    if revision || date || serial {
        Marks {
            revision,
            date,
            serial,
        }
    } else {
        Marks {
            revision: true,
            date: true,
            serial: false,
        }
    }
}

fn all_digits(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
}

/// Whether a word, in capitals, is a revision: `REV`, `REVB`, `VERSION`, `V1` of `V1.2`, or a board number with
/// its letter (`XY310C`). A `V` after the digits is a voltage (`VIN24V`).
fn revision_word(word: &str) -> bool {
    if matches!(word, "REVISION" | "VERSION" | "VER") {
        return true;
    }
    if let Some(rest) = word.strip_prefix("REV") {
        return rest.len() <= 3;
    }
    if word.strip_prefix('V').is_some_and(all_digits) {
        return true;
    }
    let number = word.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let digits = number.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    number.len() < word.len()
        && digits.len() >= 2
        && all_digits(digits)
        && number.len() == digits.len() + 1
        && !number.ends_with('V')
}

/// The runs of letters and of digits in a text: `07Nov24` is `07`, `Nov`, `24`
fn runs(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut last = None;
    for c in text.chars() {
        let kind = (c.is_ascii_alphabetic(), c.is_ascii_digit());
        if kind != (false, false) {
            match out.last_mut() {
                Some(run) if last == Some(kind) => run.push(c),
                _ => out.push(c.to_string()),
            }
        }
        last = Some(kind);
    }
    out
}

/// Whether a run of letters, in capitals, is a month or its first three letters
fn month(run: &str) -> bool {
    MONTHS.iter().any(|m| *m == run || m[..3] == *run)
}

/// Whether a text without spaces is a date in digits: `2026-05-12`, `12.05.26`, `05/26`. A part has the digits of a
/// day, a month or a year, so `10/100/1000` is none.
fn digit_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split(['.', '/', '-']).collect();
    match parts.as_slice() {
        [a, b, c] => {
            [a, b, c]
                .iter()
                .all(|p| all_digits(p) && matches!(p.len(), 1 | 2 | 4))
                && a.len() + b.len() + c.len() >= 4
        }
        [a, b] => {
            text.contains('/')
                && [a, b]
                    .iter()
                    .all(|p| all_digits(p) && matches!(p.len(), 2 | 4))
        }
        [year] => matches!(year.len(), 4 | 8) && all_digits(year) && year.starts_with("20"),
        _ => false,
    }
}

/// What a text says, `revision` being the one in the schematic's title block. A revision of one letter or digit
/// counts after another word (`Widget B`).
fn text_marks(text: &str, revision: Option<&str>) -> Marks {
    let text = text.to_uppercase();
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let runs = runs(&text);
    let dated = runs.windows(2).any(|pair| {
        (month(&pair[0]) && all_digits(&pair[1])) || (all_digits(&pair[0]) && month(&pair[1]))
    });
    let stated = revision
        .map(str::to_uppercase)
        .is_some_and(|r| match words.as_slice() {
            [.., before, last] if r.len() == 1 => before.len() > 1 && *last == r,
            _ => r.len() > 1 && text.contains(&r),
        });
    Marks {
        revision: stated || words.iter().any(|w| revision_word(w)),
        date: dated
            || words
                .iter()
                .any(|w| matches!(*w, "DATE" | "WEEK" | "YYWW" | "WWYY"))
            || text.split_whitespace().any(digit_date),
        serial: text.contains("S/N") || words.iter().any(|w| matches!(*w, "SN" | "SER" | "SERIAL")),
    }
}

/// The marks of the board's own texts and rectangles a person can read. A designator says nothing.
fn board_marks(b: &Board, layout: &Layout, blank: f64) -> Marks {
    let mut values: BTreeMap<&str, &str> = b
        .settings
        .text_vars
        .iter()
        .filter_map(|v| Some((v.key.as_str(), v.value.get()?.as_str())))
        .collect();
    values.extend(
        layout
            .setup
            .iter()
            .filter_map(|(k, v)| Some((k.strip_prefix("property.")?, v.as_str()))),
    );
    let revision = b
        .sheets
        .first()
        .and_then(|s| s.rev.as_deref())
        .map(str::trim)
        .filter(|r| !r.is_empty());
    let read = |text: &BoardText, f: Option<&Footprint>| {
        if text.hidden || !readable(&text.layer) || f.is_some_and(|f| text.text == f.reference) {
            return Marks::default();
        }
        let (shown, unknown) = expand(&text.text, &values);
        unknown
            .iter()
            .map(|name| variable_marks(name))
            .fold(text_marks(&shown, revision), Marks::and)
    };
    let boxed = |s: &Shape| {
        let Geom::Rect(a, b) = &s.geom else {
            return false;
        };
        let (w, h) = ((a.x - b.x).abs() as f64, (a.y - b.y).abs() as f64);
        s.layer.ends_with(".SilkS") && w * h / NM_PER_MM.powi(2) >= blank
    };
    // A footprint without pads is a label; the texts of a part name the part (`BC847B`), not the board
    let labels: Vec<&Footprint> = layout
        .footprints
        .iter()
        .filter(|f| f.pads.is_empty())
        .collect();
    let drawn = Marks {
        serial: layout
            .graphics
            .iter()
            .chain(labels.iter().flat_map(|f| &f.graphics))
            .any(boxed),
        ..Marks::default()
    };
    let own = layout.texts.iter().map(|t| read(t, None));
    let placed = labels
        .iter()
        .flat_map(|f| f.texts.iter().map(move |t| (t, *f)))
        .map(|(t, f)| read(t, Some(f)));
    own.chain(placed).fold(drawn, Marks::and)
}

impl Check for Lay21 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A board with an outline and parts whose silk, copper and mask texts give no revision or no date, and, where
    /// the project requires a serial number, no field or blank for it. A text variable without a known value may
    /// hold any of them, so it counts as the revision and the date.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref() else {
            return Vec::new();
        };
        let started =
            layout.outline().next().is_some() && layout.footprints.iter().any(|f| f.part.is_some());
        if !started {
            return Vec::new();
        }
        let marks = board_marks(b, layout, cx.param(&META, "blank"));
        let serial = cx.choice(&META, "serial");
        let mut missing = Vec::new();
        if !marks.revision {
            missing.push("no revision");
        }
        if !marks.date {
            missing.push("no date code");
        }
        if serial == "required" && !marks.serial {
            missing.push("no place for a serial number");
        }
        if missing.is_empty() {
            return Vec::new();
        }
        vec![
            cx.finding(&META)
                .subject(Subject::Board(cx.board_id))
                .message(format!(
                    "the board's texts on silk, copper and mask have {}",
                    and_list(&missing)
                ))
                .fact(
                    "missing",
                    and_list(&missing),
                    Provenance::Board {
                        file: layout.file.clone(),
                    },
                )
                .fact("serial", serial, cx.param_source(&META, "serial"))
                .fix(
                    "print the board's name and revision from text variables (${REVISION}, ${ISSUE_DATE}), a date \
                     code, and a blank rectangle for the serial number and assembly revision",
                )
                .build(),
        ]
    }
}

inventory::submit!(Registered(&Lay21));

#[cfg(test)]
mod tests {
    use super::{Marks, expand, text_marks, variable_marks};
    use crate::testing::{fingerprints, fingerprints_with, with_project};
    use std::collections::BTreeMap;

    fn marks(revision: bool, date: bool, serial: bool) -> Marks {
        Marks {
            revision,
            date,
            serial,
        }
    }

    // The board's name on the silk; its revision and date on the fab layer and in a hidden text only.
    #[test]
    fn a_board_with_only_its_name() {
        let found = fingerprints(&super::Lay21, "lay-21_no_revision");
        assert_eq!(found, ["LAY-21:board lay-21_no_revision"], "{found:?}");
    }

    // The revision as a text variable on the silk, the date in the mask; an empty rectangle for the serial number.
    #[test]
    fn a_board_with_all_marks() {
        const SCHEMATIC: &str = "lay-21_revision_shown";
        let mut opts = with_project(SCHEMATIC);
        opts.config.set_text("LAY-21.serial", "required").unwrap();
        let found = fingerprints_with(&super::Lay21, SCHEMATIC, &opts);
        assert!(found.is_empty(), "{found:?}");
        opts.config.set_text("LAY-21.blank", "500").unwrap();
        let found = fingerprints_with(&super::Lay21, SCHEMATIC, &opts);
        assert_eq!(found, ["LAY-21:board lay-21_revision_shown"], "{found:?}");
    }

    #[test]
    fn what_texts_say() {
        for text in [
            "Rev B",
            "REV1.2",
            "Widget v2",
            "XY310C",
            "XY210C_4",
            "ver. 3",
        ] {
            assert_eq!(text_marks(text, None), marks(true, false, false), "{text}");
        }
        for text in [
            "Aug 2026",
            "07Nov24",
            "2026-05-12",
            "12.05.26",
            "05/26",
            "(c) 2026",
        ] {
            assert_eq!(text_marks(text, None), marks(false, true, false), "{text}");
        }
        for text in ["SN", "S/N:", "Serial"] {
            assert_eq!(text_marks(text, None), marks(false, false, true), "{text}");
        }
        for text in [
            "+3V3",
            "GND",
            "CR2032",
            "1 2 3",
            "A11",
            "IO0A",
            "Reverse",
            "+1.8 V",
            "VIN24V",
            "10/100",
            "10/100/1000",
        ] {
            assert_eq!(text_marks(text, None), Marks::default(), "{text}");
        }
        assert!(text_marks("Widget B", Some("B")).revision);
        assert!(!text_marks("B", Some("B")).revision);
    }

    #[test]
    fn variables() {
        let values = BTreeMap::from([("BOARD", "XY310C")]);
        let (text, unknown) = expand("${BOARD} ${REVISION}", &values);
        assert_eq!(
            (text.as_str(), unknown),
            ("XY310C ", vec!["REVISION".to_owned()])
        );
        assert_eq!(variable_marks("REVISION"), marks(true, false, false));
        assert_eq!(variable_marks("ISSUE_DATE"), marks(false, true, false));
        assert_eq!(variable_marks("NET_NAME(1)"), Marks::default());
        assert_eq!(variable_marks("TITLE"), marks(true, true, false));
    }
}
