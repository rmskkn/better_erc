//! What *File → Open* asks: the system's file dialogs, answered on a thread, and the dialog for a design whose files
//! are picked one by one.

use crate::session::Session;
use crate::task;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use ve_app::Repainter;
use ve_dash::{Message, Messages};
use ve_theme::{ActionButton, Dialog, DialogOutcome, Tone, UiExt};

/// Asks the system's dialogs and hands the answers on
pub(crate) struct Picker {
    session: Session,
    messages: Messages,
    repainter: Repainter,
    /// The netlist files being picked; `None` while that dialog is closed
    netlists: Option<Arc<Mutex<NetlistFiles>>>,
}

/// The files of one design, picked one by one
#[derive(Clone, Default)]
struct NetlistFiles {
    main: Option<PathBuf>,
    others: Vec<PathBuf>,
}

enum Answer {
    Open,
    Cancel,
}

impl Picker {
    pub(crate) fn new(session: Session, messages: Messages, repainter: Repainter) -> Picker {
        Picker {
            session,
            messages,
            repainter,
            netlists: None,
        }
    }

    /// Asks for design files; each one opens as a project
    pub(crate) fn open_files(&self) {
        let session = self.session.clone();
        let asked = dialog("Open designs").pick_files();
        self.answer(asked, move |files| {
            for file in files {
                session.open(file.path().to_owned(), Vec::new());
            }
        });
    }

    /// Asks for a directory with one design in it
    pub(crate) fn open_folder(&self) {
        let session = self.session.clone();
        let asked = dialog("Open the design in a folder").pick_folder();
        self.answer(asked, move |folder| {
            session.open(folder.path().to_owned(), Vec::new());
        });
    }

    /// Shows the dialog for a design whose files are picked one by one
    pub(crate) fn open_netlists(&mut self) {
        self.netlists = Some(Arc::default());
    }

    /// Waits for a dialog's answer on a thread: the dialogs of the system block until the person is done
    fn answer<T: 'static>(
        &self,
        asked: impl Future<Output = Option<T>> + Send + 'static,
        take: impl FnOnce(T) + Send + 'static,
    ) {
        let repainter = self.repainter.clone();
        let started = task::spawn("berc-pick", move || {
            if let Some(picked) = pollster::block_on(asked) {
                take(picked);
                repainter.repaint();
            }
        });
        if let Err(e) = started {
            let text = format!("The file dialog does not open: {e}");
            self.messages.push(Message::new(Tone::Crit, text));
        }
    }

    /// Draws the netlist dialog while it is open
    pub(crate) fn show(&mut self, ctx: &egui::Context) {
        let Some(shared) = self.netlists.clone() else {
            return;
        };
        let mut files = lock(&shared).clone();
        let asked = Dialog::new("open-netlists", "Open netlist files").show(ctx, |ui, answers| {
            ui.muted_label(
                "One design in several files. Altium: the EDIF file is the main one, the WireList goes with it. \
                 OrCAD: the netlist is the main one, the library and the part list go with it.",
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let choose = ActionButton::new("Choose main file…", "The file with the nets");
                if ui.add(choose).clicked() {
                    self.pick_main(&shared);
                }
                if let Some(main) = &files.main {
                    file_label(ui, main);
                }
            });
            ui.horizontal(|ui| {
                let add = ActionButton::new("Add files…", "The files that go with the main one");
                if ui.add(add).clicked() {
                    self.pick_others(&shared);
                }
                if !files.others.is_empty() {
                    let clear = ActionButton::new("Clear", "Takes the added files off the list");
                    if ui.add(clear).clicked() {
                        files.others.clear();
                        lock(&shared).others.clear();
                    }
                }
            });
            for other in &files.others {
                file_label(ui, other);
            }
            answers.button(ActionButton::new("Cancel", "Opens nothing"), Answer::Cancel);
            let open = ActionButton::new("Open", "Reads the files as one project").primary();
            let open = match files.main {
                Some(_) => open,
                None => open.disabled_because(Some("Choose the main file first")),
            };
            answers.button(open, Answer::Open);
        });
        match asked {
            Some(DialogOutcome::Answer(Answer::Open)) => {
                if let Some(main) = files.main {
                    self.session.open(main, files.others);
                }
                self.netlists = None;
            }
            Some(DialogOutcome::Answer(Answer::Cancel) | DialogOutcome::Dismissed) => {
                self.netlists = None;
            }
            None => {}
        }
    }

    fn pick_main(&self, files: &Arc<Mutex<NetlistFiles>>) {
        let files = files.clone();
        let asked = dialog("The main netlist file").pick_file();
        self.answer(asked, move |file| {
            lock(&files).main = Some(file.path().to_owned());
        });
    }

    fn pick_others(&self, files: &Arc<Mutex<NetlistFiles>>) {
        let files = files.clone();
        let asked = dialog("The files that go with it").pick_files();
        self.answer(asked, move |picked| {
            let mut files = lock(&files);
            for file in picked {
                let path = file.path().to_owned();
                if !files.others.contains(&path) {
                    files.others.push(path);
                }
            }
        });
    }
}

fn dialog(title: &str) -> rfd::AsyncFileDialog {
    rfd::AsyncFileDialog::new().set_title(title)
}

fn lock(files: &Mutex<NetlistFiles>) -> std::sync::MutexGuard<'_, NetlistFiles> {
    files.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A file by its name, cut to the room there is, the whole path on hover
fn file_label(ui: &mut egui::Ui, path: &Path) {
    let name = path.file_name().unwrap_or(path.as_os_str());
    ui.add(egui::Label::new(name.to_string_lossy()).truncate())
        .on_hover_text(path.display().to_string());
}
