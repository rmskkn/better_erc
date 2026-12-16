//! `berc check`, `berc explain` and `berc checks list` on the test schematics: every output format, the exit codes,
//! the baseline delta and `--require`

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// `test_schematics/sources`
fn sources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources")
}

/// The I2C-1 test schematic: three errors (I2C-1, I2C-3 twice)
fn i2c1() -> PathBuf {
    sources().join("i2c-1_no_pull_ups.kicad_sch")
}

fn berc(args: &[&str]) -> Output {
    berc_in(Path::new(env!("CARGO_MANIFEST_DIR")), args)
}

fn berc_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_berc"))
        .env("BERC_USAGE", "off")
        // No KiCad configuration of the host: its default font would change what the drawing checks measure
        .env("KICAD_CONFIG_HOME", "/nonexistent")
        .current_dir(dir)
        .args(args)
        .env_remove("NO_COLOR")
        .env_remove("CLICOLOR_FORCE")
        .env_remove("COMPLETE")
        .output()
        .unwrap()
}

fn code(out: &Output) -> i32 {
    out.status.code().expect("exited")
}

/// The first line of the guidance `berc check` prints under a text report on a pipe
const GUIDANCE: &str = "\nEvery finding is work to do";

/// The report on stdout, without the guidance under it
fn stdout(out: &Output) -> String {
    let text = String::from_utf8(out.stdout.clone()).unwrap();
    match text.split_once(GUIDANCE) {
        Some((report, _)) => report.to_owned(),
        None => text,
    }
}

fn stderr(out: &Output) -> String {
    String::from_utf8(out.stderr.clone()).unwrap()
}

fn json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", stdout(out)))
}

