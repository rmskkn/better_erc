//! A check run on a project path, the way `berc check`, the MCP server and the GUI start one: open the path through
//! the importer registry ([`erc_import`]), run the engine, compare with a baseline report, and decide the exit code
//! as data ([`Verdict`]). Nothing here prints; every failure is a [`CheckError`].

use crate::ctx::{Availability, Config, Ctx};
use crate::engine::{RunError, RunOptions, run_imported};
use crate::finding::{BaselineState, Finding};
use crate::kicad_libraries::KicadLibraries;
use crate::meta::{Need, Severity};
use crate::project_file::edit::{Edit, EditError, Seen};
use crate::project_file::waiver::{self, Accepted};
use crate::project_file::{self, ProjectFile, ProjectFileError};
use crate::report::Note;
use crate::report::{Render, Report, SCHEMA_VERSION};
use erc_import::Registry;
use erc_model::{
    BoardId, Confidence, DirFiles, Files, ImportError, ImportOptions, Imported, Importer, MemFiles,
    Source, Time,
};
use erc_parts::{LockError, PartsLock};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A design opened from a path: which file of which directory, read by which importer
pub struct Project {
    /// The directory the design's files are relative to
    pub dir: PathBuf,
    /// The main file in `dir` (`board.kicad_pro`)
    pub main: String,
    /// The importer's name (`kicad`, `altium`)
    pub importer: &'static str,
    pub imported: Imported,
    /// The better_erc project file beside the design (CFG-2), when there is one
    pub file: Option<ProjectFile>,
    /// The parts snapshot beside the design (CFG-9), when there is one
    pub parts: Option<Arc<PartsLock>>,
    /// The font texts that name none were measured in; `None`: KiCad's stroke font
    pub font: Option<String>,
    /// What it was opened with, for [`Project::reopen_with`]
    opened: OpenOptions,
}

/// What an open needs besides the files: what decides the font texts that name none are measured in. The
/// project file's `drawing.font` is under the caller's settings and over KiCad's default font.
#[derive(Clone, Debug, Default)]
pub struct OpenOptions {
    /// Settings over the project file's (`--set`, an editor's); of these only `drawing.font` is read at the open
    pub config: Config,
    /// KiCad's default font (eeschema's `appearance.default_font`, `erc_kicad::settings::default_font`) when no
    /// setting names one; `None`: KiCad's stroke font
    pub kicad_font: Option<String>,
    /// Directories whose font files are looked in before the system's
    pub font_dirs: Vec<PathBuf>,
    /// Where the design's and its linked boards' imports come from; `None`: each open imports them itself
    pub boards: Option<Arc<dyn BoardSource>>,
}

/// Gives an open its imports: a session with several projects keeps them, so a board opened alone and linked to
/// another is imported once
pub trait BoardSource: fmt::Debug + Send + Sync {
    /// What `request` imports, now or earlier. A kept import must be of the same request with the same contents of
    /// every file it read.
    ///
    /// # Errors
    ///
    /// What [`ImportRequest::run`] gives.
    fn import(&self, request: &ImportRequest) -> Result<Arc<Imported>, ImportError>;
}

/// One import an open asks for
pub struct ImportRequest<'a> {
    /// The directory `files` are relative to
    pub dir: &'a Path,
    /// The main file in `dir`
    pub main: &'a str,
    pub files: &'a dyn Files,
    /// The importer the registry picked
    pub importer: &'a dyn Importer,
    pub options: &'a ImportOptions,
}

impl ImportRequest<'_> {
    /// Imports the design from its files
    ///
    /// # Errors
    ///
    /// A file is missing or cannot be read as the importer's format.
    pub fn run(&self) -> Result<Imported, ImportError> {
        let source = Source::new(self.main, self.files);
        self.importer.import(&source, self.options)
    }

    /// The import from `boards`, or [`ImportRequest::run`] without one
    pub(crate) fn from(&self, boards: Option<&dyn BoardSource>) -> Result<Imported, ImportError> {
        match boards {
            Some(boards) => boards.import(self).map(Arc::unwrap_or_clone),
            None => self.run(),
        }
    }
}

