//! The test schematics are the spec: every `test_schematics/sources/<id>_<slug>.kicad_sch` has a sidecar
//! `<id>_<slug>.expect.toml` listing the findings the engine must report on it (check, subjects, confidence, the
//! checks it folds in), compared exactly in both directions, and, written by hand where a page says so, checks
//! that must not run on it with the need they lack, compared as a subset (other checks not running is fine, so a
//! new check does not rewrite every sidecar). This test imports each schematic, runs every registered check, and
//! compares; a schematic without expectations, expectations without a schematic, or a registered check that no
//! expectation shows firing fails it. `BLESS=1` rewrites the findings from what the engine finds, for review in
//! the diff, and keeps the sidecar's `[[not_run]]` blocks as they are (it never adds any). `DRAW` findings are
//! compared on the `draw-*` schematics only: the others were written for their circuit, not drawn for style. The
//! cases and their other sidecars: [`erc_cases`].

use erc_cases::{cases, sources};
use erc_checks::catalogue::catalogue;
use erc_checks::{Confidence, Finding, Render, Report, registered};
use erc_model::Board;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Expect {
    #[serde(default, rename = "finding")]
    findings: Vec<ExpectFinding>,
    #[serde(default, rename = "not_run")]
    not_run: Vec<ExpectNotRun>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectFinding {
    check: String,
    subjects: Vec<String>,
    #[serde(default = "certain")]
    confidence: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    also: Vec<String>,
    /// The check whose finding names the cause of this one, which is folded under it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cause: Option<String>,
}

fn certain() -> String {
    "certain".into()
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectNotRun {
    check: String,
    need: String,
}

/// What the engine found, in the sidecar's terms
fn actual(report: &Report) -> Expect {
    let mut findings: Vec<ExpectFinding> = report
        .findings
        .iter()
        .chain(&report.candidates)
        .map(|f| ExpectFinding {
            check: f.check.clone(),
            subjects: f.subject_names(),
            confidence: match f.confidence {
                Confidence::Certain => "certain",
                Confidence::Estimate => "estimate",
                Confidence::Candidate => "candidate",
            }
            .into(),
            also: f.also.clone(),
            cause: f.folded_into.as_ref().map(|c| c.check.clone()),
        })
        .collect();
    findings.sort();
    let mut not_run: Vec<ExpectNotRun> = report
        .not_run()
        .map(|n| ExpectNotRun {
            check: n.check.clone(),
            need: n.need.clone(),
        })
        .collect();
    not_run.sort();
    Expect { findings, not_run }
}

fn write_sidecar(path: &Path, name: &str, e: &Expect) {
    let mut out = format!(
        "# What better_erc finds on {name}.kicad_sch (test_schematics/cases/tests/schematics.rs; BLESS=1 rewrites it)\n"
    );
    for f in &e.findings {
        writeln!(out, "\n[[finding]]\ncheck = {:?}", f.check).unwrap();
        writeln!(out, "subjects = {:?}", f.subjects).unwrap();
        if f.confidence != "certain" {
            writeln!(out, "confidence = {:?}", f.confidence).unwrap();
        }
        if !f.also.is_empty() {
            writeln!(out, "also = {:?}", f.also).unwrap();
        }
        if let Some(cause) = &f.cause {
            writeln!(out, "cause = {cause:?}").unwrap();
        }
    }
    for n in &e.not_run {
        writeln!(
            out,
            "\n[[not_run]]\ncheck = {:?}\nneed = {:?}",
            n.check, n.need
        )
        .unwrap();
    }
    std::fs::write(path, out).unwrap();
}

#[test]
fn schematics_match_their_expectations() {
    let sources = sources();
    let cases = cases(&sources).unwrap();
    let bless = std::env::var_os("BLESS").is_some();
    let mut failed = Vec::new();
    let mut fired = BTreeSet::new();
    for case in &cases {
        let (name, dir) = (&case.name, &case.dir);
        if catalogue().entry(&case.id()).is_none() {
            failed.push(format!(
                "{name}.kicad_sch: name does not start with a catalogue id (`i2c-3_slug`)"
            ));
        }
        let report = case.run().unwrap_or_else(|e| panic!("{name}: {e}"));
        // RPT-27: a fingerprint and a short id each name one finding of the run
        let mut seen = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for f in report.findings.iter().chain(&report.candidates) {
            if !seen.insert((&f.board, &f.fingerprint, &f.state)) {
                failed.push(format!(
                    "{name}.kicad_sch: two findings share the fingerprint {}",
                    f.fingerprint
                ));
            }
            if !ids.insert(&f.short_id) {
                failed.push(format!(
                    "{name}.kicad_sch: two findings share the id #{}",
                    f.short_id
                ));
            }
        }
        let mut got = actual(&report);
        if !name.starts_with("draw-") {
            got.findings.retain(|f| !f.check.starts_with("DRAW-"));
        }
        fired.extend(got.findings.iter().map(|f| f.check.clone()));
        let sidecar = dir.join(format!("{name}.expect.toml"));
        let existing = std::fs::read_to_string(&sidecar).ok();
        let read = |text: &str| -> Expect {
            toml::from_str(text).unwrap_or_else(|e| panic!("{name}.expect.toml: {e}"))
        };
        if bless {
            let kept = existing.as_deref().map(read).unwrap_or_default().not_run;
            write_sidecar(
                &sidecar,
                name,
                &Expect {
                    findings: got.findings,
                    not_run: kept,
                },
            );
            continue;
        }
        let Some(text) = existing else {
            failed.push(format!(
                "{name}.kicad_sch: no {name}.expect.toml (BLESS=1 writes it)"
            ));
            continue;
        };
        let mut want = read(&text);
        for f in &mut want.findings {
            f.subjects.sort();
        }
        want.findings.sort();
        want.not_run.sort();
        let not_run_missing: Vec<_> = want
            .not_run
            .iter()
            .filter(|n| !got.not_run.contains(n))
            .collect();
        if want.findings != got.findings || !not_run_missing.is_empty() {
            let missing: Vec<_> = want
                .findings
                .iter()
                .filter(|f| !got.findings.contains(f))
                .collect();
            let extra: Vec<_> = got
                .findings
                .iter()
                .filter(|f| !want.findings.contains(f))
                .collect();
            failed.push(format!(
                "{name}: expected but not found {missing:#?}\nfound but not expected {extra:#?}\nexpected not to run, but ran or lacked another need: {not_run_missing:?}\n{}",
                report.to_text_with(Render {
                    merge: false,
                    ..Render::default()
                })
            ));
        }
    }
    let case_dirs: Vec<PathBuf> = std::iter::once(sources.clone())
        .chain(cases.iter().map(|c| c.dir.clone()))
        .collect();
    for d in case_dirs.iter().collect::<BTreeSet<_>>() {
        for e in std::fs::read_dir(d).unwrap().filter_map(|e| e.ok()) {
            let n = e.file_name().to_string_lossy().to_string();
            if let Some(stem) = n.strip_suffix(".expect.toml")
                && !cases.iter().any(|c| c.name == stem && &c.dir == d)
            {
                failed.push(format!("{n}: no {stem}.kicad_sch beside it"));
            }
        }
    }
    for c in registered() {
        if !fired.contains(c.meta().id) {
            failed.push(format!(
                "{}: no test schematic shows it firing (add test_schematics/sources/{}_<slug>.kicad_sch with expectations)",
                c.meta().id,
                c.meta().id.to_lowercase()
            ));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
}

/// Whether `c` continues a name: a letter, a digit or `_`
fn name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The byte ranges where `name` stands alone in `text`: not inside a longer name or a sheet path (`SDA` in
/// `/I2C/SDA`, `R1` in `R10`), and not on a byte that `taken` already holds
fn occurrences(text: &str, name: &str, taken: &[bool]) -> Vec<std::ops::Range<usize>> {
    text.match_indices(name)
        .map(|(at, _)| at..at + name.len())
        .filter(|r| {
            let before = text[..r.start].chars().next_back();
            let after = text[r.end..].chars().next();
            !before.is_some_and(|c| name_char(c) || c == '/')
                && !after.is_some_and(name_char)
                && !taken[r.clone()].iter().any(|t| *t)
        })
        .collect()
}

/// The parts, pins and nets of `board` that `message` names, as subject names (`part R1`, `pin U1.3`, `net /SDA`).
/// Pins come first, with the pin's own name that may follow (`U1.3 (VDD)`, `U2.3 GND`), so that name is not read as
/// a net; then nets, longest name first, so a designator inside a net name (`Net-(R1-Pad2)`) is not a part; then
/// designators that are not the head of a pin (`R1.2`).
fn named_in(board: &Board, message: &str) -> BTreeSet<String> {
    let mut taken = vec![false; message.len()];
    let mut named = BTreeSet::new();
    let mut pins: Vec<(String, &str)> = board
        .pins
        .iter()
        .enumerate()
        .map(|(i, p)| {
            (
                board.pin_name(erc_model::PinId::from_index(i)),
                p.name.as_str(),
            )
        })
        .collect();
    pins.sort_by_key(|(n, _)| std::cmp::Reverse(n.len()));
    for (pin, pin_name) in &pins {
        for r in occurrences(message, pin, &taken) {
            let after = &message[r.end..];
            let own = [format!(" ({pin_name})"), format!(" {pin_name}")]
                .into_iter()
                .find(|t| {
                    !pin_name.is_empty()
                        && after.starts_with(t.as_str())
                        && !after[t.len()..].starts_with(name_char)
                })
                .map_or(0, |t| t.len());
            taken[r.start..r.end + own]
                .iter_mut()
                .for_each(|t| *t = true);
            named.insert(format!("pin {pin}"));
        }
    }
    let mut find = |kind: &str, mut names: Vec<String>| {
        names.sort_by_key(|n| std::cmp::Reverse(n.len()));
        names.dedup();
        for name in names {
            for r in occurrences(message, &name, &taken) {
                let after = &message[r.end..];
                // `R1.Value`, `U1.99`: a pin or field this board does not have, not the part alone
                if kind == "part" && after.starts_with('.') && after[1..].starts_with(name_char) {
                    continue;
                }
                taken[r].iter_mut().for_each(|t| *t = true);
                named.insert(format!("{kind} {name}"));
            }
        }
    };
    find(
        "net",
        board
            .nets
            .iter()
            .map(|n| n.name.clone())
            .filter(|n| !n.is_empty())
            .collect(),
    );
    find(
        "part",
        board
            .parts
            .iter()
            .map(|p| p.designator.clone())
            .filter(|d| !d.is_empty() && !d.ends_with('?'))
            .collect(),
    );
    named
}

/// What a message names that the finding neither is about nor relates to. A pin among them stands for its part;
/// a drawn item stands for what its name names (`item J1 Reference` for J1), and so does a location with a position
/// (`power GND` at x 70 y 75), which an editor points at too
fn named_but_not_subjects(board: &Board, f: &Finding) -> Vec<String> {
    let mut have: BTreeSet<String> = f
        .subjects
        .iter()
        .chain(&f.related)
        .map(|s| format!("{} {}", s.kind, s.name))
        .collect();
    for item in f.subjects.iter().filter(|s| s.kind == "item") {
        have.extend(named_in(board, &item.name));
    }
    for l in f.locations.iter().filter(|l| l.at.is_some()) {
        have.extend(named_in(board, &l.what));
    }
    let pin_parts: BTreeSet<String> = f
        .subjects
        .iter()
        .chain(&f.related)
        .filter(|s| s.kind == "pin")
        .filter_map(|s| {
            s.name
                .rsplit_once('.')
                .map(|(part, _)| format!("part {part}"))
        })
        .collect();
    named_in(board, &f.message)
        .into_iter()
        .filter(|n| !have.contains(n) && !pin_parts.contains(n))
        .collect()
}

/// Every part, pin and net a finding's message names is among its subjects or related subjects, so an editor
/// points at each: a finding of the test schematics whose message names one it does not carry fails this test
#[test]
fn messages_name_only_their_subjects() {
    let sources = sources();
    let mut failed = Vec::new();
    for case in &cases(&sources).unwrap() {
        let name = &case.name;
        let imported = case.import().unwrap_or_else(|e| panic!("{name}: {e}"));
        let report = case
            .run_on(&imported)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        // Linked boards (NET-13): a finding of the system names items of the flattened board
        let opts = case.options().unwrap_or_else(|e| panic!("{name}: {e}"));
        let (linked, _) = erc_checks::link::apply(&imported.design, &opts.config);
        let (linked, _) = erc_checks::needles::apply(&linked, &opts.config);
        let system = (!linked.links.is_empty()).then(|| erc_model::system::flatten(&linked));
        for f in report.findings.iter().chain(&report.candidates) {
            let board = linked
                .boards
                .iter()
                .find(|b| b.name == f.board)
                .expect("a finding's board is in the design");
            let mut missing = named_but_not_subjects(board, f);
            if let Some(sys) = &system
                && !missing.is_empty()
            {
                missing = named_but_not_subjects(&sys.design.boards[0], f);
            }
            if !missing.is_empty() {
                failed.push(format!(
                    "{name}: {} names {} beyond its subjects: {}",
                    f.fingerprint,
                    missing.join(", "),
                    f.message
                ));
            }
        }
    }
    assert!(
        failed.is_empty(),
        "{}\n\n{} findings",
        failed.join("\n"),
        failed.len()
    );
}
