//! Writes the generated parts of the book's check pages, `docs/checks/<category>/<id>.md` and each category's
//! `index.md`, and the checks' part of the nav in `zensical.toml`. The pages themselves are written by hand; only
//! the text between their `<!-- berc:NAME -->` and `<!-- berc:NAME-end -->` lines comes from here. The pictures
//! of the test schematics in `docs/assets/schematics` come from `just netlists`. Every test schematic is run once
//! through the checks, as the spec test runs it, so each page shows what better_erc reports today. In the
//! catalogue, `docs/checks.md`, it writes each check's status on its index line and the status section's counts.
//!
//! Usage: `erc_book DOCS [--check]`. `--check` writes nothing and fails when a file would change.

mod page;
mod status;

use erc_cases::{Case, cases, sources};
use erc_checks::catalogue::{Catalogue, Entry, catalogue};
use erc_checks::{Finding, Report};
use status::Sources;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// The lines of `zensical.toml` between which the checks' nav is written
const NAV_START: &str = "    # berc:checks-nav";
const NAV_END: &str = "    # berc:checks-nav-end";

const USAGE: &str = "usage: erc_book DOCS [--check]";

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erc_book: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut docs = None;
    let mut check = false;
    for a in std::env::args().skip(1) {
        match a.as_str() {
            "--check" => check = true,
            _ if docs.is_none() && !a.starts_with('-') => docs = Some(PathBuf::from(a)),
            _ => return Err(USAGE.to_owned()),
        }
    }
    let docs = docs.ok_or(USAGE)?;
    let runs = run_cases()?;
    let pictures = docs.join("assets/schematics");
    let root = docs.parent().unwrap_or(Path::new("."));
    let cat = catalogue();
    let features = feature_files(&root.join("features"))?;
    let sources = Sources {
        registered: erc_checks::meta::registered()
            .iter()
            .map(|c| c.meta().id.to_owned())
            .collect(),
        tested: tested(&runs),
        partial: status::partial(features.iter().map(String::as_str), cat),
    };
    let mut files = BTreeMap::new();
    let path = docs.join("checks.md");
    let marked = status::mark_lines(&read(&path)?, &sources);
    let section = status::section(&Catalogue::parse(&marked), &sources);
    files.insert(path.clone(), fill(&path, &marked, "status", &section)?);
    for entry in &cat.entries {
        let path = docs
            .join("checks")
            .join(&entry.page)
            .join(format!("{}.md", entry.anchor));
        let text = read(&path)?;
        let shown = shown(&pictures, entry, &runs);
        let text = fill(&path, &text, "facts", &page::facts(entry, &sources))?;
        let text = fill(&path, &text, "generated", &page::generated(entry, &shown))?;
        files.insert(path, text);
    }
    for c in &cat.categories {
        let path = docs
            .join("checks")
            .join(c.id.to_lowercase())
            .join("index.md");
        let text = fill(&path, &read(&path)?, "checks", &page::index(c, &sources))?;
        files.insert(path, text);
    }
    let config = root.join("zensical.toml");
    files.insert(config.clone(), nav(&config)?);
    let changed: Vec<(&PathBuf, &String)> = files
        .iter()
        .filter(|(p, text)| std::fs::read_to_string(p).ok().as_ref() != Some(*text))
        .collect();
    if check {
        if !changed.is_empty() {
            let names: Vec<String> = changed
                .iter()
                .map(|(p, _)| p.display().to_string())
                .collect();
            return Err(format!(
                "the book's check pages are stale, `just book` writes them again:\n  {}",
                names.join("\n  ")
            ));
        }
        println!("{} check pages are current", cat.entries.len());
        return Ok(());
    }
    for (path, text) in &changed {
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    println!("{} of {} files written", changed.len(), files.len());
    Ok(())
}

