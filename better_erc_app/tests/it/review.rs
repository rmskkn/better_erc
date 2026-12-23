//! The review on a test schematic: 16 nets and 12 parts, so 28 items to review.

use crate::support::{app, copy, options, settle, settle_until, wrong_icons};
use better_erc::review::{ReviewEdit, Standing, Verdict, connections};
use better_erc_app::BetterErcApp;
use better_erc_app::pages::Page;
use better_erc_app::session::{Query, Request};
use better_erc_app::views::{ReviewFilter, ReviewQuery, ReviewRow, ReviewView, Reviewed};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use ve_app::Layout;

const DESIGN: &str = "i2c-11_device_off_on_live_bus";
const NETS: usize = 16;
const PARTS: usize = 12;
/// A schematic with nothing on it
const EMPTY: &str = r#"(kicad_sch (version 20250114) (generator "eeschema") (generator_version "9.0")
(uuid "d0000000-0000-4000-8000-000000000000")
(paper "A4")
(lib_symbols)
(sheet_instances (path "/" (page "1")))
)
"#;

type App = Harness<'static, BetterErcApp>;

fn layout() -> Layout {
    Layout::tabs_of(vec![Box::<ReviewView>::default()])
}

fn open(scratch: &str) -> App {
    open_path(copy(DESIGN, scratch, ""))
}

fn open_path(path: PathBuf) -> App {
    app(options(vec![path], layout))
}

/// The Review page with its panel
fn with_panel(path: PathBuf) -> App {
    let mut options = options(vec![path], layout);
    options.shell = options.shell.slot_panels(true, false);
    let mut h = app(options);
    h.get_all_by_label("Review").next().unwrap().click();
    settle(&mut h);
    assert_eq!(h.state().shell().page(), Page::Review.key());
    h
}

fn review_file(schematic: &Path) -> PathBuf {
    schematic.with_extension("review.toml")
}

fn rows(h: &App, what: Reviewed) -> Vec<ReviewRow> {
    let session = h.state().session();
    let selection = session.workspace().select(&session.focus().scope);
    ReviewQuery { what }.run(&selection)
}

/// The row of a net or part as the view's query answers now
fn row(h: &App, what: Reviewed, name: &str) -> ReviewRow {
    let row = rows(h, what).into_iter().find(|r| r.item.name == name);
    row.expect("an item of the design")
}

/// A verdict for the review file
struct Entry {
    row: ReviewRow,
    verdict: &'static str,
    /// Lines for the comment and whom it is for
    text: &'static str,
    /// Whether the item has other connections now
    is_changed: bool,
}

/// Writes the review file with a fixed day and has the project read again
fn write(h: &mut App, schematic: &Path, entries: &[Entry]) {
    let session = h.state().session().clone();
    let project = entries[0].row.item.item.project.clone();
    let snapshot = session.workspace().snapshot(&project).unwrap();
    let mut text = String::new();
    for entry in entries {
        let item = &entry.row.item.item;
        let now = connections(&snapshot.design, snapshot.resolve(item).unwrap()).unwrap();
        let hash = match entry.is_changed {
            true => "in1:0000",
            false => now.as_str(),
        };
        let (item, verdict, more) = (item.without_project(), entry.verdict, entry.text);
        writeln!(
            text,
            "[[review]]\nitem = \"{item}\"\nverdict = \"{verdict}\"\n{more}\ndate = 2026-12-01\nconnections = \"{hash}\"\n"
        )
        .unwrap();
    }
    std::fs::write(review_file(schematic), text).unwrap();
    session.apply([Request::Reload(project)]);
    let (last, what) = (entries.last().unwrap(), "the verdicts");
    settle_until(h, what, |h| {
        let all = [Reviewed::Nets, Reviewed::Parts].map(|what| rows(h, what));
        let mut all = all.iter().flatten();
        all.any(|r| r.item == last.row.item && r.standing != Standing::Open)
    });
}

