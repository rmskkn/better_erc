//! The workspace's events as the bottom bar's jobs and messages, and as repaints: a thread waits for them, so a
//! change shows without the UI thread asking.

use super::{Session, lock};
use crate::task;
use better_erc::Stage;
use better_erc::workspace::{Event, Events, LoadState, ProjectName};
use std::collections::BTreeMap;
use std::fmt;
use ve_basics::Repainter;
use ve_dash::{Job, Jobs, Message, Messages};
use ve_theme::Tone;

/// The start of the id of a message's *Reload* action; the project's name follows
const RELOAD: &str = "reload:";

/// Where the events show
pub(crate) struct Bar {
    pub(crate) jobs: Jobs,
    pub(crate) messages: Messages,
}

/// The project whose reload the message action `id` asks for
pub(crate) fn reload_asked(id: &str) -> Option<ProjectName> {
    id.strip_prefix(RELOAD).and_then(ProjectName::new)
}

impl Session {
    /// Shows the workspace's events in `bar` and wakes `ctx`, until [`Session::end`]
    pub(crate) fn show_events(&self, events: Events, bar: Bar, ctx: &egui::Context) {
        let repainter = self
            .0
            .repainter
            .get_or_init(|| Repainter::new(ctx.clone()))
            .clone();
        let shared = self.0.bridge.clone();
        *lock(&shared) = Some(Bridge {
            bar,
            running: BTreeMap::new(),
        });
        let session = self.downgrade();
        // Between two events the thread has nothing of the window or the session. It borrows them under the lock
        // that `Session::end` waits for, so it never frees them.
        let started = task::spawn("berc-events", move || {
            while let Some(event) = events.next_blocking() {
                let mut shown = lock(&shared);
                let Some(bridge) = shown.as_mut() else {
                    return;
                };
                let Some(session) = session.upgrade() else {
                    return;
                };
                bridge.show(&session, event);
                repainter.repaint();
            }
        });
        match started {
            Ok(reader) => *lock(&self.0.reader) = Some(reader),
            Err(e) => {
                let text = format!("Loads do not show their progress: {e}");
                self.say(Message::new(Tone::Crit, text));
            }
        }
    }
}

/// Shows events in the bottom bar
pub(super) struct Bridge {
    bar: Bar,
    /// The job of each load under way
    running: BTreeMap<ProjectName, Job>,
}

impl fmt::Debug for Bridge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Bridge").finish_non_exhaustive()
    }
}

impl Bridge {
    pub(super) fn say(&self, message: Message) {
        self.bar.messages.push(message);
    }

    fn show(&mut self, session: &Session, event: Event) {
        match event {
            Event::Started { project } => self.start(project, "Read"),
            Event::Stage { project, stage } => match stage {
                Stage::Importing(_) => self.start(project, "Read"),
                Stage::Checking => self.start(project, "Check"),
            },
            Event::Loaded { project, .. } => {
                self.running.remove(&project);
                self.restore(session, &project);
            }
            Event::Failed { project, error } => {
                self.running.remove(&project);
                let text = format!("{project}: {error}");
                let message = Message::new(Tone::Crit, text);
                let message = message.action("Reload", format!("{RELOAD}{project}"));
                self.bar.messages.push(message);
            }
            Event::Closed { project } => {
                self.running.remove(&project);
            }
            Event::PowerState { .. } => {}
            Event::NotWatching { why } => {
                let text = format!("Changed files are not read again by themselves: {why}");
                self.bar.messages.push(Message::new(Tone::Warn, text));
            }
            Event::Missed => self.catch_up(session),
        }
    }

    fn start(&mut self, project: ProjectName, what: &str) {
        let job = self.bar.jobs.start(format!("{what} {project}"));
        let job = job.uncancellable("A load ends by itself. Close the project to drop its result.");
        self.running.insert(project, job);
    }

    fn restore(&self, session: &Session, project: &ProjectName) {
        if let Err(why) = session.restore_power_state(project) {
            self.bar.messages.push(Message::new(Tone::Warn, why));
        }
    }

    /// Events were dropped: every project's state is read again
    fn catch_up(&mut self, session: &Session) {
        self.running.clear();
        for project in session.workspace().projects() {
            match project.state {
                LoadState::Loading => self.start(project.name, "Read"),
                LoadState::Checking => self.start(project.name, "Check"),
                LoadState::Ready => self.restore(session, &project.name),
                LoadState::Failed => {}
            }
        }
    }
}