/// Whether an open reads the parts snapshot
#[derive(Clone, Copy)]
enum Parts {
    Read,
    Skip,
}

/// A directory's files with some replaced
struct Overlay<'e> {
    dir: DirFiles,
    edited: &'e BTreeMap<String, Vec<u8>>,
}

impl Files for Overlay<'_> {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.edited
            .get(path)
            .cloned()
            .or_else(|| self.dir.read(path))
    }

    fn list(&self) -> Vec<String> {
        self.dir.list()
    }
}

/// What a check run does besides the engine's [`RunOptions`]
#[derive(Clone, Debug)]
pub struct CheckOptions {
    /// Variant, the checks to run (`only`), the project's overrides
    pub run: RunOptions,
    /// Needs that must be available on every board; a missing one makes the verdict [`Exit::Unavailable`]
    pub require: Vec<Need>,
    /// Findings of this severity or worse fail the run (with a baseline: only the new ones)
    pub fail_on: Severity,
    /// A previous report to compare with ([`read_baseline`])
    pub baseline: Option<Report>,
    /// The day waiver expiries are judged on
    pub today: Time,
}

impl Default for CheckOptions {
    fn default() -> CheckOptions {
        CheckOptions {
            run: RunOptions::default(),
            require: Vec::new(),
            fail_on: Severity::Error,
            baseline: None,
            today: today(),
        }
    }
}

/// What a check run produced: the report (compared with the baseline when there was one) and the verdict
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CheckRun {
    pub dir: PathBuf,
    pub main: String,
    pub importer: String,
    pub report: Report,
    pub verdict: Verdict,
}

/// The outcome of a run as a CI job sees it
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verdict {
    pub exit: Exit,
    /// The `fail_on` the run had
    pub fail_on: Severity,
    /// Findings at or above `fail_on` (with a baseline: the new ones only)
    pub failing: usize,
    /// Required needs that a board lacks
    pub unavailable: Vec<Unavailable>,
}

/// The exit code of a run. A run that could not start ([`CheckError`]) is [`CheckError::EXIT_CODE`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Exit {
    /// 0: nothing at or above `fail_on`, every required need there
    Clean,
    /// 1: findings at or above `fail_on`
    Findings,
    /// 3: a required need is not available (before findings: the run did not check what it was asked to)
    Unavailable,
}

impl Exit {
    pub fn code(self) -> u8 {
        match self {
            Exit::Clean => 0,
            Exit::Findings => 1,
            Exit::Unavailable => 3,
        }
    }
}

/// A required need a board does not have
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unavailable {
    /// [`Need::slug`]
    pub need: String,
    pub board: String,
    /// Why, and what would provide it
    pub why: String,
}

/// Where a check run is, for a progress display
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Reading the design (the main file)
    Importing(String),
    /// Running the checks
    Checking,
}

/// The files a design opens from, for the messages that refuse another one
const DESIGN_FILES: &str = "berc opens a .kicad_pro, .kicad_sch, .kicad_pcb, KiCad netlist, Altium EDIF, OrCAD pstxnet or PnP file";

/// The files beside a design that carry its name: its settings and rules
const COMPANIONS: [&str; 3] = [".berc.toml", ".kicad_prl", ".kicad_dru"];

/// Why a check run could not start: a usage or import error, exit code 2
#[derive(Debug)]
pub enum CheckError {
    /// The path does not exist
    NotFound(PathBuf),
    /// No file in the directory is a design an importer reads
    NoDesign(PathBuf),
    /// Several files in the directory could each be the design
    Ambiguous {
        dir: PathBuf,
        candidates: Vec<String>,
    },
    /// The importer failed on the design
    Import { file: PathBuf, error: ImportError },
    /// The run options do not fit the design (an unknown variant or check)
    Run(RunError),
    /// The baseline report cannot be read
    Baseline { file: PathBuf, message: String },
    /// The project file beside the design is wrong (CFG-2)
    ProjectFile {
        dir: PathBuf,
        error: ProjectFileError,
    },
    /// The parts snapshot beside the design cannot be read (CFG-9)
    PartsLock { dir: PathBuf, error: LockError },
    /// A file a path setting names cannot be read (`drawing.notes`)
    Setting(String),
}