/// One net approved, one with a comment, one changed since its verdict, and one part rejected
fn write_some(h: &mut App, schematic: &Path) {
    let entry = |row, verdict, text, is_changed| Entry {
        row,
        verdict,
        text,
        is_changed,
    };
    let entries = [
        entry(row(h, Reviewed::Nets, "/A_SDA"), "approved", "", false),
        entry(
            row(h, Reviewed::Nets, "/A_SCL"),
            "comment",
            "comment = \"Keep it away from the converter\"\naudience = \"layout\"",
            false,
        ),
        entry(row(h, Reviewed::Nets, "/B_SDA"), "approved", "", true),
        entry(
            row(h, Reviewed::Parts, "U2"),
            "rejected",
            "comment = \"Two pins have no net\"",
            false,
        ),
    ];
    write(h, schematic, &entries);
}

fn count(h: &App, what: Reviewed, filter: ReviewFilter) -> usize {
    let rows = rows(h, what);
    rows.iter().filter(|r| filter.shows(r)).count()
}

fn is_off(h: &App, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().is_disabled()
}

fn pick(h: &mut App, what: &str) {
    h.get_by_role_and_label(Role::RadioButton, what).click();
    settle(h);
}

/// Opens an item by its name in the list
fn open_item(h: &mut App, name: &str) {
    h.get_all_by_label(name).next().unwrap().click();
    settle(h);
}

fn type_comment(h: &mut App, text: &str) {
    h.get_by_role_and_label(Role::MultilineTextInput, "Comment")
        .focus();
    h.run();
    h.get_by_role_and_label(Role::MultilineTextInput, "Comment")
        .type_text(text);
    settle(h);
}

fn comment(h: &App) -> String {
    let field = h.get_by_role_and_label(Role::MultilineTextInput, "Comment");
    field.accesskit_node().value().unwrap_or_default()
}

fn is_selected(h: &App, row: &ReviewRow) -> bool {
    h.state().session().focus().selects(&row.members)
}

#[test]
fn the_groups_have_the_items_by_their_verdict() {
    let path = copy(DESIGN, "review-groups", "");
    let mut h = with_panel(path.clone());
    assert_eq!(rows(&h, Reviewed::Nets).len(), NETS);
    assert_eq!(rows(&h, Reviewed::Parts).len(), PARTS);
    assert!(is_off(&h, "Approved") && is_off(&h, "Rejected") && is_off(&h, "Changed since"));
    assert!(!is_off(&h, "To review"));

    write_some(&mut h, &path);
    settle(&mut h);
    // The net with a comment is still to review
    assert_eq!(count(&h, Reviewed::Nets, ReviewFilter::Open), NETS - 2);
    assert_eq!(count(&h, Reviewed::Parts, ReviewFilter::Open), PARTS - 1);
    assert_eq!(count(&h, Reviewed::Nets, ReviewFilter::Approved), 1);
    assert_eq!(count(&h, Reviewed::Nets, ReviewFilter::Changed), 1);
    assert_eq!(count(&h, Reviewed::Parts, ReviewFilter::Rejected), 1);
    h.snapshot("review_panel");

    h.get_by_label("Changed since").click();
    settle(&mut h);
    h.get_by_label("1 of 16");
    h.get_by_label_contains("It was approved on 2026-12-01");
    h.get_by_label("To review").click();
    settle(&mut h);
    h.get_by_label("14 of 16");
    pick(&mut h, "Parts");
    h.get_by_label("11 of 12");
}

#[test]
fn an_item_shows_with_its_verdict_interface_and_findings() {
    let path = copy(DESIGN, "review-page", "");
    let mut h = open_path(path.clone());
    write_some(&mut h, &path);
    open_item(&mut h, "/A_SCL");
    assert!(h.query_all_by_label("I2C SCL").count() > 0);
    h.get_by_label("Pulled up to +3V3 by");
    h.get_by_label("Pins (5)");
    assert_eq!(comment(&h), "Keep it away from the converter");
    assert_eq!(wrong_icons(&mut h), BTreeSet::new());
    h.snapshot("review");
}