/// The texts of the feature files, `<area>/<ID>-<slug>.md` in `folder`
fn feature_files(folder: &Path) -> Result<Vec<String>, String> {
    let entries = |dir: &Path| -> Result<Vec<PathBuf>, String> {
        let mut paths = std::fs::read_dir(dir)
            .and_then(|es| {
                es.map(|e| e.map(|e| e.path()))
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|e| format!("{}: {e}", dir.display()))?;
        paths.sort();
        Ok(paths)
    };
    let mut out = Vec::new();
    for area in entries(folder)?.iter().filter(|p| p.is_dir()) {
        for file in entries(area)? {
            if file.extension().is_some_and(|e| e == "md") {
                out.push(read(&file)?);
            }
        }
    }
    Ok(out)
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn fill(path: &Path, text: &str, name: &str, body: &str) -> Result<String, String> {
    page::fill(text, name, body).ok_or_else(|| {
        format!(
            "{}: no `<!-- berc:{name} ... -->` and `<!-- berc:{name}-end -->` lines",
            path.display()
        )
    })
}

/// Every test schematic with what all checks find on it
fn run_cases() -> Result<Vec<(Case, Report)>, String> {
    let all = cases(&sources()).map_err(|e| e.to_string())?;
    all.into_iter()
        .map(|c| {
            let report = c.run().map_err(|e| format!("{}: {e}", c.name))?;
            Ok((c, report))
        })
        .collect()
}

fn findings(report: &Report) -> impl Iterator<Item = &Finding> {
    report.findings.iter().chain(&report.candidates)
}

/// The checks a test schematic covers: the one it is named for, and those that fire on it
fn tested(runs: &[(Case, Report)]) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for (case, report) in runs {
        ids.insert(case.id());
        let draw = case.name.starts_with("draw-");
        ids.extend(
            findings(report)
                .filter(|f| draw || !f.check.starts_with("DRAW-"))
                .map(|f| f.check.clone()),
        );
    }
    ids
}

/// The test schematics a check fires on; DRAW findings count on the `draw-*` schematics only, as in the spec test
fn shown<'a>(pictures: &Path, entry: &Entry, runs: &'a [(Case, Report)]) -> Vec<page::Shown<'a>> {
    let id = entry.id.as_str();
    let mut shown = Vec::new();
    for (case, report) in runs {
        if id.starts_with("DRAW-") && !case.name.starts_with("draw-") {
            continue;
        }
        let hits: Vec<&Finding> = findings(report).filter(|f| f.check == id).collect();
        if hits.is_empty() {
            continue;
        }
        let own = case.id() == id;
        shown.push(page::Shown {
            case: &case.name,
            own,
            picture_mm: if own {
                picture_mm(&pictures.join(format!("{}.svg", case.name)))
            } else {
                None
            },
            findings: hits,
        });
    }
    shown
}

/// The `width="123.45mm"` of a cropped picture; `None` when there is no picture
fn picture_mm(path: &Path) -> Option<f64> {
    let svg = std::fs::read_to_string(path).ok()?;
    let start = svg.find(" width=\"")? + " width=\"".len();
    let end = start + svg[start..].find("mm\"")?;
    svg[start..end].parse().ok()
}

/// `zensical.toml` with the checks' nav between its markers: the catalogue, then each category's index with the
/// pages of its checks
fn nav(config: &Path) -> Result<String, String> {
    let text = read(config)?;
    let (Some(start), Some(end)) = (text.find(NAV_START), text.find(NAV_END)) else {
        return Err(format!(
            "{}: no `{NAV_START}` and `{NAV_END}` lines",
            config.display()
        ));
    };
    let cat = catalogue();
    let mut nav = format!(
        "{NAV_START} (written by `just book`, do not edit by hand)\n    {{ \"Checks\" = [\n        {{ \"Catalogue\" = \"checks.md\" }},\n"
    );
    for c in &cat.categories {
        let page = c.id.to_lowercase();
        writeln!(
            nav,
            "        {{ {:?} = [\n            \"checks/{page}/index.md\",",
            c.title
        )
        .unwrap();
        for e in cat.entries.iter().filter(|e| e.category == c.id) {
            writeln!(
                nav,
                "            {{ {:?} = \"checks/{page}/{}.md\" }},",
                format!("{} {}", e.id, e.title),
                e.anchor
            )
            .unwrap();
        }
        nav.push_str("        ] },\n");
    }
    nav.push_str("    ] },\n");
    Ok(format!("{}{nav}{}", &text[..start], &text[end..]))
}
