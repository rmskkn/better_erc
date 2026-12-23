//! Edits of a project's files (APP-10): written on a thread, then the project is read again.

use super::Session;
use crate::task;
use better_erc::checks::project::today;
use better_erc::checks::project_file::edit::{Edit, EditError};
use better_erc::review::ReviewEdit;
use better_erc::workspace::{ProjectName, Snapshot};
use std::path::PathBuf;
use ve_dash::Message;
use ve_theme::Tone;

/// Why a file was not written
struct Refused {
    why: String,
    /// The project on screen is older than its files
    is_old: bool,
}

impl Session {
    /// Changes the project file as it was when the project on screen was read, by all of `edits` or none
    pub(super) fn edit(&self, project: &ProjectName, edits: Vec<Edit>) {
        self.write(project, "project file", move |snapshot| {
            let path = snapshot.edit(&edits).map_err(|e| Refused {
                why: e.to_string(),
                is_old: matches!(e, EditError::Changed { .. }),
            })?;
            // The file is beside the design: its name is enough
            let file = path.file_name().unwrap_or(path.as_os_str());
            let saved = Message::new(Tone::Good, format!("Saved {}", file.display()));
            Ok((path, Some(saved)))
        });
    }

    /// Changes the review file. The page shows the verdict: a message for each would be one too many.
    pub(super) fn review(&self, project: &ProjectName, edits: Vec<ReviewEdit>) {
        self.write(project, "review file", move |snapshot| {
            let path = snapshot.review(&edits, today()).map_err(|e| Refused {
                why: e.to_string(),
                is_old: false,
            })?;
            Ok((path, None))
        });
    }

    /// Runs `write` on a thread with the project as it is on screen, then has the file it wrote read again
    fn write(
        &self,
        project: &ProjectName,
        what: &'static str,
        write: impl FnOnce(&Snapshot) -> Result<(PathBuf, Option<Message>), Refused> + Send + 'static,
    ) {
        let Some(snapshot) = self.workspace().snapshot(project) else {
            let text = format!("{project} is not loaded: its {what} was not changed");
            self.say(Message::new(Tone::Warn, text));
            return;
        };
        let speaker = self.speaker();
        let session = self.downgrade();
        let name = project.clone();
        let started = task::spawn("berc-edit", move || match write(&snapshot) {
            Ok((path, message)) => {
                if let Some(session) = session.upgrade() {
                    session.workspace().files_changed(&[path]);
                }
                if let Some(message) = message {
                    speaker.say(message);
                }
            }
            Err(Refused { why, is_old }) => {
                if let Some(session) = session.upgrade().filter(|_| is_old) {
                    session.workspace().reload(&name);
                }
                speaker.say(Message::new(Tone::Warn, format!("{name}: {why}")));
            }
        });
        if let Err(e) = started {
            let text = format!("{project}: the {what} was not changed: {e}");
            self.say(Message::new(Tone::Crit, text));
        }
    }
}
