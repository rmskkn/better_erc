//! The Compare page (VIEW-50): the open design against another revision of it.

use crate::support::{app, options, schematic};
use better_erc::diff::revision::{Revision, RevisionError};
use better_erc_app::session::Query;
use better_erc_app::views::{CompareQuery, CompareView};
use egui_kittest::kittest::Queryable;
use ve_app::Layout;

const DESIGN: &str = "i2c-11_device_off_on_live_bus";
const OTHER: &str = "i2c-10_non_equal_pull_ups";

#[test]
fn the_page_says_that_it_is_not_there_yet() {
    let h = app(options(vec![schematic(DESIGN)], || {
        Layout::tabs_of(vec![Box::<CompareView>::default()])
    }));
    h.get_by_label("The comparison is not there yet");

    let session = h.state().session();
    let selection = session.workspace().select(&session.focus().scope);
    let old = Revision::Path(schematic(OTHER));
    let answer = CompareQuery { old }.run(&selection);
    assert_eq!(answer, Some(Err(RevisionError::NotThereYet)));
}
