//! The panel of the Boards page (VIEW-47): the boards with the number of their links, and below them the link to another
//! open project (`link.rs`). The pattern is the panel of the Parts page (`views/parts/panel.rs`).

use super::query::{BoardBox, Boards, BoardsQuery, Link};
use super::{WHAT, link};
use crate::draw::{Filtered, Group, GroupCount, content};
use crate::session::{GroupFilter, Request, Session};
use better_erc::workspace::query::Named;
use egui::Ui;
use serde::{Deserialize, Serialize};
use ve_theme::UiExt;
use ve_theme::icons::ph;

const GONE: &str = "the board is no longer among those that show";

/// The board whose links the page shows, with the boards at their far ends
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardsFilter(pub Named);

impl GroupFilter for BoardsFilter {
    fn label(&self) -> String {
        self.0.name.clone()
    }
}

/// Draws the page's panel
pub(crate) fn panel(ui: &mut Ui, session: &Session, out: &mut Vec<Request>) {
    let scope = session.focus().scope;
    let projects = session.workspace().projects();
    let filter = session.filters(&scope).boards;
    let page = Filtered {
        scope: &scope,
        current: filter.as_ref(),
    };
    let boards = session.ask(&scope, &BoardsQuery);
    content(
        ui,
        (&projects, &scope),
        (WHAT, &boards),
        out,
        |ui, boards, out| {
            show(ui, page, boards, out);
            link::show(ui, session, (&projects, scope.project()), out);
        },
    );
}

fn show(ui: &mut Ui, page: Filtered<'_, BoardsFilter>, boards: &Boards, out: &mut Vec<Request>) {
    let is_there = |f: &&BoardsFilter| boards.boards.iter().any(|b| b.board == f.0);
    if let Some(gone) = page.current.filter(|f| !is_there(f)) {
        let group = Group {
            icon: ph::CIRCUITRY.into(),
            filter: gone.clone(),
            count: GroupCount::Unknown(GONE.to_owned()),
            help: "The board the page is filtered by",
        };
        page.row(ui, group, out);
    }
    let first = boards.boards.first().map(|b| &b.board.item.project);
    let has_many_projects = boards
        .boards
        .iter()
        .any(|b| Some(&b.board.item.project) != first);
    let mut above = None;
    for board in &boards.boards {
        let project = &board.board.item.project;
        if has_many_projects && above != Some(project) {
            ui.muted_label(project.as_str());
        }
        above = Some(project);
        let help = about(board, &boards.links);
        let group = Group {
            icon: ph::CIRCUITRY.into(),
            filter: BoardsFilter(board.board.clone()),
            count: count(board, &boards.links),
            help: &help,
        };
        page.row(ui, group, out);
    }
}

fn links_of<'a>(board: &'a BoardBox, links: &'a [Link]) -> impl Iterator<Item = &'a Link> {
    let item = &board.board.item;
    links
        .iter()
        .filter(move |l| l.host.board == *item || l.far.board == *item)
}

/// The links of `board`; not known while the project file names one that is not there
fn count(board: &BoardBox, links: &[Link]) -> GroupCount {
    match board.not_linked.as_slice() {
        [] => GroupCount::Inside(links_of(board, links).count()),
        some => GroupCount::Unknown(format!(
            "{} names a connector of another board, and the two could not be linked",
            some.join(", ")
        )),
    }
}

/// Where each link of `board` goes, a line each
fn about(board: &BoardBox, links: &[Link]) -> String {
    let lines: Vec<String> = links_of(board, links)
        .map(|l| {
            let (here, there) = match l.host.board == board.board.item {
                true => (&l.host, &l.far),
                false => (&l.far, &l.host),
            };
            format!("{} to {} of {}", here.port, there.port, there.board_name)
        })
        .collect();
    match lines.is_empty() {
        true => "No other board is linked to it".to_owned(),
        false => lines.join("\n"),
    }
}
