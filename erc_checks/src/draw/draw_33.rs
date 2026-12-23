//! `DRAW-33` Note laid out as a table in plain text: columns padded with spaces, or one coded row per line

use super::{is_directive, location, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::{Item, ItemKind as K, Scene};

pub struct Draw33;

const ROWS_MIN: Param = Param {
    name: "rows_min",
    default: 3.0,
    unit: "",
    doc: "fewest lines of a note that make a table",
    choices: &[],
};

const CELL_WORDS: Param = Param {
    name: "cell_words",
    default: 3.0,
    unit: "",
    doc: "most words after the number of a line for it to be a table cell, not a sentence of a numbered list",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-33",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Judgement,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[ROWS_MIN, CELL_WORDS],
};

/// Columns a tab moves on to
const TAB: usize = 4;

/// The fewest lines padded to one column: a single one is a slip of the space bar
const PADDED_MIN: usize = 2;

/// Where a line's words start, the first left out, and whether two spaces or more, or a tab, pad each to its place
fn starts(line: &str) -> Vec<(usize, bool)> {
    let (mut out, mut column, mut last) = (Vec::new(), 0, None);
    for c in line.chars() {
        match c {
            '\t' => column = (column / TAB + 1) * TAB,
            c if c.is_whitespace() => column += 1,
            _ => {
                if let Some(end) = last.filter(|end| *end < column) {
                    out.push((column, column - end >= 2));
                }
                column += 1;
                last = Some(column);
            }
        }
    }
    out
}

/// The most lines that share a column padded with spaces, one character of slack for a proportional font; 0 when
/// they are under half of the lines, as in prose that lines up by chance
fn padded_rows(lines: &[&str]) -> usize {
    let words: Vec<Vec<(usize, bool)>> = lines.iter().map(|l| starts(l)).collect();
    let rows = |at: usize, padded: bool| {
        let here = |(c, p): &(usize, bool)| (at..=at + 1).contains(c) && (*p || !padded);
        words.iter().filter(|w| w.iter().any(here)).count()
    };
    let columns = words.iter().flatten().filter(|(_, padded)| *padded);
    columns
        .flat_map(|(c, _)| [c.saturating_sub(1), *c])
        .filter(|c| rows(*c, true) >= PADDED_MIN)
        .map(|c| rows(c, false))
        .filter(|n| 2 * n >= lines.len())
        .max()
        .unwrap_or(0)
}

/// Whether a word is a number or a code: `7`, `01`, `1x`, `0x1F`, `3'b101`
fn is_code(word: &str) -> bool {
    let bits = |s: &str| !s.is_empty() && s.chars().all(|c| matches!(c, '0' | '1' | 'x' | 'X'));
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let hex = word.strip_prefix("0x");
    digits(word)
        || bits(word)
        || hex.is_some_and(|h| !h.is_empty() && h.chars().all(|c| c.is_ascii_hexdigit()))
        || word
            .split_once("'b")
            .is_some_and(|(width, value)| digits(width) && bits(value))
}

/// The number or code a line gives the meaning of (`1: CAN_L`, `* 01 = NO0`), with how many words the meaning has
fn coded(line: &str) -> Option<(&str, usize)> {
    let line = line.trim_start().trim_start_matches(['*', '-', '•']);
    let (code, meaning) = line.split_once([':', '='])?;
    let code = code.trim();
    let words = meaning.split_whitespace().count();
    (words > 0 && is_code(code)).then_some((code, words))
}

/// The longest run of lines that each give the meaning of one number or code, from the first to the last code; at
/// least half of them in at most `words` words
fn coded_rows<'t>(lines: &[&'t str], words: usize) -> Option<(usize, &'t str, &'t str)> {
    let rows: Vec<Option<(&str, usize)>> = lines.iter().map(|l| coded(l)).collect();
    let runs = rows.split(Option::is_none);
    let run: Vec<(&str, usize)> = runs
        .max_by_key(|r| r.len())?
        .iter()
        .flatten()
        .copied()
        .collect();
    let short = run.iter().filter(|(_, n)| *n <= words).count();
    let ((first, _), (last, _)) = (run.first()?, run.last()?);
    (2 * short >= run.len()).then_some((run.len(), *first, *last))
}