impl CheckError {
    pub const EXIT_CODE: u8 = 2;
}

impl fmt::Display for CheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CheckError::NotFound(p) => write!(f, "{}: no such file or directory", p.display()),
            CheckError::NoDesign(p) => {
                write!(f, "{}: no design here ({DESIGN_FILES})", p.display())
            }
            CheckError::Ambiguous { dir, candidates } => write!(
                f,
                "{}: several files could be the design, name one: {}",
                dir.display(),
                candidates.join(", ")
            ),
            CheckError::Import { file, error } => match error {
                // The error names the file relative to the project directory; say where that is
                ImportError::Missing(p) => {
                    write!(f, "{}: no such file", file.with_file_name(p).display())
                }
                ImportError::Unsupported(_) => {
                    write!(f, "{}: not a design file ({DESIGN_FILES})", file.display())
                }
                ImportError::Invalid { .. } => write!(f, "{} ({})", error, file.display()),
            },
            CheckError::Run(e) => e.fmt(f),
            CheckError::Baseline { file, message } => {
                write!(f, "baseline {}: {message}", file.display())
            }
            CheckError::ProjectFile { dir, error } => in_dir(f, dir, error),
            CheckError::PartsLock { dir, error } => in_dir(f, dir, error),
            CheckError::Setting(message) => f.write_str(message),
        }
    }
}

/// An error naming a file relative to `dir`, with `dir` in front
fn in_dir(f: &mut fmt::Formatter<'_>, dir: &Path, error: &dyn fmt::Display) -> fmt::Result {
    if dir.as_os_str().is_empty() || dir == Path::new(".") {
        error.fmt(f)
    } else {
        write!(f, "{}/{error}", dir.display())
    }
}

impl std::error::Error for CheckError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CheckError::Import { error, .. } => Some(error),
            CheckError::Run(e) => Some(e),
            CheckError::ProjectFile { error, .. } => Some(error),
            CheckError::PartsLock { error, .. } => Some(error),
            _ => None,
        }
    }
}

impl From<RunError> for CheckError {
    fn from(e: RunError) -> CheckError {
        CheckError::Run(e)
    }
}

impl Project {
    /// Opens a design: a file (any file an importer reads), or a directory with one design in it (its
    /// `.kicad_pro` when there is exactly one, else the one file an importer is surest about). A design's settings
    /// file opens the design ([`design_of`]).
    /// Texts are measured in the font the project file names, else in KiCad's stroke font.
    pub fn open(path: &Path) -> Result<Project, CheckError> {
        Project::open_with(path, &OpenOptions::default(), &mut |_| {})
    }

    /// [`Project::open`] with `opts`, telling `progress` when the import starts
    pub fn open_with(
        path: &Path,
        opts: &OpenOptions,
        progress: &mut dyn FnMut(Stage),
    ) -> Result<Project, CheckError> {
        Project::open_dir(path, opts, Parts::Read, progress)
    }

    /// [`Project::open`] without reading the parts snapshot, for a refresh that replaces it (CFG-9)
    pub fn open_without_parts(path: &Path) -> Result<Project, CheckError> {
        Project::open_dir(path, &OpenOptions::default(), Parts::Skip, &mut |_| {})
    }

