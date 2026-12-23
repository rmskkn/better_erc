//! The review of a design, net by net or part by part (VIEW-17). The verdicts are in a file beside the project file
//! ([`better_erc::review`]); [`Request::Review`] gives one.
//!
//! This file has the widget and what it keeps, `panel.rs` the page's panel and its filter, `query.rs` what the view
//! asks, `interface.rs` the interfaces an item is on, `list.rs`, `detail.rs` and `form.rs` the drawing.

mod detail;
mod form;
mod interface;
mod list;
pub(crate) mod panel;
mod query;

pub use panel::ReviewFilter;
pub use query::{ReviewQuery, ReviewRow, Reviewed};

use crate::draw::{self, Filtered, Shown};
use crate::session::{Focus, Request, Session, ViewScope};
use better_erc::review::{ReviewEdit, Standing, Verdict};
use better_erc::workspace::{ItemRef, ProjectName, Scope};
use form::{Draft, Form};
use query::ItemQuery;
use std::collections::BTreeMap;
use std::sync::Arc;
use ve_app::prelude::*;
use ve_theme::props::{Segmented, filter_field, notice};
use ve_theme::split::{Split, SplitState};
use ve_theme::{EmptyAction, EmptyState, Tone, UiExt};

const CLEAR: &str = "clear";
const OTHER: &str = "other";
const CHANGED: &str = "changed";
const FILTER_WIDTH: f32 = 220.0;
/// Narrower than this, the open item goes below the list
const SIDE_BY_SIDE_WIDTH: f32 = 720.0;
/// The list's share of the view
const LIST_SHARE: f32 = 0.56;

/// The nets and parts with their verdicts
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReviewView {
    scope: ViewScope,
    choice: Choice,
    split: SplitState,
    #[serde(skip)]
    kept: Kept,
}

/// Which rows show, besides the page's filter
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Choice {
    what: Reviewed,
    text: String,
}

/// What [`Kept::shown`] was chosen by
type Key = (Choice, Option<ReviewFilter>);

/// What the view keeps between frames, none of it saved
#[derive(Default)]
struct Kept {
    shown: Shown<Vec<ReviewRow>, Key>,
    follow: draw::Follow,
    /// What the rows showed by when `open` was last looked for
    key: Option<Key>,
    /// The item at the right. It stays open when it leaves the filter.
    open: Option<ItemRef>,
    /// The texts that are typed and not given yet
    drafts: BTreeMap<ItemRef, Draft>,
    given: Option<Given>,
    /// The load each project had on screen when a change of its review file was asked for: until a later one, another
    /// change could overtake it
    written: BTreeMap<ProjectName, u64>,
    /// An item that the view opened by itself: the list scrolls to it
    scroll_to: Option<ItemRef>,
}

/// A verdict that was asked for and is not in the rows yet
struct Given {
    item: ItemRef,
    verdict: Verdict,
    draft: Draft,
    /// The item to open once the verdict is written
    next: Option<ItemRef>,
}

/// What a click in the open item asks for
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Give(Verdict),
    TakeBack,
    /// Opens the row at this place in the list and scrolls to it
    Open(usize),
}

/// What the drawing reads
#[derive(Clone, Copy)]
struct Shared<'a> {
    session: &'a Session,
    scope: &'a Scope,
    focus: &'a Focus,
    page: Filtered<'a, ReviewFilter>,
}

#[typetag::serde(name = "review")]
impl Widget for ReviewView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Review"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        let session = Session::of(cx);
        let focus = session.focus();
        let projects = session.workspace().projects();
        let scope = self.scope.of(&focus);
        let filter = session.filters(&scope).review;
        let page = Filtered {
            scope: &scope,
            current: filter.as_ref(),
        };
        let all = Shared {
            session: &session,
            scope: &scope,
            focus: &focus,
            page,
        };

        let mut out = Vec::new();
        ui.push_id(id, |ui| {
            self.toolbar(ui, all, &mut out);
            // After the toolbar, which may have changed what is reviewed
            let what = self.choice.what;
            let rows = session.ask(&scope, &ReviewQuery { what });
            draw::content(
                ui,
                (&projects, &scope),
                (what.many(), &rows),
                &mut out,
                |ui, rows, out| self.show(ui, all, rows, out),
            );
        });
        self.kept.follow.own(&out);
        session.apply(out);
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "The nets and parts of a design one by one, each with its interface, its findings and your \
                    verdict."
                .into(),
            ..FrameSpec::default()
        }
    }
}

