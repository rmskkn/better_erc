//! What every view shares: the open projects, the selection and the hover, and the answers of the queries. It sits
//! in the shell's [`Context`]; a view takes it with [`Session::of`].
//!
//! | Need | Call |
//! |---|---|
//! | The rows of a query | [`Session::ask`] with a [`Query`] |
//! | What is selected or hovered, the shared scope | [`Session::focus`] |
//! | What a page is filtered by | [`Session::filters`] |
//! | To change something | [`Session::apply`] with [`Request`]s |
//! | The projects and their state | [`Session::workspace`] |

mod answers;
mod bridge;
mod edit;
mod focus;
mod page_filters;
mod request;
mod saved;

pub use answers::{AnswerOptions, Query, Reply};
use bridge::Bridge;
pub(crate) use bridge::{Bar, reload_asked};
pub use focus::{Focus, ViewScope};
pub use page_filters::{FilteredPage, GroupFilter, PageFilter, PageFilters};
pub use request::Request;
pub use saved::SavedProject;
pub(crate) use saved::{load, load_page_panel, save, save_page_panel};

use better_erc::OpenOptions;
use better_erc::diff::revision::Revision;
use better_erc::workspace::{Events, OpenSpec, ProjectName, Scope, Workspace, WorkspaceOptions};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::thread::JoinHandle;
use ve_app::prelude::Context;
use ve_basics::Repainter;
use ve_dash::Message;

/// How the session works; the defaults are the app's, tests give their own
#[derive(Clone, Debug)]
pub struct SessionOptions {
    /// How the workspace loads and watches
    pub workspace: WorkspaceOptions,
    /// The settings every design is opened with
    pub open: OpenOptions,
    /// How the views' queries are answered
    pub answers: AnswerOptions,
}

impl Default for SessionOptions {
    fn default() -> SessionOptions {
        SessionOptions {
            workspace: WorkspaceOptions::default(),
            open: OpenOptions {
                // Texts measured in the font KiCad draws them in
                kicad_font: better_erc::kicad::settings::default_font(),
                ..OpenOptions::default()
            },
            answers: AnswerOptions::default(),
        }
    }
}

/// The app's shared state; a clone is the same session
#[derive(Clone, Debug)]
pub struct Session(Arc<Inner>);

#[derive(Debug)]
struct Inner {
    workspace: Workspace,
    open: OpenOptions,
    opened: Mutex<BTreeMap<ProjectName, Opened>>,
    focus: Mutex<focus::State>,
    answers: answers::Answers,
    /// A view asked for the dialog that opens files
    open_files: Mutex<bool>,
    /// A page with a panel shows it, not the list of pages
    page_panel: Mutex<bool>,
    /// Wakes the window, once there is one; the shell keeps its context
    repainter: OnceLock<Repainter>,
    /// What shows the workspace's events, once there is a window and until [`Session::end`]
    bridge: Arc<Mutex<Option<Bridge>>>,
    /// The thread that reads the events
    reader: Mutex<Option<JoinHandle<()>>>,
}

/// What the workspace does not give back of a project
#[derive(Clone, Debug, Default)]
struct Opened {
    others: Vec<PathBuf>,
    /// The power state of the last session, until the project is loaded and can take it
    power_state: Option<String>,
    /// What its pages are filtered by
    filters: PageFilters,
    /// What the Compare page compares it with
    older: Option<Revision>,
}