    fn open_dir(
        path: &Path,
        opts: &OpenOptions,
        parts: Parts,
        progress: &mut dyn FnMut(Stage),
    ) -> Result<Project, CheckError> {
        let design = design_of(path);
        let path = design.as_path();
        let registry = Registry::default();
        let meta = std::fs::metadata(path).map_err(|_| CheckError::NotFound(path.to_path_buf()))?;
        let (dir, main) = if meta.is_dir() {
            let main = pick_main(&registry, path)?;
            (path.to_path_buf(), main)
        } else {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| CheckError::NotFound(path.to_path_buf()))?
                .to_string();
            let dir = match path.parent() {
                Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
                _ => PathBuf::from("."),
            };
            (dir, name)
        };
        let files = DirFiles(dir.clone());
        Project::import(&registry, dir, main, &files, opts, parts, progress)
    }

    /// Opens a design whose files were picked one by one, from anywhere (a GUI's file dialogs): `main` (an Altium
    /// EDIF, an OrCAD pstxnet) with `others` beside it (the WireList, pstxprt, pstchip), each by its file name, as
    /// if they were in `main`'s directory
    pub fn open_files(main: &Path, others: &[PathBuf]) -> Result<Project, CheckError> {
        let mut files = MemFiles::default();
        let mut name_of = |p: &Path| -> Result<String, CheckError> {
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| CheckError::NotFound(p.to_path_buf()))?
                .to_string();
            let bytes = std::fs::read(p).map_err(|_| CheckError::NotFound(p.to_path_buf()))?;
            files.0.insert(name.clone(), bytes);
            Ok(name)
        };
        let main_name = name_of(main)?;
        for o in others {
            name_of(o)?;
        }
        let dir = match main.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => PathBuf::from("."),
        };
        Project::import(
            &Registry::default(),
            dir,
            main_name,
            &files,
            &OpenOptions::default(),
            Parts::Read,
            &mut |_| {},
        )
    }

    /// The same design read again with some of its files replaced: `edited` by path relative to [`Project::dir`],
    /// the rest from the directory. What a change to the files would make of the design, before writing it.
    pub fn reopen_with(&self, edited: &BTreeMap<String, Vec<u8>>) -> Result<Project, CheckError> {
        Project::open_edited(&self.dir.join(&self.main), edited, &self.opened)
    }

    /// Opens the design file `main` with some of its directory's files replaced by `edited` (paths relative to
    /// `main`'s directory): an editor's unsaved sheets checked against the project on disk, in one import
    pub fn open_edited(
        main: &Path,
        edited: &BTreeMap<String, Vec<u8>>,
        opts: &OpenOptions,
    ) -> Result<Project, CheckError> {
        let name = main
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| CheckError::NotFound(main.to_path_buf()))?
            .to_owned();
        let dir = match main.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
            _ => PathBuf::from("."),
        };
        let files = Overlay {
            dir: DirFiles(dir.clone()),
            edited,
        };
        Project::import(
            &Registry::default(),
            dir,
            name,
            &files,
            opts,
            Parts::Read,
            &mut |_| {},
        )
    }

    fn import(
        registry: &Registry,
        dir: PathBuf,
        main: String,
        files: &dyn Files,
        opts: &OpenOptions,
        parts: Parts,
        progress: &mut dyn FnMut(Stage),
    ) -> Result<Project, CheckError> {
        let src = Source::new(main.clone(), files);
        let file = dir.join(&main);
        let Some((importer, _)) = registry.pick(&src) else {
            return Err(CheckError::Import {
                error: ImportError::Unsupported(main),
                file,
            });
        };
        let project_file =
            match project_file::find(&dir, &main) {
                Some(name) => Some(project_file::load(&dir, &name).map_err(|error| {
                    CheckError::ProjectFile {
                        dir: dir.clone(),
                        error,
                    }
                })?),
                None => None,
            };
        let mut project_file = project_file;
        let font = font(opts, project_file.as_ref());
        let import = ImportOptions {
            default_font: font.clone(),
            font_dirs: opts.font_dirs.clone(),
            ..ImportOptions::default()
        };
        if let Some(pf) = &mut project_file {
            // Boards linked to the design's parts (NET-13), read like the design
            pf.read_linked_from(&dir, &import, opts.boards.as_deref())
                .map_err(|error| CheckError::ProjectFile {
                    dir: dir.clone(),
                    error,
                })?;
        }
        progress(Stage::Importing(main.clone()));
        let request = ImportRequest {
            dir: &dir,
            main: &main,
            files,
            importer,
            options: &import,
        };
        let imported = request
            .from(opts.boards.as_deref())
            .map_err(|error| CheckError::Import { file, error })?;
        let file = project_file;
        let lock_name = file
            .as_ref()
            .map_or(erc_parts::lock::FILE_NAME, |f| f.parts.lock_path());
        let parts = match parts {
            Parts::Skip => None,
            Parts::Read => read_lock(files, lock_name)
                .map_err(|error| CheckError::PartsLock {
                    dir: dir.clone(),
                    error,
                })?
                .map(Arc::new),
        };
        Ok(Project {
            dir,
            main,
            importer: importer.name(),
            imported,
            file,
            parts,
            font,
            opened: opts.clone(),
        })
    }

    /// Notes on the project file after a run with `opts`: its warnings, nets no board has, waivers that met no
    /// finding though their check ran, or did not apply
    fn file_notes(&self, file: &ProjectFile, opts: &RunOptions, report: &Report) -> Vec<Note> {
        let config = &opts.config;
        let note = |message: String| Note {
            kind: "project".into(),
            at: file.file.clone(),
            message,
        };
        let mut notes: Vec<Note> = file
            .warnings
            .iter()
            .map(|w| {
                let prefix = format!("{}: ", file.file);
                note(w.strip_prefix(&prefix).unwrap_or(w).to_owned())
            })
            .collect();
        for name in config.nets.keys() {
            let found = self
                .imported
                .design
                .boards
                .iter()
                .any(|b| b.nets.iter().any(|n| n.name == *name));
            if !found {
                notes.push(note(format!(
                    "nets.{}: no board has a net of this name",
                    project_file::nets::toml_key(name)
                )));
            }
        }
        notes.extend(
            project_file::intent::absent_connectors(config, &self.imported.design)
                .into_iter()
                .map(note),
        );
        let absent = project_file::power_states::absent_nets(config, &self.imported.design);
        notes.extend(absent.into_iter().map(note));
        let mut part_errors: Vec<String> = (0..self.imported.design.boards.len())
            .map(|i| Ctx::new(&self.imported.design, BoardId::from_index(i), None, config))
            .flat_map(|cx| cx.part_data().errors.clone())
            .map(|e| e.to_string())
            .collect();
        part_errors.sort();
        part_errors.dedup();
        notes.extend(part_errors.into_iter().map(note));
        for o in &report.waivers {
            let w = &o.waiver;
            let what = format!(
                "waiver of {} ({}, {})",
                w.fingerprint,
                w.who,
                waiver::day(w.date)
            );
            let message = match &o.status {
                None if !waiver::judged(w, report, &opts.only) => continue,
                None => format!(
                    "{what} matched no finding: the finding is gone or its subjects changed"
                ),
                Some(waiver::WaiverStatus::Applied) => continue,
                Some(waiver::WaiverStatus::Stale { was, now }) => format!(
                    "{what} is stale, the finding stands: its inputs changed ({was} then, {} now)",
                    now.as_deref().unwrap_or("no hash")
                ),
                Some(waiver::WaiverStatus::Expired) => format!(
                    "{what} expired on {}, the finding stands",
                    w.expires.map_or_else(String::new, waiver::day)
                ),
            };
            notes.push(note(message));
        }
        notes
    }

    /// Adds a waiver of each of `findings` to the project file (creating `<name>.berc.toml` beside the design when
    /// there is none), pinned to the finding's input hash, and names the board when the design has several; the
    /// waivers and the file written
    pub fn waive(
        &self,
        findings: &[&Finding],
        accepted: &Accepted,
    ) -> Result<(Vec<waiver::Waiver>, PathBuf), EditError> {
        let boards = self.imported.design.boards.len();
        let waivers: Vec<waiver::Waiver> = findings
            .iter()
            .map(|finding| waiver::Waiver::of(finding, boards, accepted))
            .collect();
        let edits: Vec<Edit> = waivers.iter().cloned().map(Edit::AddWaiver).collect();
        let path = project_file::write(&self.dir, &self.main, &self.seen(), &edits)?;
        Ok((waivers, path))
    }

    /// The project file this was read with, for [`project_file::write`]
    pub fn seen(&self) -> Seen {
        self.file
            .as_ref()
            .map_or(Seen::Absent, |file| file.seen.clone())
    }

    /// Where the parts snapshot is: the project file's `[parts] lock`, else `parts.lock.toml`, in [`Project::dir`]
    pub fn parts_lock_path(&self) -> PathBuf {
        let name = self
            .file
            .as_ref()
            .map_or(erc_parts::lock::FILE_NAME, |f| f.parts.lock_path());
        self.dir.join(name)
    }

    /// The variant names of every board, sorted, once each
    pub fn variants(&self) -> Vec<String> {
        let mut v: Vec<String> = self
            .imported
            .design
            .boards
            .iter()
            .flat_map(|b| b.variants.iter().map(|v| v.name.clone()))
            .collect();
        v.sort();
        v.dedup();
        v
    }

    /// The settings a run uses: the project file's, with `over` (the caller's, `--set`) on top
    pub fn config(&self, over: &Config) -> Config {
        let mut config = self
            .file
            .as_ref()
            .map_or_else(Config::default, |f| f.config.clone());
        config.overlay(over);
        config
    }

    /// Runs the checks with the project file's settings under the caller's and the files the path settings name
    /// read from the project directory, compares with the baseline, applies the project file's waivers and decides
    /// the verdict
    pub fn check(&self, opts: &CheckOptions) -> Result<CheckRun, CheckError> {
        let mut run = RunOptions {
            config: self.config(&opts.run.config),
            parts: opts.run.parts.clone().or_else(|| self.parts.clone()),
            ..opts.run.clone()
        };
        if run.libraries.is_none() && crate::libraries::asked(&run.config) {
            run.libraries = Some(Arc::new(KicadLibraries::of_project(&self.dir)));
        }
        run.config
            .read_paths(&self.dir)
            .map_err(CheckError::Setting)?;
        let mut report = run_imported(&self.imported, &run)?;
        if let Some(b) = &opts.baseline {
            report.compare(b);
        }
        if let Some(file) = &self.file {
            waiver::apply(&mut report, &file.waivers, opts.today);
            let notes = self.file_notes(file, &run, &report);
            report.notes.extend(notes);
        }
        let mut unavailable = Vec::new();
        for need in &opts.require {
            for (bi, board) in self.imported.design.boards.iter().enumerate() {
                let variant = opts
                    .run
                    .variant
                    .as_ref()
                    .and_then(|v| board.variant_by_name(v));
                let cx = Ctx::new(
                    &self.imported.design,
                    erc_model::BoardId::from_index(bi),
                    variant,
                    &run.config,
                )
                .with_parts(run.parts.as_deref())
                .with_libraries(run.libraries.as_deref());
                if let Availability::Missing { why } = cx.availability(*need) {
                    unavailable.push(Unavailable {
                        need: need.slug(),
                        board: board.name.clone(),
                        why,
                    });
                }
            }
        }
        let verdict = verdict(&report, opts.fail_on, unavailable);
        Ok(CheckRun {
            dir: self.dir.clone(),
            main: self.main.clone(),
            importer: self.importer.to_string(),
            report,
            verdict,
        })
    }
}