impl ReviewView {
    fn toolbar(&mut self, ui: &mut Ui, all: Shared<'_>, out: &mut Vec<Request>) {
        ui.horizontal_wrapped(|ui| {
            Segmented::new(&mut self.choice.what)
                .item(Reviewed::Nets, "Nets", "Review the design net by net")
                .item(Reviewed::Parts, "Parts", "Review the design part by part")
                .id_salt("what")
                .show(ui);
            let size = egui::vec2(FILTER_WIDTH, ui.spacing().interact_size.y);
            ui.allocate_ui(size, |ui| {
                filter_field(
                    ui,
                    &mut self.choice.text,
                    "Filter by name, interface or comment",
                );
            });
            all.page.chip(ui, out);
            draw::scope_picker(ui, &mut self.scope, all.session);
            let what = self.choice.what;
            let rows = all.session.ask(all.scope, &ReviewQuery { what });
            if let Some(rows) = &rows.value {
                let key = (self.choice.clone(), all.page.current.copied());
                let shown = self
                    .kept
                    .shown
                    .rows(rows, &key, |rows, key| rows_shown(rows, key))
                    .len();
                ui.muted_label(format!("{shown} of {}", rows.len()))
                    .on_hover_text(format!(
                        "The {} that show, of those on the projects' own boards in scope",
                        what.many()
                    ));
            }
        });
    }

