//! The `berc` binary itself: version line, errors, completion

use std::process::Command;

#[path = "cli/calc.rs"]
mod calc;
#[path = "cli/compare.rs"]
mod compare;
#[path = "cli/lookup.rs"]
mod lookup;

fn berc(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_berc"))
        .env("BERC_USAGE", "off")
        // No KiCad configuration of the host: its default font would change what the drawing checks measure
        .env("KICAD_CONFIG_HOME", "/nonexistent")
        .args(args)
        .env_remove("NO_COLOR")
        .env_remove("COMPLETE")
        .output()
        .unwrap()
}

#[test]
fn version_names_the_commit() {
    let out = berc(&["--version"]);
    assert!(out.status.success());
    let version = String::from_utf8(out.stdout).unwrap();
    // "berc 0.3.2 (9bdcaf0-dirty, commit 21 Oct 2026 20:31 UTC)", or "unknown" without git
    let expected_start = format!("berc {} (", env!("CARGO_PKG_VERSION"));
    assert!(version.starts_with(&expected_start), "{version}");
    assert!(version.contains(", commit "), "{version}");
}

#[test]
fn unreadable_file_is_a_plain_error_when_piped() {
    let out = berc(&["textconv", "/nonexistent/file.kicad_sch"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.starts_with("berc: error: can't read /nonexistent/file.kicad_sch"),
        "{stderr}"
    );
    assert!(
        !stderr.contains('\x1b'),
        "colour codes on a pipe: {stderr:?}"
    );
    assert!(out.stdout.is_empty());
}

/// Each command's line in `berc --help` carries its own about text
#[test]
fn help_lists_each_command_with_its_about() {
    let out = berc(&["--help"]);
    assert!(out.status.success());
    let help = String::from_utf8(out.stdout).unwrap();
    let commands = help
        .split_once("Commands:\n")
        .and_then(|(_, rest)| rest.split_once("\n\n"))
        .expect("a Commands section")
        .0;
    let about: Vec<(&str, &str)> = commands
        .lines()
        .map(|l| {
            let l = l.trim_start();
            l.split_once(' ').map_or((l, ""), |(n, a)| (n, a.trim()))
        })
        .collect();
    let expected = [
        ("check", "Run the checks on a design, for CI"),
        ("waive", "Accept a finding for this project"),
        ("explain", "Explain a check of the catalogue"),
        ("place-fields", "Move symbol fields that overlap something"),
        ("arrange", "Propose a placement of a sheet's blocks"),
        ("probe-access", "Where a probe reaches each net of a board"),
        ("net", "Where a net goes: its names, its pins"),
        ("part", "A part's value, MPNs, footprint and rails"),
        ("calc", "What the circuits do in figures"),
        ("diff", "Compare two designs"),
        ("checks", "The check catalogue"),
        ("fp", "Footprint review: the review hash of a footprint"),
        (
            "parts",
            "The parts of designs as a list, and the parts snapshot",
        ),
        ("fields", "The display fields of resistors and capacitors"),
        ("usage", "How often each command ran on this PC"),
        (
            "textconv",
            "Print a .kicad_sch, .kicad_pcb or .kicad_pro as sorted",
        ),
        ("help", "Print this message"),
    ];
    assert_eq!(about.len(), expected.len(), "{commands}");
    for ((name, text), (want_name, want_start)) in about.iter().zip(expected) {
        assert_eq!(*name, want_name, "{commands}");
        assert!(text.starts_with(want_start), "{name}: {text:?}");
    }
}

#[test]
fn completion_scripts_for_bash_zsh_and_fish() {
    for shell in ["bash", "zsh", "fish"] {
        let out = Command::new(env!("CARGO_BIN_EXE_berc"))
            .env("BERC_USAGE", "off")
            .env("COMPLETE", shell)
            .output()
            .unwrap();
        assert!(out.status.success(), "{shell}");
        let script = String::from_utf8(out.stdout).unwrap();
        assert!(script.contains("berc"), "{shell}: {script}");
    }
}

/// Text, JSON and the SVG preview of one sheet, and an error for a sheet the design lacks
#[test]
fn arrange_proposes_wires_between_blocks() {
    let sheet = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../test_schematics/sources/draw-58_labels_between_blocks.kicad_sch"
    );
    let out = berc(&["arrange", sheet]);
    assert!(out.status.success(), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        text.contains("4 blocks, 4 nets between them, 4 joins by label as drawn, 0 proposed"),
        "{text}"
    );
    assert!(
        text.contains("net      TX                           1 -> 0  U1, J1"),
        "{text}"
    );
    // U2 has no net to another block: it stays where it is drawn
    assert!(text.contains("  apart    U2\n"), "{text}");
    let out = berc(&["arrange", sheet, "--format", "json"]);
    assert!(out.status.success(), "{out:?}");
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json[0]["sheets"][0]["proposal"]["joins"], 0);
    assert_eq!(json[0]["sheets"][0]["joins"], 4);
    let svg = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("arrange.svg");
    let out = berc(&["arrange", sheet, "--svg", svg.to_str().unwrap()]);
    assert!(out.status.success(), "{out:?}");
    let svg = std::fs::read_to_string(&svg).unwrap();
    assert!(svg.starts_with("<svg "), "{svg}");
    assert_eq!(svg.matches("<polyline ").count(), 4, "{svg}");
    // Each wire named on its line and at both its pins
    assert_eq!(svg.matches(">TX</text>").count(), 3, "{svg}");
    let out = berc(&["arrange", sheet, "--sheet", "nothing"]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("no sheet nothing"), "{stderr}");
}

/// The JSON is the library's types; the text is a table
#[test]
fn probe_access_json_on_a_board() {
    let board = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/small.kicad_pcb"
    );
    let out = berc(&["probe-access", board, "--format", "json"]);
    assert!(out.status.success(), "{out:?}");
    let p: better_erc::probe::ProbeAccess = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(p.schema, better_erc::probe::SCHEMA_VERSION);
    assert_eq!(p.board, "small.kicad_pcb");
    assert_eq!(p.nets.iter().map(|n| n.vias.len()).sum::<usize>(), 1);
    let text = berc(&["probe-access", board]);
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(
        text.contains("/SDA  yes  -       1     R10.1 (top)"),
        "{text}"
    );
}

#[test]
fn probe_access_takes_the_part_settings() {
    let board = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/small.kicad_pcb"
    );
    let out = berc(&[
        "probe-access",
        board,
        "--passive-size-min",
        "0603",
        "--part-pitch-min",
        "1.27",
    ]);
    assert!(out.status.success(), "{out:?}");
    let out = berc(&["probe-access", board, "--passive-size-min", "0403"]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("01005, 0201, 0402"), "{stderr}");
    let help = berc(&["probe-access", "--help"]);
    let help = String::from_utf8(help.stdout).unwrap();
    assert!(help.contains("[default: 0402]"), "{help}");
    assert!(help.contains("[default: 0.65]"), "{help}");
}

#[test]
fn probe_access_without_a_board_fails() {
    let out = berc(&["probe-access", "/nonexistent/dir"]);
    assert_eq!(out.status.code(), Some(2));
}