/// The font texts that name none are measured in: the caller's `drawing.font`, the project file's, KiCad's
/// default; `None` for KiCad's stroke font
fn font(opts: &OpenOptions, file: Option<&ProjectFile>) -> Option<String> {
    let key = crate::draw::FONT.name;
    let named = opts
        .config
        .text(key)
        .or_else(|| file.and_then(|f| f.config.text(key)))
        .or(opts.kicad_font.as_deref())?;
    let stroke = named.is_empty() || named.eq_ignore_ascii_case("KiCad Font");
    (!stroke).then(|| named.to_owned())
}

/// The parts snapshot `name` among the design's files, when it is there
fn read_lock(files: &dyn Files, name: &str) -> Result<Option<PartsLock>, LockError> {
    let Some(bytes) = files.read(name) else {
        return Ok(None);
    };
    if bytes.len() as u64 > erc_parts::lock::FILE_SIZE_BYTES_MAX {
        return Err(LockError::TooLarge {
            file: name.to_owned(),
            size_bytes: bytes.len() as u64,
        });
    }
    let text = String::from_utf8(bytes).map_err(|e| LockError::Read {
        file: name.to_owned(),
        error: std::io::Error::new(std::io::ErrorKind::InvalidData, e),
    })?;
    PartsLock::parse(name, &text).map(Some)
}