    fn show(
        &mut self,
        ui: &mut Ui,
        all: Shared<'_>,
        rows: &Arc<Vec<ReviewRow>>,
        out: &mut Vec<Request>,
    ) {
        for (project, why) in unknown(rows) {
            let text = format!("The verdicts of {project} are not known: {why}");
            notice(ui, Tone::Crit, text);
        }
        self.kept.settle_given(rows, out);
        let key = (self.choice.clone(), all.page.current.copied());
        let scroll_to = self.kept.find_open(all.focus, rows, key.clone());
        let shown = self
            .kept
            .shown
            .rows(rows, &key, |rows, key| rows_shown(rows, key));
        let opened = self.kept.open.as_ref();
        let opened = opened.and_then(|item| rows.iter().find(|r| r.item.item == *item));
        let (false, Some(opened)) = (shown.is_empty(), opened) else {
            self.none_left(ui, all, rows, out);
            return;
        };
        let place = shown.iter().position(|i| rows[*i].item == opened.item);

        let split = match ui.available_width() < SIDE_BY_SIDE_WIDTH {
            true => Split::vertical("review"),
            false => Split::horizontal("review"),
        };
        let mut draft = match self.kept.drafts.get(&opened.item.item) {
            Some(draft) => draft.clone(),
            None => Draft::of(&opened.standing),
        };
        let before = draft.clone();
        let sent = self.kept.written.get(&opened.item.item.project);
        let is_writing = sent.is_some_and(|sent| opened.generation <= *sent);
        let detail = all
            .session
            .ask(all.scope, &ItemQuery(opened.item.item.clone()));
        let what = self.choice.what;
        let (mut clicked, mut act) = (None, None);
        // The two areas are drawn one after the other, yet both closures live at once
        let mut asked = Vec::new();
        split
            .names("the list", "the open item")
            .default_ratio(LIST_SHARE)
            .show(
                ui,
                &mut self.split,
                |ui| {
                    let list = list::List {
                        what,
                        rows,
                        shown,
                        open: place,
                        scroll_to,
                    };
                    clicked = list.show(ui, all.focus, out);
                },
                |ui| {
                    let form = Form {
                        row: opened,
                        what,
                        place,
                        shown: shown.len(),
                        is_writing,
                    };
                    act = detail::show(ui, all.focus, (form, &detail), &mut draft, &mut asked);
                },
            );
        // A net named in the open item opens when it is reviewed too
        let named = asked.iter().find_map(|request| match request {
            Request::Select(items) => rows.iter().find(|r| r.members == *items),
            _ => None,
        });
        if let Some(row) = named {
            self.kept.open = Some(row.item.item.clone());
            self.kept.scroll_to = self.kept.open.clone();
        }
        out.append(&mut asked);

        let next = next_to_review(rows, shown, place);
        let item = opened.item.item.clone();
        if draft != before {
            // A text like the one in the file is not typed: it goes with the file
            match draft == Draft::of(&opened.standing) {
                true => self.kept.drafts.remove(&item),
                false => self.kept.drafts.insert(item.clone(), draft.clone()),
            };
        }
        if matches!(act, Some(Act::Give(_) | Act::TakeBack)) {
            let now = all.session.workspace().snapshot(&item.project);
            let now = now.map_or(opened.generation, |s| s.generation);
            self.kept.written.insert(item.project.clone(), now);
        }
        if let Some(at) = clicked {
            // The row is in sight already: no scroll
            let row = &rows[shown[at]];
            self.kept.open = Some(row.item.item.clone());
            out.push(Request::Select(row.members.clone()));
        }
        match act {
            Some(Act::Open(at)) => {
                let row = &rows[shown[at]];
                self.kept.scroll_to = Some(row.item.item.clone());
                self.kept.open = Some(row.item.item.clone());
                out.push(Request::Select(row.members.clone()));
            }
            Some(Act::Give(verdict)) => {
                let given = Given {
                    item,
                    verdict,
                    draft: draft.trimmed(),
                    next: next.filter(|_| verdict != Verdict::Comment),
                };
                out.push(given.request());
                self.kept.given = Some(given);
            }
            Some(Act::TakeBack) => {
                let edit = ReviewEdit::TakeBack(item.clone());
                out.push(Request::Review(item.project, vec![edit]));
            }
            None => {}
        }
    }

    /// Says why no row shows, and offers what there is
    fn none_left(
        &mut self,
        ui: &mut Ui,
        all: Shared<'_>,
        rows: &[ReviewRow],
        out: &mut Vec<Request>,
    ) {
        let what = self.choice.what;
        let many = what.many();
        if rows.is_empty() {
            let _nothing_to_click = EmptyState::new(format!("No {many}"))
                .text(format!(
                    "The projects' own boards in scope have no {many} to review."
                ))
                .show(ui);
            return;
        }
        let is_known = !rows
            .iter()
            .any(|r| matches!(r.standing, Standing::Unknown(_)));
        let is_all_open = all.page.current == Some(&ReviewFilter::Open)
            && self.choice.text.is_empty()
            && is_known;
        let help = format!("Show all {many} again");
        let clear = EmptyAction::new(CLEAR, "Clear the filters", help);
        let changed = rows.iter().filter(|r| ReviewFilter::Changed.shows(r));
        let changed = changed.count();
        // A changed item has lost its verdict
        let title = match (is_all_open, changed) {
            (false, _) => format!("No {} matches the filters", what.one()),
            (true, 0) => format!("Every {} has a verdict", what.one()),
            (true, 1) => format!("1 {} changed since its verdict", what.one()),
            (true, n) => format!("{n} {many} changed since their verdicts"),
        };
        let mut state = EmptyState::new(title);
        if is_all_open {
            let mut texts = Vec::new();
            if changed > 0 {
                texts.push(format!("Every other {} has a verdict.", what.one()));
                let help = format!("Show the {many} that are to review again");
                state = state.action(EmptyAction::new(CHANGED, "Review what changed", help));
            }
            let other = what.other();
            let others = all.session.ask(all.scope, &ReviewQuery { what: other });
            let others = others.value.iter().flat_map(|rows| rows.iter());
            let left = others.filter(|r| ReviewFilter::Open.shows(r)).count();
            if left > 0 {
                let (one, many) = (other.one(), other.many());
                texts.push(match left {
                    1 => format!("1 {one} is still to review."),
                    n => format!("{n} {many} are still to review."),
                });
                let help = format!("Show the {many} that are to review");
                state = state.action(EmptyAction::new(OTHER, format!("Review the {many}"), help));
            }
            if !texts.is_empty() {
                state = state.text(texts.join(" "));
            }
        }
        let shown = state.action(clear).show(ui);
        match shown.clicked.as_deref() {
            Some(OTHER) => self.choice.what = what.other(),
            Some(CHANGED) => {
                let filter = ReviewFilter::Changed.into();
                out.push(Request::Filter(all.scope.clone(), filter));
            }
            Some(_) => {
                self.choice.text.clear();
                all.page.clear(out);
            }
            None => {}
        }
    }
}

