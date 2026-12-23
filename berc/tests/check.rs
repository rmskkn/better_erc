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

/// The logic-3 test schematic: five IO-1 warnings, one per floating input, and an IO-12 for one of the inputs
fn logic3() -> PathBuf {
    sources().join("logic-3_fan_out.kicad_sch")
}

/// The ids of all findings and candidates in the JSON report
fn all_ids(report: &Value) -> Vec<String> {
    let lists = ["findings", "candidates"].map(|k| report[k].as_array().unwrap());
    let all = lists.into_iter().flatten();
    all.map(|f| format!("#{}", f["short_id"].as_str().unwrap()))
        .collect()
}

/// Whether `id` is a word of the text: ids can start alike (`#qc6`, `#qc6v`)
fn names(text: &str, id: &str) -> bool {
    text.split(|c: char| c.is_whitespace() || ":`".contains(c))
        .any(|w| w == id)
}

/// Five warnings that say the same are one block: the message once, and each finding by its id and its pin
#[test]
fn similar_findings_are_one_block() {
    let out = berc(&["check", logic3().to_str().unwrap(), "--only", "IO-1"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    matches_snapshot(&stdout(&out), "check_logic-3_merged.txt");
    let text = stdout(&out);
    assert!(text.contains("  warning    IO-1 (5) "), "{text}");
    assert_eq!(text.matches("the input floats").count(), 1, "{text}");
    for pin in ["U6.3", "U7.3", "U8.3", "U9.3", "U9.5"] {
        assert!(text.contains(pin), "{pin}: {text}");
    }
}

/// `--no-merge` shows every finding in full, as JSON has them; the last flag of `--merge` and `--no-merge` wins
#[test]
fn no_merge_shows_every_finding() {
    let p = logic3();
    let args = ["check", p.to_str().unwrap(), "--only", "IO-1"];
    let out = berc(&[&args[..], &["--no-merge"]].concat());
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    matches_snapshot(&stdout(&out), "check_logic-3_no_merge.txt");
    let ids = all_ids(&json(&berc(&[&args[..], &["--format", "json"]].concat())));
    assert_eq!(ids.len(), 5);
    let lines = stdout(&out);
    assert_eq!(lines.lines().filter(|l| is_finding_line(l)).count(), 5);
    let again = berc(&[&args[..], &["--no-merge", "--merge"]].concat());
    assert!(stdout(&again).contains("IO-1 (5)"));
}

/// Nothing hides behind a count: text and Markdown name every finding, in blocks or not, and the exit code, the
/// counts, JSON and SARIF are the same
#[test]
fn every_format_names_every_finding() {
    let p = sources().join("test_schematics.kicad_sch");
    let args = ["check", p.to_str().unwrap(), "--fail-on", "suggestion"];
    let run = |more: &[&str]| berc(&[&args[..], more].concat());
    let blocks = run(&[]);
    let full = run(&["--no-merge"]);
    assert_eq!(code(&blocks), code(&full));
    let summary = |o: &Output| {
        let text = stdout(o);
        let line = text.lines().last().unwrap().to_owned();
        line.split(" · ").next().unwrap().to_owned()
    };
    assert_eq!(summary(&blocks), summary(&full));
    let v = json(&run(&["--format", "json"]));
    let ids = all_ids(&v);
    let folded = v["summary"]["folded"].as_u64().unwrap();
    assert!(folded > 0);
    assert!(
        summary(&blocks).ends_with(&format!(", {folded} under their cause")),
        "{}",
        summary(&blocks)
    );
    let md = stdout(&run(&["--format", "md"]));
    let md_full = stdout(&run(&["--format", "md", "--no-merge"]));
    for text in [&stdout(&blocks), &stdout(&full), &md, &md_full] {
        for id in &ids {
            assert!(names(text, id), "{id} is missing: {text}");
        }
        assert_eq!(text.matches("eads to ").count() as u64, folded);
    }
    assert!(stdout(&blocks).lines().count() < stdout(&full).lines().count());
    let sarif = json(&run(&["--format", "sarif"]));
    assert_eq!(
        sarif["runs"][0]["results"].as_array().unwrap().len(),
        ids.len()
    );
}

/// A copy of a test schematic, with its project file, where each text of `edits` is replaced by the other
fn edited(name: &str, schematic: &str, edits: &[(&str, &str)]) -> String {
    let dir = scratch(name);
    let source = sources().join(format!("{schematic}.kicad_sch"));
    let mut text = std::fs::read_to_string(source).unwrap();
    for (from, to) in edits {
        assert!(text.contains(from), "{from} is not in {schematic}");
        text = text.replace(from, to);
    }
    let project = sources().join(format!("{schematic}.berc.toml"));
    if project.is_file() {
        std::fs::copy(project, dir.join("board.berc.toml")).unwrap();
    }
    let path = dir.join("board.kicad_sch");
    std::fs::write(&path, text).unwrap();
    path.to_str().unwrap().to_owned()
}

/// The finding of `check` about `subject`
fn finding<'v>(report: &'v Value, check: &str, subject: &str) -> &'v Value {
    let all = report["findings"].as_array().unwrap();
    let is_it = |f: &&Value| {
        let mut subjects = f["subjects"].as_array().unwrap().iter();
        f["check"] == check && subjects.any(|s| s["name"] == subject)
    };
    all.iter()
        .find(is_it)
        .unwrap_or_else(|| panic!("no {check} on {subject}: {all:#?}"))
}