/// An output format of a check run
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// [`Report::to_text`], coloured on request
    Text,
    /// [`Report::to_json`], schema [`SCHEMA_VERSION`]
    Json,
    /// [`Report::to_sarif`] with the project directory as the URI base
    Sarif,
    /// [`Report::to_markdown`], for a PR comment
    Md,
}

impl CheckRun {
    /// The report in `format`, as `render` says; JSON is always the whole report
    pub fn render(&self, format: Format, render: Render) -> String {
        match format {
            Format::Text => self.report.to_text_with(render),
            Format::Json => self.report.to_json() + "\n",
            Format::Sarif => {
                self.report
                    .to_sarif_with(&uri_base(&self.dir), &self.main, render)
                    + "\n"
            }
            Format::Md => self.report.to_markdown_with(render),
        }
    }
}

/// The project directory as the prefix of SARIF URIs: a relative directory as it is (`hw/board/`, empty for
/// `.`), an absolute one relative to the current directory when it is inside it (CI runs from the repository
/// root), else a `file://` URI
pub fn uri_base(dir: &Path) -> String {
    let rel = if dir.is_absolute() {
        match std::env::current_dir()
            .ok()
            .and_then(|cwd| dir.strip_prefix(cwd).ok().map(Path::to_path_buf))
        {
            Some(r) => r,
            None => {
                let abs = dir.to_string_lossy().replace('\\', "/");
                let abs = abs.trim_end_matches('/');
                return format!("file://{}/", crate::report::sarif::uri_encode(abs));
            }
        }
    } else {
        dir.to_path_buf()
    };
    let parts: Vec<String> = rel
        .components()
        .filter(|c| !matches!(c, std::path::Component::CurDir))
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!("{}/", crate::report::sarif::uri_encode(&parts.join("/")))
    }
}