/// A scratch directory of its own for a test
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn text_matches_the_snapshot() {
    let out = berc(&["check", i2c1().to_str().unwrap(), "--only", "I2C"]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    matches_snapshot(&stdout(&out), "check_i2c-1.txt");
}

/// On a pipe (an agent, a CI log) a report with open findings ends with the note to fix every one of them,
/// drawing findings included; a clean report and the machine formats carry none
#[test]
fn a_report_with_findings_on_a_pipe_ends_with_the_guidance() {
    let p = i2c1();
    let raw = |out: &Output| String::from_utf8(out.stdout.clone()).unwrap();
    let text = raw(&berc(&["check", p.to_str().unwrap(), "--only", "I2C"]));
    let (_, note) = text
        .split_once(GUIDANCE)
        .expect("the guidance under the report");
    assert!(note.contains("(DRAW, WIRE, NAME)"), "{note}");
    assert!(note.contains("berc explain ID"), "{note}");
    let clean = raw(&berc(&["check", p.to_str().unwrap(), "--only", "USB-1"]));
    assert!(!clean.contains(GUIDANCE), "{clean}");
    let json = raw(&berc(&[
        "check",
        p.to_str().unwrap(),
        "--only",
        "I2C",
        "--format",
        "json",
    ]));
    assert!(!json.contains(GUIDANCE), "{json}");
}

/// The I2C-4 test schematic: one finding whose message names pull-downs besides its subjects
fn i2c4() -> PathBuf {
    sources().join("i2c-4_strap_gated_bus.kicad_sch")
}

/// The related parts get a line of their own under the subjects; `--no-related` leaves it out
#[test]
fn text_lists_the_related_subjects() {
    let p = i2c4();
    let out = berc(&["check", p.to_str().unwrap(), "--only", "I2C-4"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    matches_snapshot(&stdout(&out), "check_i2c-4.txt");
    assert!(stdout(&out).contains("\n                            related: part R3, part R4\n"));
    let quiet = berc(&[
        "check",
        p.to_str().unwrap(),
        "--only",
        "I2C-4",
        "--no-related",
    ]);
    assert!(!stdout(&quiet).contains("related:"), "{}", stdout(&quiet));
    let again = berc(&[
        "check",
        p.to_str().unwrap(),
        "--only",
        "I2C-4",
        "--no-related",
        "--related",
    ]);
    assert_eq!(stdout(&again).matches("related:").count(), 1);
}

/// The logic-3 test schematic: five IO-1 warnings, one per floating input
fn logic3() -> PathBuf {
    sources().join("logic-3_fan_out.kicad_sch")
}

/// Text merges repeats: the first three IO-1 warnings in full, the other two as one line naming their pins
#[test]
fn text_merges_repeats() {
    let out = berc(&["check", logic3().to_str().unwrap(), "--only", "IO-1"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    matches_snapshot(&stdout(&out), "check_logic-3_merged.txt");
    assert!(
        stdout(&out).contains("\n  warning    IO-1           2 more of the same: U9.3, U9.5\n"),
        "{}",
        stdout(&out)
    );
}

/// `--no-merge` shows every finding in full, as JSON has them; the last flag of `--merge` and `--no-merge` wins
#[test]
fn no_merge_shows_every_finding() {
    let p = logic3();
    let args = ["check", p.to_str().unwrap(), "--only", "IO-1"];
    let out = berc(&[&args[..], &["--no-merge"]].concat());
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    matches_snapshot(&stdout(&out), "check_logic-3_no_merge.txt");
    assert!(!stdout(&out).contains("more of the same"));
    let ids: Vec<String> = json(&berc(&[&args[..], &["--format", "json"]].concat()))["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| format!("#{} ", f["short_id"].as_str().unwrap()))
        .collect();
    assert_eq!(ids.len(), 5);
    for id in &ids {
        assert!(stdout(&out).contains(id.as_str()), "{id}");
    }
    let again = berc(&[&args[..], &["--no-merge", "--merge"]].concat());
    assert!(stdout(&again).contains("2 more of the same"));
}

/// Merging changes only what text and Markdown show: the exit code, the counts, JSON and SARIF keep every finding
#[test]
fn merging_keeps_counts_exit_code_and_machine_formats() {
    let p = sources().join("test_schematics.kicad_sch");
    let args = ["check", p.to_str().unwrap(), "--fail-on", "suggestion"];
    let merged = berc(&args);
    let full = berc(&[&args[..], &["--no-merge"]].concat());
    assert_eq!(code(&merged), code(&full));
    let summary = |o: &Output| {
        let text = stdout(o);
        let line = text.lines().last().unwrap().to_owned();
        line.split(" · ").next().unwrap().to_owned()
    };
    assert_eq!(summary(&merged), summary(&full));
    let text = stdout(&merged);
    let line = text.lines().last().unwrap();
    let v = json(&berc(&[&args[..], &["--format", "json"]].concat()));
    let findings = v["findings"].as_array().unwrap();
    let rests: Vec<&str> = text
        .lines()
        .filter(|l| l.contains(" more of the same"))
        .collect();
    let folded: usize = rests
        .iter()
        .map(|l| {
            let head = &l[..l.find(" more of the same").unwrap()];
            head.rsplit(' ').next().unwrap().parse::<usize>().unwrap()
        })
        .sum();
    assert!(folded > 0, "{text}");
    assert!(
        line.contains(&format!(" · {folded} merged (--no-merge shows all) · ")),
        "{line}"
    );
    assert!(
        rests.iter().any(|l| l.contains(" others")),
        "a long subject list is cut: {rests:?}"
    );
    assert!(
        rests
            .iter()
            .any(|l| l.contains(" more of the same (17 parts): R301, R302")),
        "more parts than findings are counted: {rests:?}"
    );
    let shown = text.lines().filter(|l| is_finding_line(l)).count();
    assert_eq!(shown + folded, findings.len());
    let shown_full = stdout(&full).lines().filter(|l| is_finding_line(l)).count();
    assert_eq!(shown_full, findings.len());
    let sarif = json(&berc(&[&args[..], &["--format", "sarif"]].concat()));
    assert_eq!(
        sarif["runs"][0]["results"].as_array().unwrap().len(),
        findings.len()
    );
    let md = stdout(&berc(&[&args[..], &["--format", "md"]].concat()));
    assert!(md.contains(" more of the same | "), "{md}");
    assert!(
        md.contains(&format!(" · {folded} merged (`--no-merge` shows all) · ")),
        "{md}"
    );
    let md_full = stdout(&berc(
        &[&args[..], &["--format", "md", "--no-merge"]].concat(),
    ));
    assert!(!md_full.contains("more of the same"));
}

/// Without a path, `berc check`, `berc place-fields` and `berc fields sync` take the design in the current
/// directory
#[test]
fn project_defaults_to_the_current_directory() {
    let dir = scratch("check_bare");
    std::fs::copy(i2c1(), dir.join("i2c-1_no_pull_ups.kicad_sch")).unwrap();
    let out = berc_in(&dir, &["check", "--only", "I2C"]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    let text = stdout(&out);
    assert!(text.starts_with("i2c-1_no_pull_ups (kicad: "), "{text}");
    assert_eq!(
        text.lines().filter(|l| is_finding_line(l)).count(),
        3,
        "{text}"
    );
    let place = berc_in(&dir, &["place-fields"]);
    assert_eq!(code(&place), 0, "{}", stderr(&place));
    assert!(stdout(&place).contains("Dry run: "), "{}", stdout(&place));
    // Past argument parsing: it finds the design and asks for its parts snapshot
    let sync = berc_in(&dir, &["fields", "sync"]);
    assert!(
        stderr(&sync).contains("no parts snapshot beside the project"),
        "{}",
        stderr(&sync)
    );
}

/// A finding's first line in the text report: `  warning    IO-1 #rpm      ...`
fn is_finding_line(l: &str) -> bool {
    let mut words = l.split_whitespace();
    l.starts_with("  ")
        && matches!(
            words.next(),
            Some("error" | "warning" | "suggestion" | "info")
        )
        && words.nth(1).is_some_and(|id| id.starts_with('#'))
}

/// `text` with the run time and the planned count masked, against `tests/fixtures/NAME` (`BLESS=1` writes it)
fn matches_snapshot(text: &str, name: &str) {
    assert!(!text.contains('\x1b'), "colour codes on a pipe: {text:?}");
    // The run time changes between runs, the number of planned checks with every check added
    let (head, tail) = text.rsplit_once(" · ").unwrap();
    assert!(tail.ends_with(" ms\n"), "{tail}");
    let mut head = head.to_string();
    let end = head.rfind(" planned").unwrap();
    let start = head[..end].rfind(' ').unwrap() + 1;
    head.replace_range(start..end, "N");
    let text = format!("{head} · N ms\n");
    let snapshot = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&snapshot, &text).unwrap();
    }
    let expected = std::fs::read_to_string(&snapshot).unwrap();
    assert_eq!(
        text,
        expected,
        "differs from {} (BLESS=1 to update)",
        snapshot.display()
    );
}

/// SARIF: the related parts are `relatedLocations` at their symbols, named as logical locations, and not among the
/// result's own `locations`; `--no-related` leaves them out
#[test]
fn sarif_relates_what_the_message_names() {
    let p = i2c4();
    let args = [
        "check",
        p.to_str().unwrap(),
        "--only",
        "I2C-4",
        "--format",
        "sarif",
    ];
    let v = json(&berc(&args));
    let r = &v["runs"][0]["results"][0];
    assert_eq!(r["ruleId"], "I2C-4");
    let related = r["relatedLocations"].as_array().unwrap();
    let names: Vec<&str> = related
        .iter()
        .map(|l| l["logicalLocations"][0]["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["R3", "R4"]);
    for l in related {
        let logical = &l["logicalLocations"][0];
        assert_eq!(logical["kind"], "part");
        assert_eq!(
            logical["fullyQualifiedName"],
            format!("part {}", logical["name"].as_str().unwrap())
        );
        let pl = &l["physicalLocation"];
        assert!(
            pl["artifactLocation"]["uri"]
                .as_str()
                .unwrap()
                .ends_with("i2c-4_strap_gated_bus.kicad_sch")
        );
        assert!(pl["region"]["startLine"].as_u64().unwrap() >= 1);
        assert_eq!(
            l["message"]["text"],
            format!("symbol {}", logical["name"].as_str().unwrap())
        );
    }
    let own: Vec<&str> = r["locations"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|l| l["message"]["text"].as_str())
        .collect();
    assert!(!own.contains(&"symbol R3"), "{own:?}");
    let quiet = json(&berc(&[&args[..], &["--no-related"]].concat()));
    assert!(
        quiet["runs"][0]["results"][0]
            .get("relatedLocations")
            .is_none()
    );
}

/// Markdown: the related parts under the subjects, in smaller type
#[test]
fn markdown_lists_the_related_subjects() {
    let p = i2c4();
    let md = stdout(&berc(&[
        "check",
        p.to_str().unwrap(),
        "--only",
        "I2C-4",
        "--format",
        "md",
    ]));
    assert!(
        md.contains("<br><sub>related: part R3, part R4</sub> |"),
        "{md}"
    );
}

#[test]
fn json_is_the_report_schema_1() {
    let out = berc(&[
        "check",
        i2c1().to_str().unwrap(),
        "--only",
        "I2C",
        "--format",
        "json",
    ]);
    assert_eq!(code(&out), 1);
    let v = json(&out);
    assert_eq!(v["schema"], 1);
    assert!(v["tool"].as_str().unwrap().starts_with("better_erc "));
    assert_eq!(v["summary"]["errors"], 3);
    let checks: Vec<&str> = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["check"].as_str().unwrap())
        .collect();
    assert_eq!(checks, ["I2C-1", "I2C-3", "I2C-3"]);
    // Reads back as a report: the same JSON is a baseline
    let report = better_erc::Report::from_json(&stdout(&out)).unwrap();
    assert_eq!(report.findings.len(), 3);
    assert!(report.baseline.is_none());
    // A symbol's location has its line in the schematic
    let locations = v["findings"][1]["locations"].as_array().unwrap();
    let r201 = locations
        .iter()
        .find(|l| l["what"] == "symbol R201")
        .unwrap();
    assert_eq!(r201["file"], "i2c-1_no_pull_ups.kicad_sch");
    assert_eq!(r201["line"], 2816);
}

#[test]
fn sarif_is_structurally_valid() {
    // Run from the repository root with a relative path, as a CI job does
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let out = berc_in(
        &root,
        &[
            "check",
            "test_schematics/sources/i2c-1_no_pull_ups.kicad_sch",
            "--only",
            "I2C",
            "--format",
            "sarif",
        ],
    );
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    let v = json(&out);
    assert_eq!(v["version"], "2.1.0");
    assert_eq!(
        v["$schema"],
        "https://json.schemastore.org/sarif-2.1.0.json"
    );
    let runs = v["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 1);
    let run = &runs[0];
    let driver = &run["tool"]["driver"];
    assert_eq!(driver["name"], "better_erc");
    let rules = driver["rules"].as_array().unwrap();
    // A rule per check that ran: the eight I2C checks
    assert_eq!(rules.len(), 8);
    for r in rules {
        let id = r["id"].as_str().unwrap();
        assert!(
            better_erc::explain(id).is_some(),
            "rule {id} is a catalogue id"
        );
        assert!(!r["shortDescription"]["text"].as_str().unwrap().is_empty());
        assert!(
            ["error", "warning", "note"]
                .contains(&r["defaultConfiguration"]["level"].as_str().unwrap())
        );
    }
    let results = run["results"].as_array().unwrap();
    assert_eq!(results.len(), 3);
    let mut lines = 0;
    for r in results {
        let i = r["ruleIndex"].as_u64().unwrap() as usize;
        assert_eq!(rules[i]["id"], r["ruleId"]);
        // The catalogue's 🛑 is error
        assert_eq!(r["level"], "error");
        assert_eq!(r["kind"], "fail");
        assert!(!r["message"]["text"].as_str().unwrap().is_empty());
        assert!(
            r["partialFingerprints"]["berc/v1"]
                .as_str()
                .unwrap()
                .contains(':')
        );
        let locations = r["locations"].as_array().unwrap();
        assert!(!locations.is_empty());
        for l in locations {
            let pl = &l["physicalLocation"];
            assert_eq!(
                pl["artifactLocation"]["uri"],
                "test_schematics/sources/i2c-1_no_pull_ups.kicad_sch"
            );
            if let Some(line) = pl["region"]["startLine"].as_u64() {
                assert!(line >= 1);
                lines += 1;
            }
        }
    }
    assert!(lines > 0, "symbols have their line");
    assert_eq!(run["invocations"][0]["executionSuccessful"], true);
}

#[test]
fn markdown_for_a_pr_comment() {
    let out = berc(&[
        "check",
        i2c1().to_str().unwrap(),
        "--only",
        "I2C",
        "--format",
        "md",
    ]);
    assert_eq!(code(&out), 1);
    let md = stdout(&out);
    assert!(
        md.starts_with("### better_erc: 3 errors, 0 warnings, 0 suggestions\n"),
        "{md}"
    );
    assert!(
        md.contains("| | Check | Finding | Subjects |\n|---|---|---|---|\n"),
        "{md}"
    );
    assert!(
        md.contains("| 🛑 | `I2C-1` `#e6r` | I2C bus /I2C1: no pull-ups on SCL and SDA"),
        "{md}"
    );
    assert!(md.contains("<details><summary>Notes ("), "{md}");
}

#[test]
fn exit_codes() {
    let path = i2c1();
    let p = path.to_str().unwrap();
    // 0: no findings in the checks run
    assert_eq!(code(&berc(&["check", p, "--only", "BOM"])), 0);
    // 1: errors; warnings only fail with --fail-on warning or lower
    assert_eq!(code(&berc(&["check", p])), 1);
    let warnings = sources().join("i2c-10_non_equal_pull_ups.kicad_sch");
    let w = warnings.to_str().unwrap();
    assert_eq!(code(&berc(&["check", w, "--only", "I2C-10"])), 0);
    assert_eq!(
        code(&berc(&[
            "check",
            w,
            "--only",
            "I2C-10",
            "--fail-on",
            "warning"
        ])),
        1
    );
    assert_eq!(
        code(&berc(&[
            "check",
            w,
            "--only",
            "I2C-10",
            "--fail-on",
            "suggestion"
        ])),
        1
    );
    // 2: usage and import errors
    for args in [
        &["check", "/nonexistent/board.kicad_pro"][..],
        &["check", p, "--variant", "NoSuchVariant"],
        &["check", p, "--only", "NOPE"],
        &["check", p, "--format", "xml"],
        &["check", p, "--require", "no-such-need"],
        &["check", p, "--baseline", "/nonexistent/report.json"],
        &["explain", "NOPE-1"],
    ] {
        let out = berc(args);
        assert_eq!(code(&out), 2, "{args:?}: {}", stderr(&out));
        assert!(out.stdout.is_empty(), "{args:?}");
    }
    // A broken design file is an import error
    let dir = scratch("broken");
    std::fs::write(dir.join("broken.kicad_sch"), "(kicad_sch (version").unwrap();
    let out = berc(&["check", dir.join("broken.kicad_sch").to_str().unwrap()]);
    assert_eq!(code(&out), 2);
    assert!(
        stderr(&out).starts_with("berc: error: "),
        "{}",
        stderr(&out)
    );
}

#[test]
fn state_is_refused_not_faked() {
    let out = berc(&["check", i2c1().to_str().unwrap(), "--state", "sleep"]);
    assert_eq!(code(&out), 2);
    assert!(
        stderr(&out).contains("--state is reserved for power states"),
        "{}",
        stderr(&out)
    );
    assert!(out.stdout.is_empty());
}

#[test]
fn require_an_unavailable_need_is_3() {
    let p = i2c1();
    // A schematic without its board file has no layout; 3 wins over the findings' 1
    let out = berc(&[
        "check",
        p.to_str().unwrap(),
        "--require",
        "layout",
        "--format",
        "json",
    ]);
    assert_eq!(code(&out), 3);
    assert!(
        stderr(&out).contains("required layout not available on i2c-1_no_pull_ups"),
        "{}",
        stderr(&out)
    );
    assert_eq!(json(&out)["schema"], 1, "the report is still written");
    // What is there passes
    assert_eq!(
        code(&berc(&[
            "check",
            p.to_str().unwrap(),
            "--require",
            "graph,values",
            "--only",
            "BOM"
        ])),
        0
    );
    // The project with its board file has a layout
    let out = berc(&[
        "check",
        sources().to_str().unwrap(),
        "--require",
        "layout",
        "--only",
        "BOM",
    ]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
}

#[test]
fn baseline_delta() {
    let dir = scratch("baseline");
    let sch = dir.join("i2c-1_no_pull_ups.kicad_sch");
    let original = std::fs::read_to_string(i2c1()).unwrap();
    std::fs::write(&sch, &original).unwrap();
    let s = sch.to_str().unwrap();
    // The I2C checks and BOM-6: what the baseline steps below are about
    let berc = |args: &[&str]| {
        let mut all = args.to_vec();
        all.extend(["--only", "I2C,BOM-6"]);
        berc(&all)
    };
    let first = berc(&["check", s, "--format", "json"]);
    let baseline = dir.join("baseline.json");
    std::fs::write(&baseline, &first.stdout).unwrap();
    let b = baseline.to_str().unwrap();

    // The same design again: everything unchanged, and unchanged findings do not fail the run
    let out = berc(&["check", s, "--baseline", b, "--format", "json"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let v = json(&out);
    assert_eq!(v["baseline"]["new"], 0);
    assert_eq!(v["baseline"]["unchanged"], 3);
    assert_eq!(v["baseline"]["fixed"].as_array().unwrap().len(), 0);
    assert!(
        v["findings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|f| f["baseline"] == "unchanged")
    );

    // One more finding: a placeholder value on the fitted 0 Ω R205 (BOM-6, folding BOM-5 in)
    assert_eq!(original.matches("(property \"Value\" \"0R\"").count(), 1);
    std::fs::write(
        &sch,
        original.replace("(property \"Value\" \"0R\"", "(property \"Value\" \"TBD\""),
    )
    .unwrap();
    let out = berc(&["check", s, "--baseline", b, "--format", "json"]);
    assert_eq!(code(&out), 1, "a new error fails the run");
    let v = json(&out);
    assert_eq!(v["baseline"]["new"], 1);
    assert_eq!(v["baseline"]["unchanged"], 3);
    let new: Vec<&Value> = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["baseline"] == "new")
        .collect();
    assert_eq!(new.len(), 1);
    assert_eq!(new[0]["check"], "BOM-6");
    assert_eq!(new[0]["subjects"][0]["name"], "R205");
    // The text and the other formats show it too
    let text = stdout(&berc(&["check", s, "--baseline", b]));
    assert!(text.contains("[new]"), "{text}");
    assert!(
        text.contains("baseline: 1 new, 3 unchanged, 0 fixed"),
        "{text}"
    );
    let sarif = json(&berc(&["check", s, "--baseline", b, "--format", "sarif"]));
    let states: Vec<&str> = sarif["runs"][0]["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["baselineState"].as_str().unwrap())
        .collect();
    assert_eq!(states.iter().filter(|s| **s == "new").count(), 1);
    assert!(stdout(&berc(&["check", s, "--baseline", b, "--format", "md"])).contains("**1 new**"));

    // The new finding becomes the baseline; going back fixes it
    let with_tbd = dir.join("with_tbd.json");
    std::fs::write(&with_tbd, berc(&["check", s, "--format", "json"]).stdout).unwrap();
    std::fs::write(&sch, &original).unwrap();
    let out = berc(&[
        "check",
        s,
        "--baseline",
        with_tbd.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_eq!(code(&out), 0);
    let v = json(&out);
    assert_eq!(v["baseline"]["fixed"][0]["check"], "BOM-6");
}

#[test]
fn baseline_of_another_schema_is_refused() {
    let dir = scratch("old_schema");
    let old = dir.join("old.json");
    std::fs::write(&old, r#"{"schema": 0, "findings": []}"#).unwrap();
    let out = berc(&[
        "check",
        i2c1().to_str().unwrap(),
        "--baseline",
        old.to_str().unwrap(),
    ]);
    assert_eq!(code(&out), 2);
    assert!(
        stderr(&out).contains("report schema 0, this better_erc reads schema 1"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn a_directory_with_several_designs_names_them() {
    let dir = scratch("two_designs");
    for name in ["i2c-1_no_pull_ups.kicad_sch", "bom-10_values.kicad_sch"] {
        std::fs::copy(sources().join(name), dir.join(name)).unwrap();
    }
    let out = berc(&["check", dir.to_str().unwrap()]);
    assert_eq!(code(&out), 2);
    let err = stderr(&out);
    assert!(err.contains("several files could be the design, name one: bom-10_values.kicad_sch, i2c-1_no_pull_ups.kicad_sch"), "{err}");
    // A directory with a .kicad_pro is that project
    let out = berc(&["check", sources().to_str().unwrap(), "--format", "json"]);
    assert_eq!(
        json(&out)["summary"]["boards"][0]["name"],
        "test_schematics"
    );
}

#[test]
fn explain_text_and_markdown() {
    let out = berc(&["explain", "i2c-3"]);
    assert_eq!(code(&out), 0);
    let text = stdout(&out);
    assert!(
        text.starts_with("I2C-3 Pull-up from two series resistors to nowhere\n"),
        "{text}"
    );
    assert!(!text.contains("**"));
    let md = stdout(&berc(&["explain", "I2C-3", "--format", "md"]));
    assert!(md.starts_with("# `I2C-3` "), "{md}");
    assert!(md.contains("**Fix.**"));
    // A planned check has its page too
    let planned = stdout(&berc(&["explain", "PIN-1"]));
    assert!(
        planned.contains("planned: better_erc does not run this check yet"),
        "{planned}"
    );
}

#[test]
fn checks_list() {
    let all = json(&berc(&["checks", "list", "--format", "json"]));
    let all = all.as_array().unwrap();
    assert!(all.len() > 500);
    let implemented = all.iter().filter(|c| c["state"] == "implemented").count();
    let registered = better_erc::checks::registered().len();
    assert_eq!(implemented, registered);
    let hard = json(&berc(&[
        "checks", "list", "--tier", "hard", "--format", "json",
    ]));
    assert!(hard.as_array().unwrap().iter().all(|c| c["tier"] == "hard"));
    let planned = json(&berc(&[
        "checks", "list", "--status", "planned", "--format", "json",
    ]));
    assert_eq!(planned.as_array().unwrap().len(), all.len() - registered);
    // ran and not-run are about a design
    let out = berc(&["checks", "list", "--status", "ran"]);
    assert_eq!(code(&out), 2);
    let ran = json(&berc(&[
        "checks",
        "list",
        "--status",
        "ran",
        "--project",
        i2c1().to_str().unwrap(),
        "--format",
        "json",
    ]));
    let ids: Vec<&str> = ran
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    // What a run on the project reports as ran
    let report = json(&berc(&[
        "check",
        i2c1().to_str().unwrap(),
        "--format",
        "json",
    ]));
    let mut ran_in_report: Vec<&str> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["status"] == "ran")
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    let mut sorted = ids.clone();
    sorted.sort();
    ran_in_report.sort();
    assert_eq!(sorted, ran_in_report);
    assert!(ids.contains(&"I2C-3"));
    let text = stdout(&berc(&["checks", "list", "--tier", "easy"]));
    assert!(
        text.lines()
            .any(|l| l.starts_with("I2C-3    error      easy      implemented")),
        "{text}"
    );
}

#[test]
fn completion_offers_catalogue_values() {
    let complete = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_berc"))
            .env("BERC_USAGE", "off")
            .env("COMPLETE", "fish")
            .arg("--")
            .arg("berc")
            .args(args)
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    let ids = complete(&["explain", "I2C-1"]);
    assert!(
        ids.contains("I2C-10\tSCL and SDA pull-ups of different value"),
        "{ids}"
    );
    let only = complete(&["check", ".", "--only", "I2C,BO"]);
    assert!(only.contains("I2C,BOM-5\t"), "{only}");
    let needs = complete(&["check", ".", "--require", "lay"]);
    assert!(needs.contains("layout\tthe board file"), "{needs}");
    // Variants of the design in the current directory
    let dir = scratch("variants");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../erc_kicad/tests/fixtures/netlist/kicad_versions/fixture_kicad10.kicad_sch"),
        dir.join("fixture_kicad10.kicad_sch"),
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_berc"))
        .env("BERC_USAGE", "off")
        .current_dir(&dir)
        .env("COMPLETE", "fish")
        .args(["--", "berc", "check", ".", "--variant", ""])
        .output()
        .unwrap();
    let variants = String::from_utf8(out.stdout).unwrap();
    assert!(
        variants.contains("Lite\tvariant of fixture_kicad10.kicad_sch"),
        "{variants}"
    );
}

/// An Altium Smart PDF end to end (the synthetic one of `erc_import`): read, checked on its graph and values, with
/// the import notes in the report and locations on the PDF's pages
#[test]
fn smart_pdf() {
    let pdf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../erc_import/tests/fixtures/smart_pdf.pdf");
    let out = berc(&["check", "--format", "json", pdf.to_str().unwrap()]);
    assert_eq!(code(&out), 1, "{}", stderr(&out));
    let r = json(&out);
    let board = &r["summary"]["boards"][0];
    assert_eq!(board["tool"], "altium-pdf");
    assert_eq!(
        (board["sheets"].as_u64(), board["parts"].as_u64()),
        (Some(4), Some(7))
    );
    assert!(r["summary"]["ran"].as_u64().unwrap() > 0);
    let no_value: Vec<&str> = r["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["check"] == "BOM-9")
        .map(|f| f["subjects"][0]["name"].as_str().unwrap())
        .collect();
    assert_eq!(no_value, ["R3", "R4"], "U1 and J1 have theirs in Comment");
    let r4 = &r["findings"][1];
    assert_eq!(r4["confidence"], "certain", "read from the bookmarks");
    assert_eq!(r4["locations"][0]["file"], "smart_pdf.pdf");
    assert_eq!(
        r4["locations"][0]["what"],
        "symbol R4 on page 3 (MCU.SchDoc)"
    );
    assert!(
        r["notes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["at"] == "smart_pdf.pdf: nets"),
        "{}",
        r["notes"]
    );
}

#[test]
fn set_changes_a_setting_and_refuses_an_unknown_one() {
    let sheet = sources().join("draw-34_too_close.kicad_sch");
    let sheet = sheet.to_str().unwrap();
    let count = |out: &Output| json(out)["findings"].as_array().unwrap().len();
    let base = berc(&["check", sheet, "--only", "DRAW-34", "--format", "json"]);
    let margin = "drawing.clearance.part=0";
    let text = "drawing.clearance.text=0";
    let none = berc(&[
        "check", sheet, "--only", "DRAW-34", "--format", "json", "--set", margin, "--set", text,
    ]);
    assert!(count(&base) > count(&none), "{}", stdout(&base));
    let bad = berc(&["check", sheet, "--set", "drawing.nothing=1"]);
    assert_eq!(code(&bad), 2);
    assert!(stderr(&bad).contains("drawing.nothing"), "{}", stderr(&bad));
}

/// `--theme` feeds `DRAW-42`; without one the report says the check did not run and why
#[test]
fn theme_runs_the_colour_check() {
    let sheet = sources().join("draw-42_touching_colours.kicad_sch");
    let sheet = sheet.to_str().unwrap();
    let theme = sources().join("draw-42_touching_colours.theme.json");
    let args = ["check", sheet, "--only", "DRAW-42", "--format", "json"];
    let without = berc(&args);
    assert!(json(&without)["findings"].as_array().unwrap().is_empty());
    assert!(
        stdout(&without).contains("no colour theme"),
        "{}",
        stdout(&without)
    );
    let themed = berc(&[&args[..], &["--theme", theme.to_str().unwrap()]].concat());
    assert_eq!(json(&themed)["findings"].as_array().unwrap().len(), 3);
    let bad = berc(&["check", sheet, "--theme", "no-such-theme.json"]);
    assert_eq!(code(&bad), 2);
    assert!(
        stderr(&bad).contains("no-such-theme.json"),
        "{}",
        stderr(&bad)
    );
}

/// `berc waive` appends waivers to the project file and `berc check` applies them: the I2C-1 schematic's three
/// errors waived make the run clean, and the JSON report lists the waivers
#[test]
fn waive_then_check() {
    let dir = scratch("waive");
    std::fs::copy(i2c1(), dir.join("board.kicad_sch")).unwrap();
    let p = dir.join("board.kicad_sch");
    let p = p.to_str().unwrap();
    let waive = |args: &[&str]| {
        let mut all = vec!["waive", p, "--who", "Jane Doe", "--reason", "accepted"];
        all.extend_from_slice(args);
        berc(&all)
    };
    let two = waive(&["I2C-3"]);
    assert_eq!(code(&two), 1, "{}", stderr(&two));
    assert!(
        stderr(&two).contains("2 findings match"),
        "{}",
        stderr(&two)
    );
    assert_eq!(code(&waive(&["I2C-3", "--all"])), 0);
    let one = waive(&["I2C-1", "--expires", "2099-12-31"]);
    assert_eq!(code(&one), 0, "{}", stderr(&one));
    assert!(
        stdout(&one).starts_with("waived I2C-1:"),
        "{}",
        stdout(&one)
    );
    assert_eq!(code(&waive(&["I2C-1"])), 1, "already waived");
    assert_eq!(code(&waive(&["I2C-1", "--expires", "soon"])), 2);
    let text = std::fs::read_to_string(dir.join("board.berc.toml")).unwrap();
    assert_eq!(text.matches("[[waiver]]").count(), 3, "{text}");
    let out = berc(&["check", p, "--only", "I2C", "--format", "json"]);
    assert_eq!(code(&out), 0, "{}", stdout(&out));
    let v = json(&out);
    assert_eq!(v["summary"]["waived"], 3);
    assert_eq!(v["summary"]["errors"], 0);
    assert_eq!(v["waivers"].as_array().unwrap().len(), 3);
    assert_eq!(v["findings"][0]["waiver"]["status"], "applied");
}

/// The library of the LIB-30 test schematic: each symbol with the link of its own MPN fields
fn datasheet_library() -> String {
    let symbol = |name: &str, datasheet: &str, mpns: &[&str]| {
        let mpns: String = mpns
            .iter()
            .map(|m| {
                format!("    (property \"{m}\" \"\" (at 0 0 0) (effects (font (size 1.27 1.27)) (hide yes)))\n")
            })
            .collect();
        format!(
            "  (symbol \"{name}\" (exclude_from_sim no) (in_bom yes) (on_board yes)\n    (property \"Reference\" \"U\" (at 0 0 0) (effects (font (size 1.27 1.27))))\n    (property \"Datasheet\" \"{datasheet}\" (at 0 0 0) (effects (font (size 1.27 1.27)) (hide yes)))\n{mpns}  )\n"
        )
    };
    let mut lib =
        String::from("(kicad_symbol_lib (version 20231120) (generator \"kicad_symbol_editor\")\n");
    lib += &symbol("IC_U1", "mx3:${Mpn1} ${Mpn2}", &["Mpn1", "Mpn2"]);
    lib += &symbol(
        "IC_U2",
        "mx3:${Mpn1} ${Mpn2} ${Mpn3} ${Mpn4}",
        &["Mpn1", "Mpn2", "Mpn3", "Mpn4"],
    );
    lib += &symbol("IC_U3", "mx3:${Mpn1} ${Mpn2}", &["Mpn1", "Mpn2"]);
    lib += &symbol("IC_U4", "https://www.example.com/ds.pdf", &["Mpn1"]);
    lib += &symbol("IC_U5", "", &["Mpn1"]);
    lib += &symbol("IC_U6", "mx3:F-1", &[]);
    lib + ")\n"
}

/// `berc fix datasheet-links` on the LIB-30 test schematic: a dry run lists U2, U3 and the copies of IC_U2 and
/// IC_U3; a lock KiCad holds refuses --write; --write changes only Datasheet lines and LIB-30 is silent after
#[test]
fn fix_datasheet_links() {
    let dir = scratch("fix_datasheet_links");
    let original =
        std::fs::read_to_string(sources().join("lib-30_datasheet_link.kicad_sch")).unwrap();
    let sch = dir.join("fix.kicad_sch");
    std::fs::write(&sch, &original).unwrap();
    std::fs::write(dir.join("fix.kicad_pro"), "{}\n").unwrap();
    let lib = dir.join("Fixture.kicad_sym");
    std::fs::write(&lib, datasheet_library()).unwrap();
    let config = scratch("fix_datasheet_links_config");
    let fix = |write: bool| {
        let mut args = vec![
            "fix",
            "datasheet-links",
            ".",
            "--symbols",
            "Fixture.kicad_sym",
        ];
        if write {
            args.push("--write");
        }
        Command::new(env!("CARGO_BIN_EXE_berc"))
            .env("BERC_USAGE", "off")
            .env("KICAD_CONFIG_HOME", &config)
            .current_dir(&dir)
            .args(&args)
            .output()
            .unwrap()
    };

    let out = fix(false);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let all12: Vec<String> = (1..=12).map(|i| format!("${{Mpn{i}}}")).collect();
    let all12 = format!("mx3:{}", all12.join(" "));
    assert_eq!(
        stdout(&out),
        format!(
            "fix.kicad_sch U2: {all12} -> mx3:${{Mpn1}} ${{Mpn2}} ${{Mpn3}} ${{Mpn4}} ${{Mpn12}}\n\
             fix.kicad_sch U3: mx3:${{Mpn1}} -> mx3:${{Mpn1}} ${{Mpn2}}\n\
             fix.kicad_sch lib_symbols Fixture:IC_U2: {all12} -> mx3:${{Mpn1}} ${{Mpn2}} ${{Mpn3}} ${{Mpn4}}\n\
             fix.kicad_sch lib_symbols Fixture:IC_U3: mx3:${{Mpn1}} -> mx3:${{Mpn1}} ${{Mpn2}}\n\
             Dry run: 2 links and 2 lib_symbols copies in 1 files; 0 left alone; --write edits the files.\n"
        )
    );
    assert_eq!(std::fs::read_to_string(&sch).unwrap(), original);

    let lock = dir.join("~fix.kicad_sch.lck");
    std::fs::write(&lock, r#"{"username":"someone","hostname":"elsewhere"}"#).unwrap();
    let out = fix(true);
    assert_eq!(code(&out), 2);
    assert!(
        stderr(&out).contains(
            "fix.kicad_sch is open in KiCad (its lock file ./~fix.kicad_sch.lck, someone@elsewhere)"
        ),
        "{}",
        stderr(&out)
    );
    assert_eq!(std::fs::read_to_string(&sch).unwrap(), original);
    std::fs::remove_file(&lock).unwrap();

    let out = fix(true);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    assert!(
        stdout(&out)
            .ends_with("Wrote 2 links and 2 lib_symbols copies in 1 files; 0 left alone.\n")
    );
    let fixed = std::fs::read_to_string(&sch).unwrap();
    let changed: Vec<(&str, &str)> = original
        .lines()
        .zip(fixed.lines())
        .filter(|(a, b)| a != b)
        .collect();
    assert_eq!(changed.len(), 4, "{changed:#?}");
    assert!(
        changed
            .iter()
            .all(|(a, b)| a.contains("(property \"Datasheet\" \"mx3:")
                && b.contains("(property \"Datasheet\" \"mx3:"))
    );
    assert_eq!(original.lines().count(), fixed.lines().count());

    let out = berc_in(
        &dir,
        &["check", ".", "--only", "LIB-30", "--format", "json"],
    );
    assert_eq!(
        json(&out)["findings"].as_array().map(Vec::len),
        Some(0),
        "{}",
        stdout(&out)
    );
    assert!(stdout(&fix(false)).starts_with("Nothing to write"));
}

/// Each finding carries a short id (`#xyz`, RPT-27): in the text and JSON, the same in a second run and after a
/// waiver; `--only '#id'` keeps that finding alone and `berc waive DESIGN '#id'` waives it
#[test]
fn short_ids_find_one_finding() {
    let dir = scratch("short-id");
    std::fs::copy(i2c1(), dir.join("board.kicad_sch")).unwrap();
    let p = dir.join("board.kicad_sch");
    let p = p.to_str().unwrap();
    let ids = |args: &[&str]| -> Vec<String> {
        let mut all = vec!["check", p, "--only", "I2C", "--format", "json"];
        all.extend_from_slice(args);
        let v = json(&berc(&all));
        v["findings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["short_id"].as_str().unwrap().to_string())
            .collect()
    };
    let first = ids(&[]);
    assert_eq!(first.len(), 3, "{first:?}");
    assert!(first.iter().all(|id| id.len() >= 3), "{first:?}");
    assert_eq!(ids(&[]), first, "the same in a second run");

    let text = stdout(&berc(&["check", p, "--only", "I2C"]));
    assert!(text.contains(&format!(" #{} ", first[0])), "{text}");

    let one = format!("#{}", first[1]);
    let only = berc(&[
        "check",
        p,
        "--only",
        &format!("I2C,{one}"),
        "--format",
        "json",
    ]);
    let v = json(&only);
    let picked = v["findings"].as_array().unwrap();
    assert_eq!(picked.len(), 1, "{v}");
    assert_eq!(picked[0]["short_id"], first[1].as_str());

    let waive = berc(&[
        "waive", p, &one, "--who", "Jane Doe", "--reason", "accepted",
    ]);
    assert_eq!(code(&waive), 0, "{}", stderr(&waive));
    let mut after = ids(&[]);
    let mut before = first.clone();
    after.sort();
    before.sort();
    assert_eq!(after, before, "a waiver shifts no id");
}
