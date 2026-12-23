//! What a drawing function asks for: it changes nothing itself, its view hands the requests to [`Session::apply`].

use super::{FilteredPage, PageFilter, Session, lock};
use better_erc::checks::project_file::edit::Edit;
use better_erc::diff::revision::Revision;
use better_erc::review::ReviewEdit;
use better_erc::workspace::{ItemRef, ProjectName, Scope};
use ve_dash::Message;
use ve_theme::Tone;

/// Something the person asked for in a view
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// Select these items and nothing else; a net with all its members, no items to clear the selection
    Select(Vec<ItemRef>),
    /// Add these items to the selection, or take them out when they are in it
    Toggle(Vec<ItemRef>),
    /// The pointer is on these items in this frame
    Hover(Vec<ItemRef>),
    /// The scope of every view that has none of its own
    Scope(Scope),
    /// Show a project in one of its power states; `None`: everything on
    PowerState {
        project: ProjectName,
        state: Option<String>,
    },
    /// Filter a page for the project this scope is about
    Filter(Scope, PageFilter),
    /// Show everything on a page again
    ClearFilter(Scope, FilteredPage),
    /// Compare a project with an older revision of it, or with none; it is kept with the project's tab
    CompareWith(ProjectName, Option<Revision>),
    /// Show the panel of a page beside the rail, or the list of the pages with their names
    ShowPagePanel(bool),
    /// Change the project file of a project, all the edits or none. What is on screen changes when the file is written
    /// and read again; a refusal is a message with its reason.
    Edit(ProjectName, Vec<Edit>),
    /// Give verdicts on nets and parts of a project, or take them back, as one change of its review file
    Review(ProjectName, Vec<ReviewEdit>),
    /// Tell the person why what they typed was not taken
    Refuse(String),
    /// Show the dialog that opens design files
    OpenFiles,
    /// Read a project again
    Reload(ProjectName),
    /// Close a project
    Close(ProjectName),
}

impl Request {
    /// Whether it changes the selection
    pub(crate) fn selects(&self) -> bool {
        matches!(self, Request::Select(_) | Request::Toggle(_))
    }
}

impl Session {
    /// Does what a view's drawing asked for
    pub fn apply(&self, requests: impl IntoIterator<Item = Request>) {
        for request in requests {
            match request {
                Request::Select(items) => lock(&self.0.focus).select(items),
                Request::Toggle(items) => lock(&self.0.focus).toggle(items),
                Request::Hover(items) => lock(&self.0.focus).hover(items),
                Request::Scope(scope) => lock(&self.0.focus).set_scope(scope),
                Request::PowerState { project, state } => {
                    self.set_power_state(&project, state.as_deref());
                }
                Request::Filter(scope, filter) => self.set_filter(&scope, filter),
                Request::ClearFilter(scope, page) => self.clear_filter(&scope, page),
                Request::CompareWith(project, older) => self.compare_with(&project, older),
                Request::ShowPagePanel(show) => self.show_page_panel(show),
                Request::Edit(project, edits) => self.edit(&project, edits),
                Request::Review(project, edits) => self.review(&project, edits),
                Request::Refuse(why) => self.say(Message::new(Tone::Warn, why)),
                Request::OpenFiles => *lock(&self.0.open_files) = true,
                Request::Reload(project) => {
                    self.workspace().reload(&project);
                }
                Request::Close(project) => self.close(&project),
            }
        }
    }

    /// Whether a view asked for the dialog that opens files since the last call
    pub(crate) fn take_open_files(&self) -> bool {
        std::mem::take(&mut *lock(&self.0.open_files))
    }

    fn set_power_state(&self, project: &ProjectName, state: Option<&str>) {
        if let Err(e) = self.workspace().set_power_state(project, state) {
            self.say(Message::new(Tone::Warn, format!("{project}: {e}")));
        }
    }
}