/// A 3.3 V regulator on a rail named for 3.6 V, fed from 3.5 V (RAIL-3, a warning, and RAIL-9, an error): one finding,
/// as severe as the worse, until its cause is waived or not checked. The exit code never depends on it.
#[test]
fn a_wrong_regulator_is_one_finding() {
    let p = edited(
        "wrong-regulator",
        "rail-9_no_headroom",
        &[("+3V3_B", "+3V6_B")],
    );
    let check = |more: &[&str]| berc(&[&["check", &p][..], more].concat());
    let both = ["--only", "RAIL-3,RAIL-9"];
    let report = |more: &[&str]| json(&check(&[more, &["--format", "json"]].concat()));

    let v = report(&both);
    let cause = finding(&v, "RAIL-3", "U2");
    let folded = finding(&v, "RAIL-9", "U2");
    assert_eq!(cause["severity"], "error");
    assert_eq!(cause["own_severity"], "warning");
    assert_eq!(folded["folded_into"]["fingerprint"], cause["fingerprint"]);
    assert_eq!(folded["folded_into"]["short_id"], cause["short_id"]);
    assert_eq!(v["summary"]["errors"], 3, "with U1 and U3");
    assert_eq!(v["summary"]["warnings"], 0);
    assert_eq!(v["summary"]["folded"], 1);
    let id = |f: &Value| format!("#{}", f["short_id"].as_str().unwrap());
    let text = stdout(&check(&both));
    let leads = format!("leads to error RAIL-9 {}: U2 makes", id(folded));
    assert!(text.contains(&leads), "{text}");
    assert!(text.contains("(warning by itself)"), "{text}");
    let sarif = json(&check(&[&both[..], &["--format", "sarif"]].concat()));
    let results = sarif["runs"][0]["results"].as_array().unwrap();
    assert_eq!(results.len(), 4);
    let marked = results
        .iter()
        .filter(|r| r["properties"]["folded_into"]["fingerprint"] == cause["fingerprint"]);
    assert_eq!(marked.count(), 1);

    // By its id the cause brings its consequence, the consequence comes alone
    let v = report(&["--only", &id(cause)]);
    assert_eq!(v["findings"].as_array().unwrap().len(), 2);
    let v = report(&["--only", &id(folded)]);
    assert_eq!(v["findings"].as_array().unwrap().len(), 1);
    assert!(v["findings"][0]["folded_into"].is_null());

    // Without its cause it stands on its own
    let v = report(&["--only", "RAIL-9"]);
    assert!(finding(&v, "RAIL-9", "U2")["folded_into"].is_null());
    assert_eq!(v["summary"]["errors"], 3);

    // A baseline knows both, and fails nothing
    let baseline = Path::new(&p).with_file_name("baseline.json");
    std::fs::write(&baseline, report(&both).to_string()).unwrap();
    let against = check(&[&both[..], &["--baseline", baseline.to_str().unwrap()]].concat());
    assert_eq!(code(&against), 0, "{}", stdout(&against));
    assert!(stdout(&against).contains("0 new, 4 unchanged, 0 fixed"));

    // A waived cause is no cause
    let waive = |finding: &str| {
        let who = ["--who", "Jane Doe", "--reason", "accepted"];
        let out = berc(&[&["waive", &p, finding][..], &who].concat());
        assert_eq!(code(&out), 0, "{}", stderr(&out));
    };
    waive(&id(cause));
    let v = report(&both);
    assert_eq!(finding(&v, "RAIL-3", "U2")["severity"], "warning");
    assert!(finding(&v, "RAIL-9", "U2")["folded_into"].is_null());
    assert_eq!(v["summary"]["errors"], 3);
    assert_eq!(v["summary"]["waived"], 1);
    waive(&id(folded));
    let v = report(&both);
    assert_eq!(v["summary"]["errors"], 2);
    assert_eq!(v["summary"]["waived"], 2);
}