/// The lock, also after a panic in another holder: every change under these locks is a single step
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Session {
    /// A session without projects, and the events of its workspace
    pub(crate) fn new(options: SessionOptions) -> (Session, Events) {
        let (workspace, events) = Workspace::new(options.workspace);
        let session = Session(Arc::new(Inner {
            workspace,
            open: options.open,
            opened: Mutex::default(),
            focus: Mutex::default(),
            answers: answers::Answers::new(options.answers),
            open_files: Mutex::default(),
            page_panel: Mutex::new(true),
            repainter: OnceLock::new(),
            bridge: Arc::default(),
            reader: Mutex::default(),
        }));
        (session, events)
    }

    /// The session of the shell's context
    ///
    /// # Panics
    ///
    /// The context is not one of this app ([`Session::context`]).
    pub fn of(cx: &Context) -> Session {
        let user = cx.user.blocking_read();
        user.downcast_ref::<Session>()
            .expect("the app puts its session into the context")
            .clone()
    }

    /// The shell's context with this session in it
    pub fn context(&self) -> Context {
        Context::new(Box::new(self.clone()))
    }

    /// The open projects, their snapshots and queries
    pub fn workspace(&self) -> &Workspace {
        &self.0.workspace
    }

    /// Opens the design at `path`, with the `others` of a design whose files were picked one by one; it loads on the
    /// workspace's threads
    pub fn open(&self, path: PathBuf, others: Vec<PathBuf>) -> ProjectName {
        self.reopen(SavedProject {
            path,
            others,
            name: None,
            power_state: None,
            filters: PageFilters::default(),
            older: None,
            in_front: true,
        })
    }

    /// Opens a project as an earlier session had it. The first one stays in front until one comes that was.
    pub fn reopen(&self, saved: SavedProject) -> ProjectName {
        // A path of the command line stays right when the next start is in another directory
        let absolute = |p: PathBuf| std::path::absolute(&p).unwrap_or(p);
        let others: Vec<PathBuf> = saved.others.into_iter().map(absolute).collect();
        let spec = OpenSpec {
            others: others.clone(),
            name: saved.name,
            open: self.0.open.clone(),
            ..OpenSpec::new(absolute(saved.path))
        };
        // Held over the open, so that the load's event finds the entry
        let mut opened = lock(&self.0.opened);
        let name = self.0.workspace.open(spec);
        opened.entry(name.clone()).or_insert(Opened {
            others,
            power_state: saved.power_state,
            filters: saved.filters,
            older: saved.older,
        });
        let mut focus = lock(&self.0.focus);
        if saved.in_front || focus.scope().project().is_none() {
            focus.set_scope(Scope::System(name.clone()));
        }
        name
    }

    /// The older revision that the project `scope` is about is compared with; for all projects at once, that of the
    /// project in front. `None`: none was chosen.
    pub fn compared_with(&self, scope: &Scope) -> Option<Revision> {
        let front = self.focus().scope;
        let project = scope.project().or(front.project())?;
        lock(&self.0.opened).get(project)?.older.clone()
    }

    fn compare_with(&self, project: &ProjectName, older: Option<Revision>) {
        if let Some(opened) = lock(&self.0.opened).get_mut(project) {
            opened.older = older;
        }
    }

    /// Closes a project
    pub fn close(&self, project: &ProjectName) {
        let projects = self.0.workspace.projects();
        let at = projects.iter().position(|p| p.name == *project);
        // The tab after it, else the one before
        let next = at.and_then(|at| {
            projects
                .get(at + 1)
                .or_else(|| projects.get(at.checked_sub(1)?))
        });
        self.0.workspace.close(project);
        lock(&self.0.opened).remove(project);
        lock(&self.0.focus).forget(project, next.map(|p| p.name.clone()));
    }

    /// Shows a message in the bottom bar
    pub fn say(&self, message: Message) {
        if let Some(bridge) = lock(&self.0.bridge).as_ref() {
            bridge.say(message);
        }
    }

    /// What a thread asks for a frame with; `None` without a window
    pub(crate) fn repainter(&self) -> Option<Repainter> {
        self.0.repainter.get().cloned()
    }

    /// What a thread shows its result with
    pub(crate) fn speaker(&self) -> Speaker {
        Speaker {
            bridge: self.0.bridge.clone(),
            repainter: self.repainter(),
        }
    }

    /// Takes the window's jobs and messages back from the threads, closes the projects and waits for the
    /// thread of the events. The app calls it on the UI thread when it closes. A load or a query under way still ends
    /// by itself, but has nothing of the window left to free.
    pub(crate) fn end(&self) {
        let bridge = lock(&self.0.bridge).take();
        drop(bridge);
        // The event of a closed project wakes the reader, which ends without a bridge. With no project open it may
        // wait for an event that never comes: it ends with the workspace, and until then has only weak handles.
        let mut woken = false;
        for project in self.0.workspace.projects() {
            woken |= self.0.workspace.close(&project.name);
        }
        let reader = lock(&self.0.reader).take();
        if let Some(reader) = reader
            && (woken || reader.is_finished())
            && reader.join().is_err()
        {
            log::error!("the thread of the workspace's events panicked");
        }
    }

    /// The open projects, for the next session
    pub fn saved(&self) -> Vec<SavedProject> {
        let opened = lock(&self.0.opened).clone();
        let projects = self.0.workspace.projects().into_iter();
        let scope = self.focus().scope;
        projects
            .map(|p| {
                let known = opened.get(&p.name).cloned().unwrap_or_default();
                SavedProject {
                    in_front: scope.project() == Some(&p.name),
                    path: p.path,
                    others: known.others,
                    name: Some(p.name),
                    power_state: p.power_state.or(known.power_state),
                    filters: known.filters,
                    older: known.older,
                }
            })
            .collect()
    }

    /// Gives a project that is loaded now the power state it had in the last session; why it cannot have it
    fn restore_power_state(&self, project: &ProjectName) -> Result<(), String> {
        let state = lock(&self.0.opened)
            .get_mut(project)
            .and_then(|o| o.power_state.take());
        let Some(state) = state else { return Ok(()) };
        let workspace = &self.0.workspace;
        workspace
            .set_power_state(project, Some(&state))
            .map_err(|e| format!("{project}: {e}"))
    }

    fn downgrade(&self) -> WeakSession {
        WeakSession(Arc::downgrade(&self.0))
    }
}

/// A thread's way to show a message in the bottom bar. It says nothing after [`Session::end`], and until then only
/// borrows the bar.
pub(crate) struct Speaker {
    bridge: Arc<Mutex<Option<Bridge>>>,
    repainter: Option<Repainter>,
}

impl Speaker {
    /// Shows a message and asks for a frame
    pub(crate) fn say(&self, message: Message) {
        if let Some(bridge) = lock(&self.bridge).as_ref() {
            bridge.say(message);
        }
        if let Some(repainter) = &self.repainter {
            repainter.repaint();
        }
    }
}

/// A session that does not keep the workspace alive, for a thread that ends with it
struct WeakSession(Weak<Inner>);

impl WeakSession {
    fn upgrade(&self) -> Option<Session> {
        self.0.upgrade().map(Session)
    }
}
