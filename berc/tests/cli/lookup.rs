//! `berc net` and `berc part` on `tests/fixtures/lookup`: a divider into an MCU pin, a net through a series
//! resistor and a hierarchical label to a part on another rail, a DNP pull-down. The text and JSON are compared with
//! goldens beside the fixture; `BLESS=1 cargo test -p berc --test cli lookup` rewrites them.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lookup")
}

fn design() -> String {
    fixtures()
        .join("lookup.kicad_sch")
        .to_string_lossy()
        .into_owned()
}

fn berc(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_berc"))
        .env("BERC_USAGE", "off")
        .env("KICAD_CONFIG_HOME", "/nonexistent")
        .env_remove("COMPLETE")
        .env_remove("NO_COLOR")
        .args(args)
        .output()
        .expect("berc runs")
}

/// `out` against the golden `name`, or written to it with BLESS set
fn golden(name: &str, out: &str) {
    let path = fixtures().join(name);
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&path, out).expect("the golden is written");
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(out, expected, "{name} differs; BLESS=1 rewrites it");
}

/// stdout of a run that succeeds, without colour on the pipe
fn shown(args: &[&str]) -> String {
    let out = berc(args);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{args:?}: {stderr}");
    let stdout = String::from_utf8(out.stdout).expect("UTF-8 output");
    assert!(
        !stdout.contains('\x1b'),
        "colour codes on a pipe: {stdout:?}"
    );
    stdout
}

/// stderr of a run that fails with exit code 2
fn refused(args: &[&str]) -> String {
    let out = berc(args);
    assert_eq!(out.status.code(), Some(2), "{args:?}");
    assert!(out.stdout.is_empty());
    String::from_utf8(out.stderr).expect("UTF-8 errors")
}

/// A divider from +5V into an MCU pin: the pull-up and pull-down by name, the ratio and the voltage
#[test]
fn net_with_a_divider() {
    golden(
        "net_vbus_sense.txt",
        &shown(&["net", "VBUS_SENSE", &design()]),
    );
}

/// A hierarchical net two resistors deep: its names on both sheets, the DNP pull-down behind the series resistor,
/// and the hub and the MCU on different rails
#[test]
fn net_across_sheets_and_rails() {
    let text = shown(&["net", "hub_en", &design(), "--depth", "2"]);
    golden("net_hub_en.txt", &text);
    let json = shown(&["net", "/HUB_EN", &design(), "--depth", "2", "--json"]);
    golden("net_hub_en.json", &json);
    let report: serde_json::Value = serde_json::from_str(&json).expect("JSON");
    assert_eq!(report["cross_rail"], true);
}

/// A pin names its net, by number or by name
#[test]
fn net_by_pin() {
    let by_number = shown(&["net", "U1.3", &design(), "--depth", "0"]);
    golden("net_u1_3.txt", &by_number);
    let by_name = shown(&["net", "u1.pa0", &design(), "--depth", "0"]);
    assert_eq!(by_name, by_number);
    let stderr = refused(&["net", "U1.PB9", &design()]);
    assert_eq!(
        stderr,
        "berc: error: U1 has no pin PB9; its pins: 1, 2, 3, 4\n"
    );
}

/// A name several nets match lists them all; a name none matches says so
#[test]
fn net_ambiguous_or_missing() {
    let stderr = refused(&["net", "HUB", &design()]);
    assert_eq!(
        stderr,
        "berc: error: HUB matches 3 of them; name one:\n  +3V3_HUB (2 pins)\n  /HUB_EN (3 pins)\n  \
         /HUB_EN_S (3 pins)\n"
    );
    let stderr = refused(&["net", "NOPE", &design()]);
    assert_eq!(stderr, "berc: error: no net matches NOPE\n");
}

/// A part's pins with their nets and the nets' other ends, all and by pattern
#[test]
fn part_pins() {
    golden("part_u1.txt", &shown(&["part", "u1", &design()]));
    golden(
        "part_u1_pa.txt",
        &shown(&["part", "U1", &design(), "--pins", "PA*"]),
    );
    let json = shown(&["part", "R4", &design(), "--format", "json"]);
    let report: serde_json::Value = serde_json::from_str(&json).expect("JSON");
    assert_eq!(report["dnp"], true);
    assert_eq!(report["pins"][0]["others"][0], "U1.4");
    let stderr = refused(&["part", "R", &design()]);
    assert!(
        stderr.starts_with("berc: error: R matches 4 of them"),
        "{stderr}"
    );
}

/// Completion offers the nets and parts of the design named after the cursor
#[test]
fn completion_offers_nets_and_parts() {
    let complete = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_berc"))
            .env("BERC_USAGE", "off")
            .env("COMPLETE", "bash")
            .env("_CLAP_COMPLETE_INDEX", "2")
            .env("_CLAP_COMPLETE_COMP_TYPE", "9")
            .env("_CLAP_COMPLETE_SPACE", "true")
            .arg("--")
            .arg("berc")
            .args(args)
            .output()
            .expect("berc runs");
        String::from_utf8(out.stdout).expect("UTF-8")
    };
    let nets = complete(&["net", "VBUS", &design()]);
    assert_eq!(nets.trim(), "VBUS_SENSE");
    let nets = complete(&["net", "/HUB", &design()]);
    assert_eq!(
        nets.split_whitespace().collect::<Vec<_>>(),
        ["/HUB_EN", "/HUB_EN_S"]
    );
    let parts = complete(&["part", "R", &design()]);
    assert!(parts.contains("R4"), "{parts}");
}

/// `--sch` writes the excerpt of the drawing, one crop on each sheet the net is on, and names the file last
#[test]
fn net_drawn() {
    let svg = Path::new(env!("CARGO_TARGET_TMPDIR")).join("lookup-hub_en.svg");
    let _ = std::fs::remove_file(&svg);
    let arg = format!("--sch={}", svg.display());
    let text = shown(&["net", "HUB_EN", &design(), &arg]);
    assert!(
        text.ends_with(&format!("\ndrawing  {}\n", svg.display())),
        "{text}"
    );
    let drawn = std::fs::read_to_string(&svg).expect("the excerpt is written");
    assert!(drawn.contains(">/ (lookup.kicad_sch)<"), "{drawn}");
    assert!(drawn.contains(">/Hub/ (hub.kicad_sch)<"), "{drawn}");
    golden("net_hub_en.svg", &drawn);
}