#[test]
fn a_file_that_cannot_be_used_leaves_the_verdicts_unknown() {
    let path = copy(DESIGN, "review-unknown", "");
    std::fs::write(review_file(&path), "review = 3").unwrap();
    let mut h = with_panel(path);
    h.get_by_label_contains("The verdicts of i2c-11_device_off_on_live_bus are not known");
    // Unknown is not none: the groups are on
    for group in ["To review", "Changed since", "Approved", "Rejected"] {
        assert!(!is_off(&h, group), "{group}");
    }
    for button in ["Approve", "Reject", "Comment only", "Take back"] {
        assert!(is_off(&h, button), "{button}");
    }
    h.get_by_label("To review").click();
    settle(&mut h);
    h.get_by_label("No net matches the filters");
    h.get_by_label("Clear the filters").click();
    settle(&mut h);
    h.get_by_label("16 of 16");
}

#[test]
fn a_verdict_goes_on_to_the_next_item() {
    let mut h = open("review-next");
    open_item(&mut h, "/A_SDA");
    type_comment(&mut h, "Too long");
    h.get_by_label("Reject").click();
    settle_until(&mut h, "the verdict", |h| {
        ReviewFilter::Rejected.shows(&row(h, Reviewed::Nets, "/A_SDA"))
    });
    settle(&mut h);
    let Standing::Given(review) = row(&h, Reviewed::Nets, "/A_SDA").standing else {
        panic!("the verdict does not hold");
    };
    assert_eq!(review.comment.as_deref(), Some("Too long"));
    let nets = rows(&h, Reviewed::Nets);
    let at = nets.iter().position(|r| r.item.name == "/A_SDA").unwrap();
    assert!(is_selected(&h, &nets[at + 1]));
    assert_eq!(comment(&h), "");

    open_item(&mut h, "/A_SDA");
    assert_eq!(comment(&h), "Too long");
    assert!(is_off(&h, "Reject") && !is_off(&h, "Approve"));
    h.get_by_label("Take back").click();
    settle_until(&mut h, "the end of the verdict", |h| {
        row(h, Reviewed::Nets, "/A_SDA").standing == Standing::Open
    });
    settle(&mut h);
    assert!(is_selected(&h, &nets[at]), "it stays open");
    assert!(is_off(&h, "Take back"));
}

#[test]
fn a_double_click_gives_one_verdict() {
    let options = options(vec![copy(DESIGN, "review-double", "")], layout);
    // So short a step that both clicks are one double click, however long the write takes
    let mut h: App = Harness::builder()
        .with_size(egui::vec2(1300.0, 800.0))
        .with_step_dt(1e-6)
        .wgpu()
        .build_eframe(|cc| BetterErcApp::new(cc, options));
    let session = h.state().session().clone();
    let is_given = |r: &ReviewRow| ReviewFilter::Approved.shows(r);
    let wait = |h: &mut App, is_done: &dyn Fn(&App) -> bool| {
        let start = Instant::now();
        while !is_done(h) {
            assert!(start.elapsed() < Duration::from_secs(60));
            std::thread::sleep(Duration::from_millis(5));
            assert!(session.workspace().wait_idle(Duration::from_secs(60)));
            h.run_steps(2);
            assert!(session.wait_answers(Duration::from_secs(60)));
            h.run_steps(2);
        }
    };
    wait(&mut h, &|h| h.query_by_label("Approve").is_some());
    let nets = rows(&h, Reviewed::Nets);
    h.get_by_label("Approve").click();
    h.run_steps(2);
    wait(&mut h, &|h| is_selected(h, &nets[1]));
    h.get_by_label("Approve").click();
    h.run_steps(2);
    // A verdict by another way after it shows that the click had its time
    let part = row(&h, Reviewed::Parts, "U2").item.item;
    let give = ReviewEdit::Give {
        item: part.clone(),
        verdict: Verdict::Approved,
        comment: None,
        audience: None,
    };
    session.apply([Request::Review(part.project, vec![give])]);
    wait(&mut h, &|h| is_given(&row(h, Reviewed::Parts, "U2")));
    let given = rows(&h, Reviewed::Nets);
    assert_eq!(given.iter().filter(|r| is_given(r)).count(), 1);
}

