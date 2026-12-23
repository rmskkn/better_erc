//! Two revisions of a design compared (VIEW-50).

use better_erc::Project;
use better_erc::diff::revision::{
    BomChange, DesignDiff, FieldChange, PartChange, PartChangeKind, Revision, RevisionError,
    compare,
};
use std::path::{Path, PathBuf};
use std::process::Command;

fn schematic(name: &str) -> String {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    std::fs::read_to_string(sources.join(name).with_extension("kicad_sch")).unwrap()
}

/// A fresh directory
fn dir(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("revision-{test}"));
    // Left by an earlier run
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `text` with each pair's first text, which must be there, replaced by its second
fn edited(text: &str, edits: &[(&str, &str)]) -> String {
    let mut text = text.to_owned();
    for (from, to) in edits {
        assert!(text.contains(from), "{from}");
        text = text.replace(from, to);
    }
    text
}

/// The design at `main` against `old`
fn against(main: &Path, old: &Revision) -> Result<DesignDiff, RevisionError> {
    let new = Project::open(main).unwrap();
    compare(&new.imported.design, main, old)
}

/// The test schematic `name` against itself with `edits`, two files
fn after_edits(test: &str, name: &str, edits: &[(&str, &str)]) -> DesignDiff {
    let dir = dir(test);
    let (old, new) = (dir.join("old.kicad_sch"), dir.join("new.kicad_sch"));
    let text = schematic(name);
    std::fs::write(&old, &text).unwrap();
    std::fs::write(&new, edited(&text, edits)).unwrap();
    against(&new, &Revision::Path(old)).unwrap()
}

fn fields(designator: &str, changes: &[(&str, Option<&str>, Option<&str>)]) -> PartChange {
    let change = |(field, was, now): &(&str, Option<&str>, Option<&str>)| FieldChange {
        field: (*field).to_owned(),
        was: was.map(str::to_owned),
        now: now.map(str::to_owned),
    };
    PartChange {
        designator: designator.to_owned(),
        kind: PartChangeKind::Fields(changes.iter().map(change).collect()),
    }
}

fn part(designator: &str, kind: PartChangeKind) -> PartChange {
    PartChange {
        designator: designator.to_owned(),
        kind,
    }
}

fn line(line: &str, was: &[&str], now: &[&str]) -> BomChange {
    let owned = |side: &[&str]| side.iter().map(|d| (*d).to_owned()).collect();
    BomChange {
        line: line.to_owned(),
        was: owned(was),
        now: owned(now),
    }
}

#[test]
fn the_same_design_has_no_changes() {
    let diff = after_edits("same", "rail-1_unpowered_pins", &[]);
    assert!(diff.nets.is_empty(), "{:?}", diff.nets);
    assert!(diff.nets.same > 0);
    assert_eq!(diff.parts, []);
    assert_eq!(diff.bom, []);
}

#[test]
fn parts_and_bom_lines_that_changed_are_listed() {
    let diff = after_edits(
        "parts",
        "bom-14_mpn",
        &[
            ("\"10k\" (at 30.75 41 0)", "\"22k\" (at 30.75 41 0)"),
            ("RC0402FR-0710KL", "RC0402JR-0710KL"),
            // R3 is the one part that is not fitted
            ("(dnp yes)", "(dnp no)"),
            ("\"TP1\"", "\"TP2\""),
        ],
    );
    let expected = [
        fields("R1", &[("Value", Some("10k"), Some("22k"))]),
        fields(
            "R2",
            &[("MPN", Some("RC0402FR-0710KL"), Some("RC0402JR-0710KL"))],
        ),
        fields("R3", &[("DNP", Some("yes"), Some("no"))]),
        part("TP1", PartChangeKind::Removed),
        part("TP2", PartChangeKind::Added),
    ];
    assert_eq!(diff.parts, expected);
    // The line of the test points has one part in both
    let expected = [
        line("4k7, R_0402_1005Metric", &[], &["R3"]),
        line("10k, R_0402_1005Metric", &["R1"], &[]),
        line("22k, R_0402_1005Metric", &[], &["R1"]),
        line("RC0402FR-0710KL", &["R2"], &[]),
        line("RC0402JR-0710KL", &[], &["R2"]),
    ];
    assert_eq!(diff.bom, expected);
}