/// Opens `path` and runs the checks on it: [`Project::open_with`] and [`Project::check`] in one
pub fn check_path(
    path: &Path,
    open: &OpenOptions,
    opts: &CheckOptions,
    progress: &mut dyn FnMut(Stage),
) -> Result<CheckRun, CheckError> {
    let project = Project::open_with(path, open, progress)?;
    progress(Stage::Checking);
    project.check(opts)
}

/// Reads a previous JSON report as a baseline; a report of another schema version is refused
pub fn read_baseline(file: &Path) -> Result<Report, CheckError> {
    let err = |message: String| CheckError::Baseline {
        file: file.to_path_buf(),
        message,
    };
    let text = std::fs::read_to_string(file).map_err(|e| err(e.to_string()))?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| err(format!("not JSON: {e}")))?;
    match value.get("schema").and_then(|s| s.as_u64()) {
        Some(v) if v == u64::from(SCHEMA_VERSION) => {}
        Some(v) => {
            return Err(err(format!(
                "report schema {v}, this better_erc reads schema {SCHEMA_VERSION}"
            )));
        }
        None => return Err(err("not a better_erc report (no `schema`)".into())),
    }
    Report::from_json(&text).map_err(|e| err(e.to_string()))
}

/// The verdict on a report: a missing required need first, then findings at or above `fail_on` (only the new
/// ones when the report was compared with a baseline); candidates never count. Each finding is judged by the severity
/// its own check gave it; those with one cause ([`crate::cause`]) count as one.
pub fn verdict(report: &Report, fail_on: Severity, unavailable: Vec<Unavailable>) -> Verdict {
    let failing: BTreeSet<_> = report
        .findings
        .iter()
        .filter(|f| f.severity() <= fail_on)
        .filter(|f| f.baseline != Some(BaselineState::Unchanged))
        .filter(|f| !f.waived())
        .map(|f| {
            let shown = f
                .folded_into
                .as_ref()
                .map_or(&f.fingerprint, |r| &r.fingerprint);
            (&f.board, &f.state, shown)
        })
        .collect();
    let failing = failing.len();
    let exit = if !unavailable.is_empty() {
        Exit::Unavailable
    } else if failing > 0 {
        Exit::Findings
    } else {
        Exit::Clean
    };
    Verdict {
        exit,
        fail_on,
        failing,
        unavailable,
    }
}

