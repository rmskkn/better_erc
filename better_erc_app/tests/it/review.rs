//! The Review page (VIEW-17) and the verdicts a view gives.

use crate::support::{app, copy, options, settle, settle_until};
use better_erc::review::{ReviewEdit, Standing, Verdict};
use better_erc_app::BetterErcApp;
use better_erc_app::session::{Query, Request};
use better_erc_app::views::{ReviewFilter, ReviewQuery, ReviewRow, ReviewView, Reviewed};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ve_app::Layout;

const DESIGN: &str = "i2c-11_device_off_on_live_bus";

fn open(scratch: &str) -> Harness<'static, BetterErcApp> {
    let path = copy(DESIGN, scratch, "");
    app(options(vec![path], || {
        Layout::tabs_of(vec![Box::<ReviewView>::default()])
    }))
}

/// The row of a net or part as the view's query answers now
fn row(h: &Harness<'static, BetterErcApp>, what: Reviewed, name: &str) -> ReviewRow {
    let session = h.state().session();
    let selection = session.workspace().select(&session.focus().scope);
    let rows = ReviewQuery { what }.run(&selection);
    let row = rows.into_iter().find(|r| r.item.name == name);
    row.expect("an item of the design")
}

#[test]
fn the_page_says_that_it_is_not_there_yet() {
    let h = open("review-empty");
    h.get_by_label("The review is not there yet");
}

#[test]
fn a_verdict_shows_when_the_file_is_written_and_read_again() {
    let mut h = open("review-verdict");
    let net = row(&h, Reviewed::Nets, "/A_SDA");
    assert_eq!(net.standing, Standing::Open);
    assert!(ReviewFilter::Open.shows(&net));

    let session = h.state().session().clone();
    let give = ReviewEdit::Give {
        item: net.item.item.clone(),
        verdict: Verdict::Approved,
        comment: None,
        audience: None,
    };
    let project = net.item.item.project.clone();
    session.apply([Request::Review(project.clone(), vec![give])]);
    settle_until(&mut h, "the verdict", |h| {
        ReviewFilter::Approved.shows(&row(h, Reviewed::Nets, "/A_SDA"))
    });
    let part = row(&h, Reviewed::Parts, "U2");
    assert_eq!(part.standing, Standing::Open);

    let back = ReviewEdit::TakeBack(net.item.item);
    session.apply([Request::Review(project, vec![back])]);
    settle_until(&mut h, "the verdict", |h| {
        row(h, Reviewed::Nets, "/A_SDA").standing == Standing::Open
    });
    settle(&mut h);
}