#[test]
fn a_field_that_was_empty_is_new() {
    let diff = after_edits(
        "empty",
        "bom-14_mpn",
        &[("\"MPN\" \"\"", "\"MPN\" \"CL05B104KO5NNNC\"")],
    );
    let expected = [fields("C1", &[("MPN", None, Some("CL05B104KO5NNNC"))])];
    assert_eq!(diff.parts, expected);
    let expected = [
        line("100n, C_0402_1005Metric", &["C1"], &[]),
        line("CL05B104KO5NNNC", &[], &["C1"]),
    ];
    assert_eq!(diff.bom, expected);
}

#[test]
fn a_change_in_a_variant_is_a_change_of_the_part() {
    let from = "(reference \"R7\") (unit 1) (variant (name \"Lite\") (field (name \"Value\") (value \"22k\"))";
    let to = from.replace("22k", "33k");
    let diff = after_edits("variant", "bom-13_variant_flags", &[(from, to.as_str())]);
    let change = ("Value (variant Lite)", Some("22k"), Some("33k"));
    assert_eq!(diff.parts, [fields("R7", &[change])]);
    // The base design orders the same parts
    assert_eq!(diff.bom, []);
}

#[test]
fn parts_before_annotation_pair_by_what_they_are() {
    // The two capacitors swap their values: as `C?` they are the same two parts
    let dir = dir("unannotated");
    let (old, new) = (dir.join("old.kicad_sch"), dir.join("new.kicad_sch"));
    let text = edited(
        &schematic("rail-1_unpowered_pins"),
        &[("\"C1\"", "\"C?\""), ("\"C2\"", "\"C?\"")],
    );
    let first = "\"100n\" (at 99.75 51.75 0)";
    let second = "\"100n\" (at 196.25 87.25 0)";
    let one = edited(&text, &[(first, "\"1u\" (at 99.75 51.75 0)")]);
    let other = edited(&text, &[(second, "\"1u\" (at 196.25 87.25 0)")]);
    std::fs::write(&old, one).unwrap();
    std::fs::write(&new, other).unwrap();
    let diff = against(&new, &Revision::Path(old)).unwrap();
    assert_eq!(diff.parts, []);
    assert_eq!(diff.bom, []);
}

#[test]
fn nets_are_compared_by_their_pins() {
    let diff = after_edits(
        "nets",
        "rail-1_unpowered_pins",
        &[("\"VDD_EN\"", "\"VDD_ON\""), ("\"C2\"", "\"C9\"")],
    );
    let renamed = ("/VDD_EN".to_owned(), "/VDD_ON".to_owned());
    assert_eq!(diff.nets.renamed, [renamed]);
    // C2 was between the filtered rail and ground, now C9 is
    for (nets, has, lacks) in [
        (&diff.nets.only_a, "C2", "C9"),
        (&diff.nets.only_b, "C9", "C2"),
    ] {
        let names: Vec<&str> = nets.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["+3V3_FLT", "GND"]);
        for (name, pins) in nets {
            let of = |part: &str| pins.iter().any(|p| p.starts_with(&format!("{part}.")));
            assert!(of(has) && !of(lacks), "{name}: {pins:?}");
        }
    }
}

/// Runs git in `dir`, away from the repository a hook that runs the tests may name
fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .expect("git starts");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "git {args:?}: {said}");
}

/// A repository with the design in `hw/`: the tag `first` has a C1 of 100n, the last commit one of 220n, the
/// working tree one of 330n. Gives the main file.
fn repository(test: &str) -> PathBuf {
    let root = dir(test);
    let hw = root.join("hw");
    std::fs::create_dir(&hw).unwrap();
    let main = hw.join("board.kicad_sch");
    let with = |value: &str| {
        let value = format!("\"{value}\" (at 99.75 51.75 0)");
        let text = schematic("rail-1_unpowered_pins");
        let text = edited(&text, &[("\"100n\" (at 99.75 51.75 0)", value.as_str())]);
        std::fs::write(&main, text).unwrap();
    };
    git(&root, &["init", "--quiet"]);
    with("100n");
    git(&root, &["add", "."]);
    git(&root, &["commit", "--quiet", "-m", "first"]);
    git(&root, &["tag", "first"]);
    with("220n");
    git(&root, &["commit", "--quiet", "-a", "-m", "second"]);
    with("330n");
    main
}

