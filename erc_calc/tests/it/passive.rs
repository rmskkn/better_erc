//! Passive calculators (RPT-26)

use erc_calc::test_support::Bench;

#[test]
fn an_empty_board_has_no_entries_and_says_why() {
    let answer = Bench::new().build().run("passive", &[]);
    assert!(answer.entries.is_empty());
    assert!(!answer.notes.is_empty());
}
