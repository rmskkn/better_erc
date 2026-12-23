//! What *File → Open* asks: the system's file dialogs, answered on a thread, and the dialog for a design whose files
//! are picked one by one.

use crate::session::Session;
use crate::task;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use ve_dash::Message;
use ve_theme::{ActionButton, Dialog, DialogOutcome, Tone, UiExt};

/// Picks that wait for the next frame
const PICKS_MAX: usize = 8;

/// The kinds of files the open dialog offers, the first one shown at first: a name and the ends of its files
const FILTERS: [(&str, &[&str]); 4] = [
    ("KiCad projects (.kicad_pro)", &["kicad_pro"]),
    (
        "KiCad schematics and boards (.kicad_sch, .kicad_pcb)",
        &["kicad_sch", "kicad_pcb"],
    ),
    (
        "Netlists (KiCad, Altium EDIF, OrCAD)",
        &["net", "xml", "edf", "edif", "edn", "dat"],
    ),
    ("All files", &["*"]),
];

/// Asks the system's dialogs and hands the answers on
pub(crate) struct Picker {
    session: Session,
    /// What the threads of the dialogs send; they have nothing else of the app
    picks: (SyncSender<Pick>, Receiver<Pick>),
    /// The netlist files being picked; `None` while that dialog is closed
    netlists: Option<NetlistFiles>,
    /// How often the netlist dialog was opened, which tells one from the next
    dialogs: u64,
}

/// What a person picked in a dialog of the system
enum Pick {
    /// Designs, each a project
    Open(Vec<PathBuf>),
    /// The main file for the netlist dialog of this number
    Main(u64, PathBuf),
    /// Files that go with it
    Others(u64, Vec<PathBuf>),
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
    pub(crate) fn new(session: Session) -> Picker {
        Picker {
            session,
            picks: sync_channel(PICKS_MAX),
            netlists: None,
            dialogs: 0,
        }
    }

    /// Asks for design files; each one opens as a project
    pub(crate) fn open_files(&self) {
        let asked = FILTERS
            .iter()
            .fold(
                dialog("Open KiCad projects or other designs"),
                |d, (name, ends)| d.add_filter(*name, ends),
            )
            .pick_files();
        self.answer(asked, |files| Pick::Open(paths(&files)));
    }

    /// Asks for a directory with one design in it
    pub(crate) fn open_folder(&self) {
        let asked = dialog("Open the KiCad project in a folder").pick_folder();
        self.answer(asked, |folder| Pick::Open(paths(&[folder])));
    }

    /// Shows the dialog for a design whose files are picked one by one
    pub(crate) fn open_netlists(&mut self) {
        self.dialogs += 1;
        self.netlists = Some(NetlistFiles::default());
    }

    /// Waits for a dialog's answer on a thread: the dialogs of the system block until the person is done
    fn answer<T: 'static>(
        &self,
        asked: impl Future<Output = Option<T>> + Send + 'static,
        pick: impl FnOnce(T) -> Pick + Send + 'static,
    ) {
        let picks = self.picks.0.clone();
        let wake = self.session.repainter();
        let started = task::spawn("berc-pick", move || {
            if let Some(picked) = pollster::block_on(asked)
                && picks.send(pick(picked)).is_ok()
                && let Some(wake) = wake
            {
                wake.repaint();
            }
        });
        if let Err(e) = started {
            let text = format!("The file dialog does not open: {e}");
            self.session.say(Message::new(Tone::Crit, text));
        }
    }

    /// Does what was picked since the last frame
    fn take(&mut self, pick: Pick) {
        match pick {
            Pick::Open(files) => {
                for file in files {
                    self.session.open(file, Vec::new());
                }
            }
            // The answer to a dialog that is closed is dropped
            Pick::Main(dialog, file) if dialog == self.dialogs => {
                if let Some(files) = &mut self.netlists {
                    files.main = Some(file);
                }
            }
            Pick::Others(dialog, picked) if dialog == self.dialogs => {
                if let Some(files) = &mut self.netlists {
                    for path in picked {
                        if !files.others.contains(&path) {
                            files.others.push(path);
                        }
                    }
                }
            }
            Pick::Main(..) | Pick::Others(..) => {}
        }
    }

    /// Takes in what was picked and draws the netlist dialog while it is open
    pub(crate) fn show(&mut self, ctx: &egui::Context) {
        while let Ok(pick) = self.picks.1.try_recv() {
            self.take(pick);
        }
        let Some(mut files) = self.netlists.clone() else {
            return;
        };
        let asked = Dialog::new("open-netlists", "Open netlist files").show(ctx, |ui, answers| {
            ui.muted_label(
                "One design in several files. Altium: the EDIF file is the main one, the WireList goes with it. \
                 OrCAD: the netlist is the main one, the library and the part list go with it.",
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let choose = ActionButton::new("Choose main file…", "The file with the nets");
                if ui.add(choose).clicked() {
                    self.pick_main();
                }
                if let Some(main) = &files.main {
                    file_label(ui, main);
                }
            });
            ui.horizontal(|ui| {
                let add = ActionButton::new("Add files…", "The files that go with the main one");
                if ui.add(add).clicked() {
                    self.pick_others();
                }
                if !files.others.is_empty() {
                    let clear = ActionButton::new("Clear", "Takes the added files off the list");
                    if ui.add(clear).clicked() {
                        files.others.clear();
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
            None => self.netlists = Some(files),
        }
    }

    fn pick_main(&self) {
        let number = self.dialogs;
        let asked = dialog("The main netlist file").pick_file();
        self.answer(asked, move |file| {
            Pick::Main(number, file.path().to_owned())
        });
    }

    fn pick_others(&self) {
        let number = self.dialogs;
        let asked = dialog("The files that go with it").pick_files();
        self.answer(asked, move |files| Pick::Others(number, paths(&files)));
    }
}

fn paths(files: &[rfd::FileHandle]) -> Vec<PathBuf> {
    files.iter().map(|f| f.path().to_owned()).collect()
}

fn dialog(title: &str) -> rfd::AsyncFileDialog {
    rfd::AsyncFileDialog::new().set_title(title)
}

/// A file by its name, cut to the room there is, the whole path on hover
fn file_label(ui: &mut egui::Ui, path: &Path) {
    let name = path.file_name().unwrap_or(path.as_os_str());
    ui.add(egui::Label::new(name.to_string_lossy()).truncate())
        .on_hover_text(path.display().to_string());
}