/// The findings and candidates of a report that `check` and `subjects` pick: `check` is a finding id (`#k3f`, a
/// prefix of its full id, [`crate::short_id`]), a full fingerprint (`I2C-1:net /SDA|part R5`), or a check id with
/// subject names that each name one of the finding's subjects (`R5`, or `part R5`)
pub fn select<'r>(report: &'r Report, check: &str, subjects: &[String]) -> Vec<&'r Finding> {
    report
        .findings
        .iter()
        .chain(&report.candidates)
        .filter(|f| {
            if crate::short_id::is_query(check) {
                return crate::short_id::matches(f, check);
            }
            if check.contains(':') {
                return f.fingerprint == check;
            }
            f.check.eq_ignore_ascii_case(check)
                && subjects.iter().all(|s| {
                    f.subjects
                        .iter()
                        .any(|x| x.name == *s || x.to_string() == *s)
                })
        })
        .collect()
}

/// Today, UTC, from the system clock
pub fn today() -> Time {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let secs = i64::try_from(secs).expect("the clock is within i64 seconds");
    Time(secs - secs.rem_euclid(86_400))
}

/// The design a file belongs to: `board.kicad_pro` for its `board.berc.toml`, `board.kicad_prl` or
/// `board.kicad_dru`, the directory for its `berc.toml`; `path` itself for every other file
pub fn design_of(path: &Path) -> PathBuf {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return path.to_path_buf();
    };
    let dir = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    if name == project_file::FALLBACK_NAME {
        return dir;
    }
    let Some(stem) = COMPANIONS.iter().find_map(|end| name.strip_suffix(end)) else {
        return path.to_path_buf();
    };
    let project = dir.join(format!("{stem}.kicad_pro"));
    if project.is_file() {
        return project;
    }
    let designs = Registry::default().scan(&DirFiles(dir.clone()));
    let named = designs
        .iter()
        .find(|d| d.main.rsplit_once('.').is_some_and(|(s, _)| s == stem));
    // Without a design of the name the refusal names the file that was asked for
    named.map_or_else(|| path.to_path_buf(), |d| dir.join(&d.main))
}

/// The design file of a directory
pub(crate) fn pick_main(registry: &Registry, dir: &Path) -> Result<String, CheckError> {
    let candidates = registry.scan(&DirFiles(dir.to_path_buf()));
    let projects: Vec<&str> = candidates
        .iter()
        .filter(|c| c.main.ends_with(".kicad_pro"))
        .map(|c| c.main.as_str())
        .collect();
    if let [one] = projects[..] {
        return Ok(one.to_string());
    }
    let best = candidates.first().map_or(Confidence::No, |c| c.confidence);
    let top: Vec<String> = candidates
        .iter()
        .filter(|c| c.confidence == best)
        .map(|c| c.main.clone())
        .collect();
    match top.len() {
        0 => Err(CheckError::NoDesign(dir.to_path_buf())),
        1 => Ok(top.into_iter().next().expect("one")),
        _ => Err(CheckError::Ambiguous {
            dir: dir.to_path_buf(),
            candidates: top,
        }),
    }
}