/// A waiver of a consequence keeps working while it is folded: its error no longer raises the cause
#[test]
fn a_waived_consequence_raises_nothing() {
    let p = edited(
        "waived-consequence",
        "rail-9_no_headroom",
        &[("+3V3_B", "+3V6_B")],
    );
    let out = berc(&[
        "waive",
        &p,
        "RAIL-9:net +3V5|net +3V6_B|part U2",
        "--who",
        "Jane Doe",
        "--reason",
        "accepted",
    ]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let args = ["check", &p, "--only", "RAIL-3,RAIL-9", "--format", "json"];
    let v = json(&berc(&args));
    assert_eq!(finding(&v, "RAIL-3", "U2")["severity"], "warning");
    let folded = finding(&v, "RAIL-9", "U2");
    assert_eq!(folded["folded_into"]["check"], "RAIL-3");
    assert_eq!(folded["waiver"]["status"], "applied");
    let s = &v["summary"];
    assert_eq!((&s["errors"], &s["warnings"]), (&2.into(), &1.into()));
    assert_eq!((&s["waived"], &s["folded"]), (&1.into(), &0.into()));
}

/// The reset of a USB hub on a pin that is the controller's own reset (MUX-4): the hub stays in reset (IO-13), and
/// so no host reaches the bootloader (BOOT-6)
#[test]
fn a_reset_pin_as_gpio_is_the_root_of_its_consequences() {
    let p = edited(
        "reset-as-gpio",
        "boot-6_blocked_bootloader",
        &[
            (
                r#"(name "PC13" (effects (font (size 1.27 1.27)))) (number "1""#,
                r#"(name "PF2" (effects (font (size 1.27 1.27)))) (number "10""#,
            ),
            (r#"(pin "1" (uuid"#, r#"(pin "10" (uuid"#),
        ],
    );
    let v = json(&berc(&[
        "check",
        &p,
        "--only",
        "MUX-4,BOOT-6,IO-13",
        "--format",
        "json",
    ]));
    let root = &finding(&v, "MUX-4", "U1.10")["fingerprint"];
    for (check, subject) in [("BOOT-6", "U1"), ("IO-13", "U6.26")] {
        let f = finding(&v, check, subject);
        assert_eq!(&f["folded_into"]["fingerprint"], root, "{check}");
    }
    assert!(
        finding(&v, "BOOT-6", "U2")["folded_into"].is_null(),
        "behind a switch, for another reason"
    );
}

/// The style checks' findings come after all others under their own heading, folded in Markdown; JSON keeps one list
#[test]
fn style_findings_are_a_group_of_their_own() {
    let p = sources().join("test_schematics.kicad_sch");
    let args = ["check", p.to_str().unwrap()];
    let v = json(&berc(&[&args[..], &["--format", "json"]].concat()));
    let style = v["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| better_erc::checks::is_style(f["check"].as_str().unwrap()))
        .count();
    assert!(style > 0);
    let is_style_line = |l: &&str| {
        l.split_whitespace()
            .nth(1)
            .is_some_and(better_erc::checks::is_style)
    };
    let text = stdout(&berc(&args));
    let (before, group) = text
        .split_once(&format!("\nDrawing style ({style})\n"))
        .unwrap_or_else(|| panic!("no group of {style}: {text}"));
    assert_eq!(before.lines().find(is_style_line), None);
    let group = group.split("\n\n").next().unwrap();
    assert!(group.lines().any(|l| is_style_line(&l)), "{group}");
    assert!(
        group
            .lines()
            .filter(|l| is_finding_line(l))
            .all(|l| is_style_line(&l)),
        "{group}"
    );
    let md = stdout(&berc(&[&args[..], &["--format", "md"]].concat()));
    assert!(
        md.contains(&format!("<summary>Drawing style ({style})</summary>")),
        "{md}"
    );
}

/// Without a path, `berc check`, `berc place-fields` and `berc fields sync` take the design in the current
/// directory
#[test]
fn project_defaults_to_the_current_directory() {
    let dir = scratch("check_bare");
    std::fs::copy(i2c1(), dir.join("i2c-1_no_pull_ups.kicad_sch")).unwrap();
    let out = berc_in(&dir, &["check", "--only", "I2C", "--no-merge"]);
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
    // A rule per check that ran: the I2C checks
    assert_eq!(rules.len(), 19);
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
    let planned = stdout(&berc(&["explain", "SEQ-1"]));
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
