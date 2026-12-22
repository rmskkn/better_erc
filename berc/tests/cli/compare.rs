//! `berc checks compare`: this berc against itself, and against a stand-in for an older one that prints a report
//! prepared by the test.

use serde_json::Value;
use std::path::Path;
use std::process::{Command, Output};

const DESIGN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../test_schematics/sources/i2c-1_no_pull_ups.kicad_sch"
);

fn berc(args: &[&str], old_report: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_berc"))
        .env("BERC_USAGE", "off")
        .env("KICAD_CONFIG_HOME", "/nonexistent")
        .env("OLD_BERC_REPORT", old_report)
        .env_remove("COMPLETE")
        .env_remove("NO_COLOR")
        .args(args)
        .output()
        .expect("berc runs")
}

fn json(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).expect("JSON on stdout")
}

#[test]
fn the_same_version_finds_the_same() {
    let me = env!("CARGO_BIN_EXE_berc");
    let out = berc(
        &["checks", "compare", "--against", me, DESIGN],
        Path::new(""),
    );
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let text = String::from_utf8(out.stdout).expect("UTF-8 output");
    assert!(text.starts_with("old: berc "), "{text}");
    assert!(
        text.ends_with("1 designs compared, 0 not: 0 findings gone, 0 added\n"),
        "{text}"
    );
    assert!(!text.contains('\x1b'), "colour codes on a pipe: {text:?}");
}

/// A finding only this version has is added, one only the old report has is gone; a design that does not open fails
/// alone
#[cfg(unix)]
#[test]
fn findings_added_and_gone() {
    let none = Path::new("");
    let mut report = json(&berc(&["check", DESIGN, "--format", "json"], none));
    let findings = report["findings"].as_array_mut().expect("findings");
    let added = findings.remove(0);
    let mut gone = added.clone();
    gone["check"] = "OLD-1".into();
    gone["fingerprint"] = "OLD-1:part R1".into();
    findings.push(gone);
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("compare_old.json");
    std::fs::write(&file, report.to_string()).expect("the report is written");

    let old = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/compare/old_berc.sh"
    );
    let compare = ["checks", "compare", "--against", old, "--format", "json"];
    let out = berc(&[&compare[..], &[DESIGN]].concat(), &file);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let diff = json(&out);
    assert_eq!(diff["schema"], 1);
    assert_eq!(diff["old"], "berc 0.1.0 (fixture)");
    assert_eq!(diff["checks"].as_array().map(Vec::len), Some(2), "{diff}");
    let design = &diff["designs"][0];
    assert_eq!(design["path"], DESIGN);
    assert_eq!(design["added"].as_array().map(Vec::len), Some(1), "{diff}");
    assert_eq!(design["added"][0]["fingerprint"], added["fingerprint"]);
    assert_eq!(design["gone"].as_array().map(Vec::len), Some(1), "{diff}");
    assert_eq!(design["gone"][0]["fingerprint"], "OLD-1:part R1");

    let check = added["check"].as_str().expect("a check id");
    let only = berc(&[&compare[..], &[DESIGN, "--only", check]].concat(), &file);
    let only = json(&only);
    assert_eq!(only["checks"].as_array().map(Vec::len), Some(1), "{only}");
    assert_eq!(only["checks"][0]["check"], added["check"]);

    let out = berc(
        &[&compare[..], &["/nonexistent/board", DESIGN]].concat(),
        &file,
    );
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let diff = json(&out);
    let error = diff["designs"][0]["error"].as_str().unwrap_or_default();
    assert!(error.starts_with("new: /nonexistent/board"), "{diff}");
    assert_eq!(
        diff["designs"][1]["added"].as_array().map(Vec::len),
        Some(1)
    );
}

#[test]
fn usage_errors() {
    let me = env!("CARGO_BIN_EXE_berc");
    for (args, start) in [
        (
            ["--against", "/nonexistent/berc", "--only", "I2C"],
            "berc: error: --against /nonexistent/berc: ",
        ),
        (
            ["--against", me, "--only", "NOPE"],
            "berc: error: --only NOPE: no check or category",
        ),
    ] {
        let out = berc(
            &[&["checks", "compare", DESIGN][..], &args[..]].concat(),
            Path::new(""),
        );
        assert_eq!(out.status.code(), Some(2), "{out:?}");
        assert!(out.stdout.is_empty());
        let stderr = String::from_utf8(out.stderr).expect("UTF-8 errors");
        assert!(stderr.starts_with(start), "{stderr}");
    }
}