impl Kept {
    /// Goes on to the next item once the rows have the verdict that was given. A verdict that could not be written
    /// leaves the item open with its text.
    fn settle_given(&mut self, rows: &[ReviewRow], out: &mut Vec<Request>) {
        let is_written = |g: &mut Given| {
            let row = rows.iter().find(|r| r.item.item == g.item);
            row.is_some_and(|r| g.is_in(&r.standing))
        };
        let Some(given) = self.given.take_if(is_written) else {
            return;
        };
        // Text typed while it was written stays
        let typed = self.drafts.get(&given.item);
        if typed.is_some_and(|draft| draft.trimmed() == given.draft) {
            self.drafts.remove(&given.item);
        }
        if self.open.as_ref() != Some(&given.item) {
            return;
        }
        let next = given.next.as_ref();
        if let Some(next) = next.and_then(|n| rows.iter().find(|r| r.item.item == *n)) {
            self.open = Some(next.item.item.clone());
            self.scroll_to = self.open.clone();
            out.push(Request::Select(next.members.clone()));
        }
    }

    /// Settles which item is open: what another view selected, else the one that was, else the first. Gives the row to
    /// scroll to.
    fn find_open(&mut self, focus: &Focus, rows: &Arc<Vec<ReviewRow>>, key: Key) -> Option<usize> {
        let shown = self
            .shown
            .rows(rows, &key, |rows, key| rows_shown(rows, key));
        let selected = || {
            let mut shown = shown.iter();
            shown.position(|i| focus.selects(&rows[*i].members))
        };
        let follows = self.follow.row(focus, selected);
        let is_new_key = self.key.as_ref() != Some(&key);
        self.key = Some(key);
        if let Some(at) = follows {
            self.open = Some(rows[shown[at]].item.item.clone());
            return Some(at);
        }
        let opened = self.scroll_to.take();
        let scroll_to =
            opened.and_then(|item| shown.iter().position(|i| rows[*i].item.item == item));
        let is_there = self.open.as_ref().is_some_and(|open| match is_new_key {
            true => shown.iter().any(|i| rows[*i].item.item == *open),
            false => rows.iter().any(|r| r.item.item == *open),
        });
        if !is_there {
            self.open = shown.first().map(|i| rows[*i].item.item.clone());
        }
        scroll_to
    }
}

impl Given {
    fn request(&self) -> Request {
        let edit = ReviewEdit::Give {
            item: self.item.clone(),
            verdict: self.verdict,
            comment: self.draft.comment(),
            audience: self.draft.audience(),
        };
        Request::Review(self.item.project.clone(), vec![edit])
    }

    fn is_in(&self, standing: &Standing) -> bool {
        self.draft.is_given(standing, self.verdict)
    }
}