#[test]
fn a_git_revision_is_read_without_touching_the_files() {
    let main = repository("git");
    let before = std::fs::read(&main).unwrap();
    for (revision, was) in [("first", "100n"), ("HEAD~1", "100n"), ("HEAD", "220n")] {
        let diff = against(&main, &Revision::Git(revision.to_owned())).unwrap();
        let expected = [fields("C1", &[("Value", Some(was), Some("330n"))])];
        assert_eq!(diff.parts, expected, "{revision}");
        assert!(diff.nets.is_empty(), "{revision}: {:?}", diff.nets);
    }
    assert_eq!(std::fs::read(&main).unwrap(), before);
}

#[test]
fn a_design_older_than_its_project_file_is_its_schematic() {
    let main = repository("project-file");
    let new = Project::open(&main).unwrap();
    let project = main.with_extension("kicad_pro");
    let old = Revision::Git("first".to_owned());
    let diff = compare(&new.imported.design, &project, &old).unwrap();
    let expected = [fields("C1", &[("Value", Some("100n"), Some("330n"))])];
    assert_eq!(diff.parts, expected);
}

#[test]
fn a_revision_that_cannot_be_read_says_why() {
    let main = repository("refused");
    for name in ["no-such-tag", "--all", ""] {
        let refused = against(&main, &Revision::Git(name.to_owned()));
        assert_eq!(refused, Err(RevisionError::NoSuchRevision(name.to_owned())));
    }

    // A design that no commit has
    let added = main.with_file_name("added.kicad_sch");
    std::fs::copy(&main, &added).unwrap();
    let refused = against(&added, &Revision::Git("HEAD".to_owned()));
    let expected = RevisionError::NotInRevision {
        file: "added.kicad_sch".to_owned(),
        revision: "HEAD".to_owned(),
    };
    assert_eq!(refused, Err(expected));

    let missing = main.with_file_name("missing.kicad_sch");
    let refused = against(&main, &Revision::Path(missing));
    let Err(RevisionError::Open(why)) = refused else {
        panic!("{refused:?}");
    };
    assert!(why.contains("missing.kicad_sch"), "{why}");
}

#[test]
fn a_broken_file_in_a_revision_is_named() {
    let main = repository("broken");
    let text = std::fs::read(&main).unwrap();
    std::fs::write(&main, "(kicad_sch (version").unwrap();
    git(
        main.parent().unwrap(),
        &["commit", "--quiet", "-a", "-m", "broken"],
    );
    std::fs::write(&main, text).unwrap();
    let refused = against(&main, &Revision::Git("HEAD".to_owned()));
    let Err(RevisionError::Import { revision, error }) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(revision, "HEAD");
    assert!(error.to_string().contains("board.kicad_sch"), "{error}");
}

#[test]
fn a_sheet_that_no_commit_has_is_unknown_not_added() {
    let root = dir("sheet");
    let name = "dec-7_caps_per_sheet";
    let sheet = format!("{name}_sensors.kicad_sch");
    let main = root.join(format!("{name}.kicad_sch"));
    std::fs::write(&main, schematic(&format!("{name}/{name}"))).unwrap();
    std::fs::write(
        root.join(&sheet),
        schematic(&format!("{name}/{name}_sensors")),
    )
    .unwrap();
    git(&root, &["init", "--quiet"]);
    git(&root, &["add", main.to_str().unwrap()]);
    git(&root, &["commit", "--quiet", "-m", "without the sheet"]);
    let refused = against(&main, &Revision::Git("HEAD".to_owned()));
    let Err(RevisionError::SheetNotRead { sheet: named, .. }) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(named, sheet);

    git(&root, &["add", "."]);
    git(&root, &["commit", "--quiet", "-m", "with the sheet"]);
    let diff = against(&main, &Revision::Git("HEAD".to_owned())).unwrap();
    assert!(diff.nets.is_empty(), "{:?}", diff.nets);
    assert_eq!(diff.parts, []);
}

#[test]
fn placements_alone_are_not_a_design_without_parts() {
    let dir = dir("placements");
    let main = dir.join("board.kicad_sch");
    std::fs::write(&main, schematic("rail-1_unpowered_pins")).unwrap();
    let placed = dir.join("pos.csv");
    let text = "Ref,Val,Package,PosX,PosY,Rot,Side\nC1,100n,C_0402,1.0,2.0,0,top\n";
    std::fs::write(&placed, text).unwrap();
    let refused = against(&main, &Revision::Path(placed.clone()));
    let expected = RevisionError::NoParts(placed.display().to_string());
    assert_eq!(refused, Err(expected));
    let refused = against(&placed, &Revision::Path(main));
    let expected = RevisionError::NoParts(placed.display().to_string());
    assert_eq!(refused, Err(expected));
}