/// Two writes at once would leave either verdict
#[test]
fn a_reject_right_after_an_approve_does_not_race_it() {
    let mut h = open("review-writing");
    for (turn, name) in ["/A_SCL", "/A_SDA", "/B_SCL", "/B_SDA", "GND", "+3V3"]
        .into_iter()
        .enumerate()
    {
        open_item(&mut h, name);
        h.get_by_label("Approve").click();
        h.run_steps(2);
        // Off until the write ends; by then the next item is open, and this rejects that one
        h.get_by_label("Reject").click();
        h.run_steps(2);
        settle_until(&mut h, "the verdict", |h| {
            row(h, Reviewed::Nets, name).standing != Standing::Open
        });
        // A verdict on a part shows that what was asked for before it is written
        let parts = rows(&h, Reviewed::Parts);
        let part = parts[turn].item.item.clone();
        let give = ReviewEdit::Give {
            item: part.clone(),
            verdict: Verdict::Approved,
            comment: None,
            audience: None,
        };
        let session = h.state().session().clone();
        session.apply([Request::Review(part.project, vec![give])]);
        settle_until(&mut h, "the part's verdict", |h| {
            ReviewFilter::Approved.shows(&rows(h, Reviewed::Parts)[turn])
        });
        let net = row(&h, Reviewed::Nets, name);
        assert!(ReviewFilter::Approved.shows(&net), "{name}: {net:?}");
    }
}

/// The names of the list that are in sight and how high they are
fn names_in_list(h: &App) -> Vec<(i32, String)> {
    let names: Vec<String> = rows(h, Reviewed::Nets)
        .into_iter()
        .map(|r| r.item.name)
        .collect();
    let labels = h.get_all_by_role(Role::Label);
    let mut found: Vec<(i32, String)> = labels
        .filter(|l| l.rect().left() < 200.0)
        .filter_map(|l| Some((l.rect().top().round() as i32, l.value()?)))
        .filter(|(_, text)| names.contains(text))
        .collect();
    found.sort();
    found
}

/// The app with room for a few rows only
fn open_low(scratch: &str) -> App {
    let mut h = open(scratch);
    h.set_size(egui::vec2(1300.0, 300.0));
    settle(&mut h);
    let all = rows(&h, Reviewed::Nets).len();
    assert!(names_in_list(&h).len() < all, "every row is in sight");
    h
}

/// Opens the first net and scrolls the list to its end, so that the first two are out of sight
fn scroll_away(h: &mut App) {
    let nets = rows(h, Reviewed::Nets);
    open_item(h, &nets[0].item.name);
    let (top, _) = names_in_list(h)[1];
    h.hover_at(egui::pos2(100.0, top as f32));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -900.0),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    // A tooltip would be among the labels
    h.remove_cursor();
    settle(h);
    assert!(!is_in_sight(h, &nets[0]) && !is_in_sight(h, &nets[1]));
}

fn is_in_sight(h: &App, net: &ReviewRow) -> bool {
    names_in_list(h).iter().any(|(_, n)| *n == net.item.name)
}

/// The first selected net is out of sight above: the list would scroll up to it
#[test]
fn a_click_in_the_list_leaves_it_in_place() {
    let mut h = open_low("review-click");
    scroll_away(&mut h);
    let before = names_in_list(&h);
    let (_, name) = before[before.len() / 2].clone();
    let label = h.get_all_by_label(&name).next().unwrap();
    label.click_modifiers(egui::Modifiers::COMMAND);
    h.remove_cursor();
    settle(&mut h);
    assert!(is_selected(&h, &row(&h, Reviewed::Nets, &name)));
    assert_eq!(names_in_list(&h), before);
}

