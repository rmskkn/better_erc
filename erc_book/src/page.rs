//! The generated parts of the check pages: each page `docs/checks/<category>/<id>.md` is written by hand, and
//! between its `<!-- berc:NAME -->` and `<!-- berc:NAME-end -->` lines this module writes the facts under the
//! title, the settings and test schematics at the end, and on a category's `index.md` the list of its checks.

use crate::status::{Sources, Status};
use erc_checks::catalogue::{Category, Entry, catalogue};
use erc_checks::ctx::shared_prefix;
use erc_checks::meta::{COLOUR, PATHS, Param, TEXT};
use erc_checks::{Finding, meta};
use std::collections::BTreeSet;
use std::fmt::Write;

/// A test schematic the check fires on: its name and the findings of this check there
pub struct Shown<'a> {
    pub case: &'a str,
    /// Whether the schematic is named for this check (`i2c-7_segments` for `I2C-7`); the others are only listed
    pub own: bool,
    /// The width of its pictures in `docs/assets/schematics`, millimetres of paper; `None` without pictures
    pub picture_mm: Option<f64>,
    pub findings: Vec<&'a Finding>,
}

/// The text between a page's `<!-- berc:NAME -->` and `<!-- berc:NAME-end -->` lines replaced by `body`;
/// `None` when the page lacks them
pub fn fill(page: &str, name: &str, body: &str) -> Option<String> {
    let open = format!("<!-- berc:{name} ");
    let close = format!("<!-- berc:{name}-end -->");
    let start = page.find(&open)?;
    let start = start + page[start..].find('\n')? + 1;
    let end = start + page[start..].find(&close)?;
    let body = if body.is_empty() {
        String::new()
    } else {
        format!("\n{}\n\n", body.trim_end())
    };
    Some(format!("{}{body}{}", &page[..start], &page[end..]))
}

/// What the catalogue says: severity, status, implementation, what an unfinished check lacks, and from the
/// check's code its data and overlaps
pub fn facts(entry: &Entry, sources: &Sources) -> String {
    let check = meta::check(&entry.id);
    let s = sources.status(&entry.id);
    let status = format!("{} {}", s.dot(), s.name());
    let depends = if entry.depends.is_empty() {
        String::new()
    } else {
        format!(", depends on {}", entry.depends)
    };
    let mut out = String::from("| Severity | Status | Implementation |\n|---|---|---|\n");
    writeln!(
        out,
        "| {} | {status} | {}{depends} |",
        entry.severity.name(),
        entry.tier.name()
    )
    .unwrap();
    if let Some(missing) = sources.missing(&entry.id) {
        let missing = missing.trim_end_matches('.');
        write!(out, "\n**Missing:** {missing}.\n").unwrap();
    }
    if let Some(c) = check {
        let m = c.meta();
        let needs: Vec<String> = m.needs.iter().map(|n| n.name()).collect();
        write!(out, "\n**Data it needs:** {}.", needs.join(", ")).unwrap();
        if !m.overlaps.is_empty() {
            let folds: Vec<String> = m
                .overlaps
                .iter()
                .map(|o| format!("[`{o}`]({})", link(&entry.page, o)))
                .collect();
            write!(out, " **Folds in:** {}.", folds.join(", ")).unwrap();
        }
        out.push('\n');
    }
    out
}

/// The link from a page of `from_page`'s category to the page of check `id`
fn link(from_page: &str, id: &str) -> String {
    let category = id.split('-').next().unwrap_or(id).to_lowercase();
    if category == from_page {
        format!("{}.md", id.to_lowercase())
    } else {
        format!("../{category}/{}.md", id.to_lowercase())
    }
}

/// The settings and test schematics at the end of a check's page
pub fn generated(entry: &Entry, shown: &[Shown]) -> String {
    let mut out = String::new();
    if let Some(check) = meta::check(&entry.id) {
        settings(&mut out, &entry.id, check.meta().params);
    }
    schematics(&mut out, &entry.id, shown);
    out
}

/// The check's thresholds, as `--set` and the project file name them
fn settings(out: &mut String, id: &str, params: &[Param]) {
    if params.is_empty() {
        return;
    }
    out.push_str("## Settings\n\n");
    write!(
        out,
        "Set them in the project file under `[checks.\"{id}\"]`, or for one run with `--set {id}.NAME=VALUE`."
    )
    .unwrap();
    let shared: BTreeSet<&str> = params
        .iter()
        .filter_map(|p| shared_prefix(p.name))
        .collect();
    for prefix in shared {
        write!(
            out,
            " A name that starts with `{prefix}` is shared by several checks and is set under that name alone."
        )
        .unwrap();
    }
    out.push_str("\n\n| Setting | Default | Meaning |\n|---|---|---|\n");
    for p in params {
        let name = if shared_prefix(p.name).is_some() {
            p.name.to_owned()
        } else {
            format!("{id}.{}", p.name)
        };
        writeln!(out, "| `{name}` | {} | {} |", default(p), p.doc).unwrap();
    }
    out.push('\n');
}