/// The places of the rows that show
fn rows_shown(rows: &[ReviewRow], (choice, filter): &Key) -> Vec<usize> {
    let text = choice.text.trim().to_lowercase();
    let shown = rows.iter().enumerate().filter(|(_, row)| {
        filter.is_none_or(|f| f.shows(row)) && (text.is_empty() || has_text(row, &text))
    });
    shown.map(|(at, _)| at).collect()
}

/// Whether the name, an interface or the comment of `row` has `text`, which is in lower case
fn has_text(row: &ReviewRow, text: &str) -> bool {
    let has = |s: &str| s.to_lowercase().contains(text);
    let draft = Draft::of(&row.standing);
    has(&row.item.name)
        || has(&draft.comment)
        || has(&draft.audience)
        || row
            .interfaces
            .iter()
            .any(|i| has(&i.words()) || i.name.as_deref().is_some_and(has))
}

/// The next row after `place` without a verdict that holds, from the top again after the last
fn next_to_review(rows: &[ReviewRow], shown: &[usize], place: Option<usize>) -> Option<ItemRef> {
    let (before, after) = match place {
        Some(at) => (&shown[..at], &shown[at + 1..]),
        None => (&shown[..0], shown),
    };
    let mut in_turn = after.iter().chain(before).map(|i| &rows[*i]);
    let next = in_turn.find(|r| ReviewFilter::Open.shows(r) || ReviewFilter::Changed.shows(r));
    next.map(|r| r.item.item.clone())
}

/// The projects whose review file cannot be used, and why
fn unknown(rows: &[ReviewRow]) -> BTreeMap<&ProjectName, &str> {
    let unknown = rows.iter().filter_map(|row| match &row.standing {
        Standing::Unknown(why) => Some((&row.item.item.project, why.as_str())),
        _ => None,
    });
    unknown.collect()
}

inventory::submit!(WidgetInfo {
    base_title: "Review",
    group_path: "",
    tags: &["review", "approve", "reject", "comment", "verdict"],
    spawn_fn: || Box::<ReviewView>::default(),
});

#[cfg(test)]
mod tests {
    use super::interface::OnInterface;
    use super::*;
    use better_erc::workspace::query::Named;

    fn row(name: &str, standing: Standing) -> ReviewRow {
        let item: ItemRef = format!("p:b/{name}").parse().unwrap();
        ReviewRow {
            generation: 1,
            members: vec![item.clone()],
            item: Named {
                item,
                name: name.to_owned(),
            },
            standing,
            interfaces: vec![OnInterface {
                kind: "I2C",
                name: Some("MAIN".to_owned()),
                role: "controller".to_owned(),
            }],
            findings: None,
        }
    }

    #[test]
    fn the_next_item_is_looked_for_from_the_top_again() {
        let unknown = Standing::Unknown("no file".to_owned());
        let rows = [
            row("U1", Standing::Open),
            row("U2", unknown),
            row("U3", Standing::Open),
        ];
        let next = |place| next_to_review(&rows, &[0, 1, 2], place).map(|i| i.to_string());
        assert_eq!(next(Some(0)), Some(rows[2].item.item.to_string()));
        assert_eq!(next(Some(2)), Some(rows[0].item.item.to_string()));
        assert_eq!(next(None), Some(rows[0].item.item.to_string()));
        assert_eq!(next_to_review(&rows, &[0], Some(0)), None);
    }

    #[test]
    fn the_text_finds_names_and_interfaces() {
        let rows = vec![row("U1", Standing::Open), row("R7", Standing::Open)];
        let shown = |text: &str| {
            let choice = Choice {
                what: Reviewed::Parts,
                text: text.to_owned(),
            };
            rows_shown(&rows, &(choice, None))
        };
        assert_eq!(shown("r7"), [1]);
        assert_eq!(shown("main"), [0, 1]);
        assert_eq!(shown("i2c controller "), [0, 1]);
        assert_eq!(shown("spi"), [0; 0]);
    }
}
