//! DC-DC converters (RPT-3, RPT-4)

use erc_calc::test_support::Bench;

#[test]
fn an_empty_board_has_no_entries_and_says_why() {
    let answer = Bench::new().build().run("dcdc", &[]);
    assert!(answer.entries.is_empty());
    assert!(!answer.notes.is_empty());
}