/// A setting's default as a reader writes it
fn default(p: &Param) -> String {
    if !p.choices.is_empty() {
        // A word setting holds the index of its word
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a word setting's default is a small whole index"
        )]
        let i = p.default as usize;
        return p
            .choices
            .get(i)
            .map_or_else(|| p.default.to_string(), |w| format!("`{w}`"));
    }
    match p.unit {
        PATHS | TEXT | COLOUR => "unset".to_owned(),
        "" => p.default.to_string(),
        unit => format!("{} {unit}", p.default),
    }
}

/// Each test schematic named for the check with its picture (light and dark) and the findings as `berc check`
/// prints them, then the names of the others it fires on
fn schematics(out: &mut String, id: &str, shown: &[Shown]) {
    let (own, others): (Vec<&Shown>, Vec<&Shown>) = shown.iter().partition(|s| s.own);
    if !own.is_empty() {
        out.push_str("## Test schematics\n\n");
        writeln!(
            out,
            "Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only {id}` reports on it.\n"
        )
        .unwrap();
    }
    for s in own {
        writeln!(out, "### `{}`\n", s.case).unwrap();
        if let Some(mm) = s.picture_mm {
            let c = s.case;
            let w = picture_width_px(mm);
            writeln!(
                out,
                "<div class=\"berc-sheet\" markdown>\n![The test schematic {c}](../../assets/schematics/{c}.svg#only-light){{ width=\"{w}\" }}\n![The test schematic {c}](../../assets/schematics/{c}-dark.svg#only-dark){{ width=\"{w}\" }}\n</div>\n"
            )
            .unwrap();
        }
        out.push_str("```text\n");
        for f in &s.findings {
            out.push_str(&f.to_text());
        }
        out.push_str("```\n\n");
    }
    if !others.is_empty() {
        let names: Vec<String> = others.iter().map(|s| format!("`{}`", s.case)).collect();
        writeln!(
            out,
            "{id} also fires on the test schematics of other checks: {}.\n",
            names.join(", ")
        )
        .unwrap();
    }
}

/// Screen pixels per millimetre of paper: KiCad's usual 1.27 mm text comes out about 10 px high. A wide picture
/// still shrinks to the page's width.
const PICTURE_PX_PER_MM: f64 = 8.0;

/// A picture's width on the page, so every schematic shows at the same scale
fn picture_width_px(mm: f64) -> u32 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a picture is a few hundred millimetres wide"
    )]
    let px = (mm * PICTURE_PX_PER_MM).round() as u32;
    px
}

/// A category's checks, linked, with severity and status
pub fn index(category: &Category, sources: &Sources) -> String {
    let mut out = String::from("| Check | Severity | Status |\n|---|---|---|\n");
    for e in catalogue()
        .entries
        .iter()
        .filter(|e| e.category == category.id)
    {
        let s: Status = sources.status(&e.id);
        let status = format!("{} {}", s.dot(), s.name());
        writeln!(
            out,
            "| [`{}` {}]({}.md) | {} | {status} |",
            e.id,
            e.title.replace('|', "\\|"),
            e.anchor,
            e.severity.name()
        )
        .unwrap();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_between_the_markers() {
        let page = "# T\n\n<!-- berc:facts (written by `just book`) -->\nold\n<!-- berc:facts-end -->\n\nText\n";
        assert_eq!(
            fill(page, "facts", "new").unwrap(),
            "# T\n\n<!-- berc:facts (written by `just book`) -->\n\nnew\n\n<!-- berc:facts-end -->\n\nText\n"
        );
        assert_eq!(
            fill(page, "facts", "").unwrap(),
            "# T\n\n<!-- berc:facts (written by `just book`) -->\n<!-- berc:facts-end -->\n\nText\n"
        );
        assert!(fill(page, "generated", "x").is_none());
    }

    #[test]
    fn links_across_categories() {
        assert_eq!(link("i2c", "I2C-3"), "i2c-3.md");
        assert_eq!(link("i2c", "RAIL-1"), "../rail/rail-1.md");
    }
}
