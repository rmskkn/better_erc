//! The choice of the revision to compare with: a field for git, dialogs for a file or a folder.

use super::revision_name;
use crate::session::{Request, Session};
use crate::task;
use better_erc::diff::revision::Revision;
use better_erc::workspace::ProjectName;
use egui::{Button, Ui, WidgetInfo, WidgetType};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use ve_theme::icons::ph;
use ve_theme::props::TextField;
use ve_theme::{ActionButton, UiExt};

/// Picks that wait for the next frame
const PICKS_MAX: usize = 8;
/// The longest commit, branch, tag or path the field takes
const REVISION_CHARS_MAX: usize = 1024;
const FIELD_WIDTH: f32 = 220.0;
/// The last commit of the design's repository
const HEAD: &str = "HEAD";
const NOTHING_OPEN: &str = "No single project is chosen to compare: open or choose one first";
const NO_REVISION: &str = "Choose first what the design is compared with";

/// The kinds of files the dialog offers, the first one shown at first: a name and the ends of its files
const FILTERS: [(&str, &[&str]); 2] = [
    (
        "Designs (KiCad, netlists of KiCad, Altium and OrCAD)",
        &[
            "kicad_pro",
            "kicad_sch",
            "net",
            "xml",
            "edf",
            "edif",
            "edn",
            "dat",
        ],
    ),
    ("All files", &["*"]),
];

pub(super) fn last_commit() -> Revision {
    Revision::Git(HEAD.to_owned())
}

/// What a person typed: a whole path is another design, everything else is for git, nothing is no revision
fn typed(text: &str) -> Option<Revision> {
    match text {
        "" => None,
        path if Path::new(path).is_absolute() => Some(Revision::Path(path.into())),
        revision => Some(Revision::Git(revision.to_owned())),
    }
}

/// The dialogs of the system, answered on threads that have nothing of the app but the sender
pub(super) struct Picks(
    SyncSender<(ProjectName, PathBuf)>,
    Receiver<(ProjectName, PathBuf)>,
);

impl Default for Picks {
    fn default() -> Self {
        let (send, picked) = sync_channel(PICKS_MAX);
        Picks(send, picked)
    }
}

impl Picks {
    /// Hands on what was picked since the last frame
    pub(super) fn take(&self, out: &mut Vec<Request>) {
        while let Ok((project, path)) = self.1.try_recv() {
            out.push(Request::CompareWith(project, Some(Revision::Path(path))));
        }
    }

    fn file(&self, session: &Session, project: &ProjectName, out: &mut Vec<Request>) {
        let dialog = FILTERS
            .iter()
            .fold(dialog(project), |d, (name, ends)| d.add_filter(*name, ends));
        self.answer(session, project, dialog.pick_file(), out);
    }

    fn folder(&self, session: &Session, project: &ProjectName, out: &mut Vec<Request>) {
        self.answer(session, project, dialog(project).pick_folder(), out);
    }

    /// Waits for a dialog's answer on a thread: the dialogs of the system block until the person is done
    fn answer(
        &self,
        session: &Session,
        project: &ProjectName,
        asked: impl Future<Output = Option<rfd::FileHandle>> + Send + 'static,
        out: &mut Vec<Request>,
    ) {
        let (send, wake, project) = (self.0.clone(), session.repainter(), project.clone());
        let started = task::spawn("berc-pick", move || {
            if let Some(picked) = pollster::block_on(asked)
                && send.send((project, picked.path().to_owned())).is_ok()
                && let Some(wake) = wake
            {
                wake.repaint();
            }
        });
        if let Err(e) = started {
            out.push(Request::Refuse(format!(
                "The file dialog does not open: {e}"
            )));
        }
    }
}

fn dialog(project: &ProjectName) -> rfd::AsyncFileDialog {
    rfd::AsyncFileDialog::new().set_title(format!("Compare {project} with another design"))
}

/// Draws the choice for `project`, compared with `old` now
pub(super) fn revision(
    ui: &mut Ui,
    session: &Session,
    (project, old): (Option<&ProjectName>, Option<&Revision>),
    picks: &Picks,
    out: &mut Vec<Request>,
) {
    ui.muted_label("Compare with");
    if let (Some(project), Some(old @ Revision::Path(path))) = (project, old) {
        path_chip(ui, project, (old, path), out);
    }
    let off = project.is_none().then_some(NOTHING_OPEN);
    // A path shows as a chip by its name, and the field is there for another choice
    let current = match old {
        Some(Revision::Git(revision)) => revision.as_str(),
        _ => "",
    };
    let field = TextField::new(current)
        .id_salt(("revision", project))
        .label("Revision to compare with")
        .hint("commit, branch or tag")
        .tooltip(
            "The open design is compared with this revision of its git repository. The whole path of another \
             design's file or folder works too.",
        )
        .width(FIELD_WIDTH)
        .char_limit(REVISION_CHARS_MAX)
        .trim()
        .disabled_because(off)
        .show(ui);
    if let (Some(project), Some(text)) = (project, &field.committed) {
        out.push(Request::CompareWith(project.clone(), typed(text)));
    }

    let is_last = old == Some(&last_commit());
    let why = is_last.then_some("The design is compared with the last commit already");
    let last = ActionButton::new(
        "Last commit",
        "Compare the open files with the last commit of their git repository",
    )
    .disabled_because(off.or(why));
    let file =
        ActionButton::new("File…", "Compare with the design in another file").disabled_because(off);
    let folder = ActionButton::new("Folder…", "Compare with the one design in a folder")
        .disabled_because(off);
    let again = ActionButton::new(
        "Read again",
        "Read both revisions again: a branch that moved or a file that changed is not noticed by itself",
    )
    .disabled_because(off.or(old.is_none().then_some(NO_REVISION)));
    let [last, file, folder, again] = [last, file, folder, again].map(|b| ui.add(b).clicked());
    let Some(project) = project else { return };
    if last {
        out.push(Request::CompareWith(project.clone(), Some(last_commit())));
    }
    if file {
        picks.file(session, project, out);
    }
    if folder {
        picks.folder(session, project, out);
    }
    if again {
        out.push(Request::Reload(project.clone()));
    }
}

/// Another design by its name, the whole path on hover; a click takes it back
fn path_chip(
    ui: &mut Ui,
    project: &ProjectName,
    (old, path): (&Revision, &Path),
    out: &mut Vec<Request>,
) {
    let name = revision_name(old);
    let chip = ui
        .add(Button::new(format!("{name} {}", ph::X)))
        .on_hover_ui(|ui| {
            ui.label(path.display().to_string());
            ui.muted_label("Click: compare with nothing");
        });
    let said = format!("Stop comparing with {name}");
    chip.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &said));
    if chip.clicked() {
        out.push(Request::CompareWith(project.clone(), None));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_path_is_a_design_and_the_rest_is_for_git() {
        let path = std::env::temp_dir().join("old.kicad_sch");
        let text = path.to_str().expect("a path of plain text");
        assert_eq!(typed(text), Some(Revision::Path(path.clone())));
        let branch = "s/old-board";
        assert_eq!(typed(branch), Some(Revision::Git(branch.to_owned())));
        assert_eq!(typed(""), None);
    }
}