#[test]
fn the_list_scrolls_to_what_the_page_opens_by_itself() {
    for button in ["Next", "Approve"] {
        let mut h = open_low(&format!("review-scroll-{button}"));
        let nets = rows(&h, Reviewed::Nets);
        scroll_away(&mut h);
        h.get_by_label(button).click();
        settle_until(&mut h, "the next item", |h| is_selected(h, &nets[1]));
        settle(&mut h);
        assert!(is_in_sight(&h, &nets[1]), "{button}");
    }
}

#[test]
fn a_ctrl_click_on_a_name_opens_nothing() {
    let mut h = open("review-ctrl");
    open_item(&mut h, "/B_SCL");
    type_comment(&mut h, "Of /B_SCL");
    let name = h.get_all_by_label("/A_SCL").next().unwrap();
    name.click_modifiers(egui::Modifiers::COMMAND);
    settle(&mut h);
    let [a, b] = ["/A_SCL", "/B_SCL"].map(|name| row(&h, Reviewed::Nets, name));
    assert!(is_selected(&h, &a) && is_selected(&h, &b));
    assert_eq!(comment(&h), "Of /B_SCL", "/B_SCL stays open");
}

#[test]
fn a_text_that_was_deleted_again_hides_no_comment_of_the_file() {
    let path = copy(DESIGN, "review-emptied", "");
    let mut h = open_path(path.clone());
    open_item(&mut h, "/A_SCL");
    type_comment(&mut h, "x");
    h.key_press(egui::Key::Backspace);
    settle(&mut h);
    assert_eq!(comment(&h), "");
    write_some(&mut h, &path);
    settle(&mut h);
    assert_eq!(comment(&h), "Keep it away from the converter");
}

#[test]
fn a_comment_needs_a_text_and_stays_on_the_item() {
    let mut h = open("review-comment");
    open_item(&mut h, "/B_SCL");
    assert!(is_off(&h, "Comment only"));
    type_comment(&mut h, "Where is the test point?");
    h.get_by_label("Comment only").click();
    settle_until(&mut h, "the comment", |h| {
        row(h, Reviewed::Nets, "/B_SCL").standing != Standing::Open
    });
    settle(&mut h);
    let net = row(&h, Reviewed::Nets, "/B_SCL");
    assert!(ReviewFilter::Open.shows(&net) && is_selected(&h, &net));
}

#[test]
fn a_refused_verdict_says_why_and_keeps_the_text() {
    let path = copy(DESIGN, "review-refused", "");
    let mut h = open_path(path.clone());
    open_item(&mut h, "/A_SDA");
    type_comment(&mut h, "Too long");
    // Broken by another program after it was read
    std::fs::write(review_file(&path), "review = 3").unwrap();
    h.get_by_label("Approve").click();
    settle_until(&mut h, "the refusal", |h| {
        h.query_all_by_label_contains("not a review file").count() > 0
    });
    let net = row(&h, Reviewed::Nets, "/A_SDA");
    assert!(is_selected(&h, &net));
    assert_eq!(comment(&h), "Too long");
    assert_eq!(
        std::fs::read_to_string(review_file(&path)).unwrap(),
        "review = 3"
    );
}