/// How a note is a table, in words; `None` for one that is not, and for simulator directives
fn table(text: &str, rows_min: usize, words: usize) -> Option<String> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.iter().any(|l| is_directive(l)) {
        return None;
    }
    let padded = padded_rows(&lines);
    if padded >= rows_min {
        return Some(format!("{padded} lines padded to one column"));
    }
    let (n, first, last) = coded_rows(&lines, words)?;
    (n >= rows_min).then(|| format!("{n} lines for the codes {first} to {last}"))
}

/// The notes of a sheet with their text: free texts and text boxes
fn notes<'s>(scene: &'s Scene) -> impl Iterator<Item = (&'s Item, &'s str)> {
    let g = scene.geometry;
    let of_kind = |kind: K| scene.items.iter().filter(move |i| i.kind == kind);
    let texts = g.texts.iter().map(|t| t.text.text.as_str());
    let boxes = g.text_boxes.iter().map(|b| b.text.text.as_str());
    of_kind(K::Text)
        .zip(texts)
        .chain(of_kind(K::TextBox).zip(boxes))
}

impl Check for Draw33 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet, the notes that are tables, together
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let rows_min = cx.param(&META, ROWS_MIN.name).max(1.0) as usize;
        let words = cx.param(&META, CELL_WORDS.name) as usize;
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let found: Vec<(&Item, String)> = notes(scene)
                .filter_map(|(item, text)| Some((item, table(text, rows_min, words)?)))
                .collect();
            if found.is_empty() {
                continue;
            }
            let sheet = sheet_subject(cx, scene);
            let mut f = cx.finding(&META).subject(sheet);
            for (item, _) in &found {
                f = f
                    .scene_item(sheet, item)
                    .location(location(scene, item, item.rect.min));
            }
            let list: Vec<String> = found
                .iter()
                .map(|(item, why)| format!("{} ({why})", item.name))
                .collect();
            out.push(
                f.message(format!("table typed as plain text: {}", list.join(", ")))
                    .fix("make it a table (Place > Table): its columns stay aligned in any font")
                    .candidate()
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Draw33));

#[cfg(test)]
mod tests {
    use super::*;

    fn is_table(text: &str) -> bool {
        table(text, 3, 3).is_some()
    }

    #[test]
    fn padded_columns() {
        assert!(is_table(
            "Variant:    Load R\n1ch\t         3k09\n2ch + bus   13k7\n1ch + bus   10k"
        ));
        assert!(is_table(
            "Mode    Pull   Rate\nIdle    10k    0\nRun     1k     1M"
        ));
        // One wide gap, and one word in a column by chance
        assert!(!is_table(
            "default: 0.69 V\n1.5 A:    1.04 V\nwindow: 1.50 V"
        ));
        assert!(!is_table(
            "First one.  Second one.\nThird, a longer line of text.\nFourth."
        ));
    }

    #[test]
    fn coded_lines() {
        assert!(is_table("Pins:\n1: RSVD\n2: CAN_L\n3: CAN_GND (optional)"));
        assert!(is_table("IN2 IN1\n* 00 = Off\n* 01 = NO0\n* 10 = NO1"));
        assert!(is_table("3'b111 = x1\n3'b110 = x2\n3'b101 = x4"));
        assert!(!is_table("0: off\n1: on"));
        assert!(!is_table("1. Fit R5\n2. Measure\n3. Remove R5"));
        assert!(!is_table(
            "1: Fit the jumper before use\n2: Wait for the green light\n3: Remove the jumper"
        ));
    }

    #[test]
    fn values_one_per_line_are_no_table() {
        assert!(!is_table(
            "Vin = 4.5 .. 40 V\nIout = 0.6 A\nf = 2 MHz\nGain = 50"
        ));
        assert!(!is_table(
            ".param VIN=5\n.param   A=1\n.param   B=2\n.param   C=3"
        ));
    }

    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&Draw33, "draw-33_typed_tables"),
            ["DRAW-33:item text \"Pinout:\"|item text box \"Mode    Pull    Rate\"|sheet /"]
        );
    }
}
