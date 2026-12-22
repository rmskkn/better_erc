//! Which database entry the parts of a design get

use super::{Fields, Part, design, schematic};
use erc_model::View;
use erc_parts::db::{BoardParts, ProjectParts};
use std::collections::BTreeMap;

fn part<'a>(reference: &'a str, fields: Fields<'a>) -> Part<'a> {
    Part {
        reference,
        fields,
        dnp: false,
        variants: &[],
    }
}

/// The entry of each part that has one, by reference
fn entries(parts: &[Part], project: &ProjectParts) -> (BTreeMap<String, String>, Vec<String>) {
    let design = design(&schematic(parts));
    let board = &design.boards[0];
    let found = BoardParts::of(View::base(board), project);
    let entries = found
        .entries
        .iter()
        .map(|(id, e)| (board.part(*id).designator.clone(), e.entry.clone()))
        .collect();
    let errors = found.errors.iter().map(ToString::to_string).collect();
    (entries, errors)
}

fn owned(expected: &[(&str, &str)]) -> BTreeMap<String, String> {
    expected
        .iter()
        .map(|(r, e)| ((*r).to_owned(), (*e).to_owned()))
        .collect()
}

#[test]
fn entries_by_mpn_of_fitted_parts() {
    let dnp = Part {
        dnp: true,
        ..part("R4", &[("Mpn1", "TLV70233DBVR")])
    };
    let (entries, errors) = entries(
        &[
            part("R1", &[("Mpn1", "TLV70233DBVR")]),
            // The first MPN an entry matches
            part("R2", &[("Mpn1", "EX-UNKNOWN"), ("Mpn2", "BSS138BKW,115")]),
            part("R3", &[("Mpn1", "EX-UNKNOWN")]),
            dnp,
        ],
        &ProjectParts::default(),
    );
    assert_eq!(errors, Vec::<String>::new());
    assert_eq!(entries, owned(&[("R1", "TLV702"), ("R2", "BSS138BKW")]));
}

#[test]
fn figures_of_the_matched_variant() {
    let design = design(&schematic(&[part("R1", &[("Mpn1", "TLV70233DBVR")])]));
    let found = BoardParts::of(View::base(&design.boards[0]), &ProjectParts::default());
    let entry = found.entries.values().next().unwrap();
    assert_eq!(entry.file, "builtin:ti/tlv702.toml");
    assert_eq!(entry.data.figures["vout"].typ, Some(3.3));
    assert_eq!(entry.data.figures["vin"].max, Some(5.5));
}

#[test]
fn a_project_file_adds_entries_and_reports_its_mistakes() {
    let project = ProjectParts::from([(
        "own.toml".to_owned(),
        r#"
[docs]
DS1 = "Example"

[[part]]
name = "EX100"
match = ["EX100*"]

[[part]]
name = "EX200"
match = ["EX200*"]
figures.vim = { max = 5.5, doc = "DS1 p. 1" }
"#
        .to_owned(),
    )]);
    let (entries, errors) = entries(
        &[
            part("R1", &[("Mpn1", "EX100A")]),
            part("R2", &[("Mpn1", "EX200A")]),
        ],
        &project,
    );
    assert_eq!(entries, owned(&[("R1", "EX100")]));
    assert_eq!(errors, ["own.toml: part.EX200.figures.vim: unknown figure"]);
}
