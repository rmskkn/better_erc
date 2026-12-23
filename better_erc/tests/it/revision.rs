//! Two revisions of a design compared (VIEW-50).

use better_erc::diff::revision::{Revision, RevisionError, compare};
use better_erc::{OpenOptions, Project};
use std::path::{Path, PathBuf};

fn schematic(name: &str) -> PathBuf {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    sources.join(name).with_extension("kicad_sch")
}

#[test]
fn a_comparison_says_that_it_is_not_there_yet() {
    let main = schematic("rail-1_unpowered_pins");
    let new = Project::open_with(&main, &OpenOptions::default(), &mut |_| {}).unwrap();
    let old = Revision::Path(schematic("i2c-10_non_equal_pull_ups"));
    let answer = compare(&new.imported.design, &main, &old);
    assert_eq!(answer, Err(RevisionError::NotThereYet));
}