/// The files stay as they are after the refusal: only the reload tells the page that the write is over
#[cfg(unix)]
#[test]
fn the_buttons_come_back_after_a_refused_write() {
    use std::os::unix::fs::PermissionsExt;
    let path = copy(DESIGN, "review-read-only", "");
    let mut h = open_path(path.clone());
    open_item(&mut h, "/A_SDA");
    let dir = path.parent().unwrap();
    let set_mode = |mode| {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    set_mode(0o555);
    h.get_by_label("Approve").click();
    h.run_steps(2);
    assert!(is_off(&h, "Approve") && is_off(&h, "Reject"));
    settle_until(&mut h, "the buttons", |h| !is_off(h, "Approve"));
    set_mode(0o755);
    assert!(!review_file(&path).exists());
    let net = row(&h, Reviewed::Nets, "/A_SDA");
    assert_eq!(net.standing, Standing::Open);
}

#[test]
fn the_steps_go_through_the_list() {
    let mut h = open("review-steps");
    let nets = rows(&h, Reviewed::Nets);
    assert!(is_off(&h, "Previous"));
    h.get_by_label("Next").click();
    settle(&mut h);
    assert!(is_selected(&h, &nets[1]));
    h.get_by_label("Previous").click();
    settle(&mut h);
    assert!(is_selected(&h, &nets[0]));
}

#[test]
fn a_reviewed_kind_leads_to_the_other() {
    let path = copy(DESIGN, "review-done", "");
    let mut h = open_path(path.clone());
    let entries = rows(&h, Reviewed::Nets).into_iter().map(|row| Entry {
        row,
        verdict: "approved",
        text: "",
        is_changed: false,
    });
    let entries: Vec<Entry> = entries.collect();
    write(&mut h, &path, &entries);
    let session = h.state().session().clone();
    let scope = session.focus().scope;
    session.apply([Request::Filter(scope, ReviewFilter::Open.into())]);
    settle(&mut h);
    h.get_by_label("Every net has a verdict");
    h.get_by_label_contains("12 parts are still to review");
    h.get_by_label("Review the parts").click();
    settle(&mut h);
    h.get_by_label("12 of 12");
}

#[test]
fn a_changed_net_is_not_said_to_have_a_verdict() {
    let path = copy(DESIGN, "review-changed", "");
    let mut h = open_path(path.clone());
    let entries = rows(&h, Reviewed::Nets).into_iter().map(|row| Entry {
        is_changed: row.item.name == "/A_SCL",
        row,
        verdict: "approved",
        text: "",
    });
    let entries: Vec<Entry> = entries.collect();
    write(&mut h, &path, &entries);
    let session = h.state().session().clone();
    let scope = session.focus().scope;
    session.apply([Request::Filter(scope, ReviewFilter::Open.into())]);
    settle(&mut h);
    h.get_by_label("1 net changed since its verdict");
    assert!(h.query_by_label("Every net has a verdict").is_none());
    h.get_by_label("Review what changed").click();
    settle(&mut h);
    h.get_by_label("1 of 16");
}

#[test]
fn an_empty_design_has_nothing_to_review() {
    let path = copy(DESIGN, "review-empty", "");
    std::fs::write(&path, EMPTY).unwrap();
    let mut h = with_panel(path);
    for group in ["To review", "Changed since", "Approved", "Rejected"] {
        assert!(is_off(&h, group), "{group}");
    }
    h.get_by_label("No nets");
    pick(&mut h, "Parts");
    h.get_by_label("No parts");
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

#[test]
fn the_open_item_counts_what_the_list_counts() {
    let mut h = open("review-counts");
    for (what, tab) in [(Reviewed::Nets, "Nets"), (Reviewed::Parts, "Parts")] {
        for row in rows(&h, what) {
            let count = row.findings.unwrap();
            let all = [count.errors, count.warnings, count.suggestions, count.infos];
            let counted: usize = all.iter().sum();
            if counted == 0 {
                continue;
            }
            pick(&mut h, tab);
            open_item(&mut h, &row.item.name);
            let title = format!("Findings ({counted})");
            assert!(
                h.query_by_label_contains(&title).is_some(),
                "{}: {title}",
                row.item.name
            );
        }
    }
    pick(&mut h, "Nets");
    open_item(&mut h, "/A_SCL");
    h.get_by_label("leads to");
    h.get_by_label_contains("Also named in (1)");
}
