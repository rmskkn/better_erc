//! What the checks found: grouped, filtered, and the open finding with what it rests on.
//!
//! `query.rs` has what is asked, `order.rs` which findings show in which groups, `list.rs`, `block.rs` and `detail.rs`
//! the drawing.

mod block;
mod copy;
mod detail;
mod list;
mod order;
mod page;
pub(crate) mod panel;
mod query;
mod sign;
mod toolbar;
mod waive;

pub use panel::FindingsFilter;
pub use query::FindingsQuery;

use crate::draw::{self, Filtered};
use crate::session::{Focus, Request, Session, ViewScope};
use list::{Click, Shared};
use order::{Choice, Order};
use page::Pages;
use query::{Checked, Findings, Key, NotChecked};
use std::sync::Arc;
use ve_app::prelude::*;
use ve_theme::props::notice;
use ve_theme::split::{Split, SplitState};
use ve_theme::{EmptyAction, EmptyState, Tone};

/// What the rows are called in the texts of the empty and loading states
const WHAT: &str = "findings";
const CLEAR: &str = "clear";
/// Narrower than this, the open finding goes below the list
const SIDE_BY_SIDE_WIDTH: f32 = 720.0;
/// The list's share of the view
const LIST_SHARE: f32 = 0.56;

/// The findings of the scope's boards
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FindingsView {
    scope: ViewScope,
    choice: Choice,
    split: SplitState,
    #[serde(skip)]
    kept: Kept,
}

/// What the view keeps between frames, none of it saved
#[derive(Default)]
struct Kept {
    order: Order,
    follow: draw::Follow,
    open: Option<Key>,
    pages: Pages,
}

#[typetag::serde(name = "findings")]
impl Widget for FindingsView {
    fn init(&mut self, _cx: &Context) {}

    fn base_title(&self) -> &'static str {
        "Findings"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &Context, id: Id) {
        let session = Session::of(cx);
        let focus = session.focus();
        let projects = session.workspace().projects();
        let scope = self.scope.of(&focus);
        let findings = session.ask(&scope, &FindingsQuery);

        let filter = session.filters(&scope).findings;
        let page = Filtered {
            scope: &scope,
            current: filter.as_ref(),
        };

        let mut out = Vec::new();
        ui.push_id(id, |ui| {
            if let Some(findings) = &findings.value {
                self.kept.order.update(findings, &self.choice, page.current);
            }
            let answer = findings.value.as_deref();
            toolbar::show(ui, &mut self.choice, &mut self.kept.order, answer, |ui| {
                page.chip(ui, &mut out);
                draw::scope_picker(ui, &mut self.scope, &session);
            });
            draw::content(
                ui,
                (&projects, &scope),
                (WHAT, &findings),
                &mut out,
                |ui, findings, out| self.show(ui, (&focus, page), findings, out),
            );
        });
        self.kept.follow.own(&out);
        session.apply(out);
    }

    fn frame_spec(&self) -> FrameSpec {
        FrameSpec {
            about: "What the checks found on the open designs. A click on a finding selects its items in every view \
                    and shows the fix, where each figure comes from and the page of the check."
                .into(),
            ..FrameSpec::default()
        }
    }
}

impl FindingsView {
    fn show(
        &mut self,
        ui: &mut Ui,
        (focus, page): (&Focus, Filtered<'_, FindingsFilter>),
        findings: &Arc<Findings>,
        out: &mut Vec<Request>,
    ) {
        for project in &findings.not_checked {
            notice(ui, Tone::Crit, not_checked(project));
        }
        // The choice may have changed in the toolbar
        self.kept.order.update(findings, &self.choice, page.current);
        let Kept {
            order,
            follow,
            open,
            pages,
        } = &mut self.kept;
        let Some(first) = order.first() else {
            if none_left(ui, findings) {
                self.choice.clear();
                page.clear(out);
            }
            return;
        };
        let opened = open
            .as_ref()
            .and_then(|key| findings.rows.iter().find(|r| r.key() == *key))
            .unwrap_or(&findings.rows[first]);
        let key = opened.key();
        let boards = findings.rows.iter().any(|r| {
            r.found.board != opened.found.board || r.found.project != opened.found.project
        });
        let mut click = None;
        let mut linked = None;
        let split = match ui.available_width() < SIDE_BY_SIDE_WIDTH {
            true => Split::vertical("findings"),
            false => Split::horizontal("findings"),
        };
        // The two areas are drawn one after the other, yet both closures live at once
        let mut asked = Vec::new();
        split
            .names("the list", "the open finding")
            .default_ratio(LIST_SHARE)
            .show(
                ui,
                &mut self.split,
                |ui| {
                    let all = Shared {
                        focus,
                        findings,
                        order,
                        open: Some(&key),
                        boards,
                    };
                    click = list::show(ui, all, follow, out);
                },
                |ui| linked = detail::show(ui, focus, (findings, opened), pages, &mut asked),
            );
        out.append(&mut asked);
        match linked.map(Click::Open).or(click) {
            Some(Click::Fold(group)) => order.toggle(group),
            Some(Click::Open(key)) => {
                let row = findings.rows.iter().find(|r| r.key() == key);
                out.extend(row.map(|r| Request::Select(r.members.clone())));
                *open = Some(key);
            }
            None => {}
        }
    }
}

fn not_checked(project: &NotChecked) -> String {
    format!(
        "{} was not checked, so what is wrong with it is not known: {}",
        project.project, project.reason
    )
}

/// No row shows: nothing was checked, the filter hides them, or the checks found nothing
/// Says why no finding shows; whether the person wants every one back
fn none_left(ui: &mut Ui, findings: &Findings) -> bool {
    if findings.checked.is_empty() {
        let _nothing_to_click = EmptyState::new("The checks could not run")
            .text("The reason is above.")
            .show(ui);
        return false;
    }
    if !findings.rows.is_empty() {
        let hidden = match findings.count() {
            1 => "1 finding is hidden.".to_owned(),
            count => format!("{count} findings are hidden."),
        };
        let help = "Shows every finding, also the waived ones";
        let shown = EmptyState::new("No finding matches the filters")
            .text(hidden)
            .action(EmptyAction::new(CLEAR, "Clear the filters", help))
            .show(ui);
        return shown.clicked.is_some();
    }
    let ran: Vec<String> = findings.checked.iter().map(ran).collect();
    let _nothing_to_click = EmptyState::new("The checks that ran found nothing")
        .text(ran.join("\n"))
        .show(ui);
    false
}

/// How far a project was checked, in words
fn ran(checked: &Checked) -> String {
    format!(
        "{}: {} checks ran, {} did not for want of data",
        checked.project, checked.ran, checked.not_run
    )
}

inventory::submit!(WidgetInfo {
    base_title: "Findings",
    group_path: "",
    tags: &["finding", "check", "error", "warning", "waiver", "erc"],
    spawn_fn: || Box::<FindingsView>::default(),
});
