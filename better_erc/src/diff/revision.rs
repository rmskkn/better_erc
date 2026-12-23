//! Two revisions of a design compared (VIEW-50): the open one against an older one, by nets, parts and BOM lines. The
//! Compare page draws a [`DesignDiff`].
//!
//! [`compare`] looks at the first board of each design, the one its own files draw, as the base design mounts it. A
//! variant's overrides are fields of the part (`Value (variant Lite)`). Virtual parts (`#PWR01`) are left out.

use crate::Project;
use erc_import::Registry;
use erc_model::netcmp::{self, NetDiff};
use erc_model::{
    Board, Design, Files, ImportError, ImportOptions, PartFlags, PartId, Source, View, natural_cmp,
};
use erc_parts::mpn::mpns;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The largest file read from a git revision
pub const REVISION_FILE_SIZE_BYTES_MAX: u64 = 256 << 20;

/// Where the older revision of a design is
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Revision {
    /// Another design: a file, or a directory with one design
    Path(PathBuf),
    /// The open design as a commit, a branch or a tag of its git repository has it
    Git(String),
}

impl fmt::Display for Revision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Revision::Path(path) => path.display().fmt(f),
            Revision::Git(rev) => f.write_str(rev),
        }
    }
}

/// What changed from the older revision to the open design
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DesignDiff {
    /// The nets as the pins they connect, `a` the older revision
    pub nets: NetDiff,
    /// By designator in natural order
    pub parts: Vec<PartChange>,
    /// By what is ordered
    pub bom: Vec<BomChange>,
}

/// A part that is not the same in both
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartChange {
    pub designator: String,
    pub kind: PartChangeKind,
}

/// How a part changed
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartChangeKind {
    Added,
    Removed,
    /// In both, with these fields changed
    Fields(Vec<FieldChange>),
}

/// A field of a part (`Value`, `Footprint`, `Mpn1`), its library symbol (`Symbol`), or a flag as KiCad's dialog names
/// it (`DNP`, `Exclude from BOM`), `yes` or `no`. What a variant overrides has the variant's name behind it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldChange {
    pub field: String,
    /// `None`: the older revision does not have the field, or it is empty
    pub was: Option<String>,
    pub now: Option<String>,
}

/// A BOM line with another number of parts: new when none were on it, gone when none are now
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BomChange {
    /// The order code, else the value with the footprint
    pub line: String,
    /// The fitted parts on it, by designator
    pub was: Vec<String>,
    pub now: Vec<String>,
}

/// Why two revisions could not be compared
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RevisionError {
    /// The other design cannot be opened: what [`crate::CheckError`] says
    Open(String),
    /// git cannot be started or refuses: what it says
    Git(String),
    /// The repository has no commit, branch or tag of this name
    NoSuchRevision(String),
    /// The design's main file is not in the git revision
    NotInRevision { file: String, revision: String },
    /// The files of the git revision cannot be read as a design
    Import {
        revision: String,
        error: ImportError,
    },
    /// One side has placements only (a PnP file, a board without its schematic): neither parts nor nets to compare
    NoParts(String),
    /// A sheet of one side was not read (its file is missing or broken): what is on it is unknown, not removed
    SheetNotRead { design: String, sheet: String },
}

impl fmt::Display for RevisionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RevisionError::Open(message) => f.write_str(message),
            RevisionError::Git(message) => write!(f, "git: {message}"),
            RevisionError::NoSuchRevision(revision) => {
                write!(f, "no commit, branch or tag `{revision}` in the repository")
            }
            RevisionError::NotInRevision { file, revision } => {
                write!(f, "{file} is not in revision {revision}")
            }
            RevisionError::Import { revision, error } => write!(f, "revision {revision}: {error}"),
            RevisionError::NoParts(design) => write!(
                f,
                "{design}: only placements, no parts and nets to compare (a schematic or a netlist has them)"
            ),
            RevisionError::SheetNotRead { design, sheet } => write!(
                f,
                "{design}: the sheet {sheet} is missing or cannot be read, so its parts and nets are unknown"
            ),
        }
    }
}

impl std::error::Error for RevisionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            RevisionError::Import { error, .. } => Some(error),
            _ => None,
        }
    }
}

/// Compares the design `new`, read from the main file `main`, with an older revision of it. It reads files and may
/// run git: not for the thread of a UI.
///
/// # Errors
///
/// The older revision cannot be read, or the parts and nets of one side are not all known.
pub fn compare(new: &Design, main: &Path, old: &Revision) -> Result<DesignDiff, RevisionError> {
    let older = match old {
        Revision::Path(path) => {
            Project::open_without_parts(path)
                .map_err(|e| RevisionError::Open(e.to_string()))?
                .imported
                .design
        }
        Revision::Git(revision) => at_revision(main, revision)?,
    };
    let was = whole(&older, &old.to_string())?;
    let now = whole(new, &main.display().to_string())?;
    Ok(DesignDiff {
        nets: netcmp::compare(was, now),
        parts: part_changes(was, now),
        bom: bom_changes(was, now),
    })
}

/// The own board of the design called `name`, when all its parts and nets were read
fn whole<'a>(design: &'a Design, name: &str) -> Result<&'a Board, RevisionError> {
    let no_parts = || RevisionError::NoParts(name.to_owned());
    let board = design.boards.first().ok_or_else(no_parts)?;
    if board.layout.is_some() && board.sheets.is_empty() && board.parts.is_empty() {
        return Err(no_parts());
    }
    match unread_sheet(board) {
        Some(sheet) => Err(RevisionError::SheetNotRead {
            design: name.to_owned(),
            sheet: sheet.to_owned(),
        }),
        None => Ok(board),
    }
}

/// The file of a sheet symbol whose sheet is not in the board, its name when it has no file: the importer only notes
/// a sheet it cannot read
fn unread_sheet(board: &Board) -> Option<&str> {
    let read: BTreeSet<&str> = board
        .sheets
        .iter()
        .filter_map(|sheet| Some(sheet.uuid_path.rsplit_once('/')?.1))
        .collect();
    let drawn = board.geometry.iter().flat_map(|g| &g.sheets);
    drawn
        .flat_map(|sheet| &sheet.sheets)
        .find(|symbol| !read.contains(symbol.uuid.as_str()))
        .map(|symbol| filled(&symbol.file).unwrap_or(&symbol.name))
}

/// The parts that are drawn as such, without the virtual ones
fn parts(board: &Board) -> impl Iterator<Item = PartId> + '_ {
    (0..board.parts.len())
        .map(PartId::from_index)
        .filter(move |p| !board.part(*p).designator.starts_with('#'))
}

/// A text that says something; KiCad writes `~` for an empty one
fn filled(text: &str) -> Option<&str> {
    let text = text.trim();
    (!text.is_empty() && text != "~").then_some(text)
}

/// What a part states, by the name shown
type Stated = Vec<(String, String)>;

const SYMBOL: &str = "Symbol";

/// The name shown of each flag, its KiCad name and the value it has when nothing states it. The text shown is `yes`
/// for the other value.
const FLAGS: [(&str, &str, bool); 5] = [
    ("DNP", "dnp", false),
    ("Exclude from BOM", "in_bom", true),
    ("Exclude from board", "on_board", true),
    ("Exclude from position files", "in_pos_files", true),
    ("Exclude from simulation", "exclude_from_sim", false),
];

fn flag_text(value: bool, default: bool) -> String {
    let text = if value == default { "no" } else { "yes" };
    text.to_owned()
}

/// A field's name as shown: one that is called like a flag or the symbol says that it is a field
fn field_name(name: &str) -> String {
    if name == SYMBOL || FLAGS.iter().any(|(flag, ..)| *flag == name) {
        format!("{name} (field)")
    } else {
        name.to_owned()
    }
}

fn stated(board: &Board, id: PartId) -> Stated {
    let part = board.part(id);
    let mut out = Stated::new();
    for field in &part.fields {
        // The designator pairs the parts, and a library's `ki_` properties are not the part's
        if field.name == "Reference" || field.name.starts_with("ki_") {
            continue;
        }
        if let Some(text) = field.value.get().and_then(|v| filled(v)) {
            out.push((field_name(&field.name), text.to_owned()));
        }
    }
    if let Some(symbol) = filled(&part.lib_id) {
        out.push((SYMBOL.to_owned(), symbol.to_owned()));
    }
    let flag = |flags: &PartFlags, key: &str| flags.by_name(key).and_then(|f| f.get()).copied();
    for (name, key, default) in FLAGS {
        let value = flag(&part.flags, key).unwrap_or(default);
        out.push((name.to_owned(), flag_text(value, default)));
    }
    for over in &part.variants {
        let variant = &board.variants[over.variant.index()].name;
        for field in &over.fields {
            // An empty text is an override too: the variant takes the field away
            if let Some(text) = field.value.get() {
                let name = format!("{} (variant {variant})", field_name(&field.name));
                out.push((name, text.clone()));
            }
        }
        for (name, key, default) in FLAGS {
            if let Some(value) = flag(&over.flags, key) {
                let name = format!("{name} (variant {variant})");
                out.push((name, flag_text(value, default)));
            }
        }
    }
    out
}

/// The fields that differ, in the order of `now`, then those only `was` has
fn field_changes(was: &[(String, String)], now: &[(String, String)]) -> Vec<FieldChange> {
    let text = |side: &[(String, String)], name: &str| {
        let found = side.iter().find(|(n, _)| n == name);
        found.map(|(_, text)| text.clone())
    };
    let gone = was.iter().filter(|(name, _)| text(now, name).is_none());
    now.iter()
        .chain(gone)
        .map(|(name, _)| FieldChange {
            field: name.clone(),
            was: text(was, name),
            now: text(now, name),
        })
        .filter(|change| change.was != change.now)
        .collect()
}

fn by_designator(board: &Board) -> BTreeMap<&str, Vec<Stated>> {
    let mut out: BTreeMap<&str, Vec<Stated>> = BTreeMap::new();
    for id in parts(board) {
        out.entry(&board.part(id).designator)
            .or_default()
            .push(stated(board, id));
    }
    out
}

fn part_changes(was: &Board, now: &Board) -> Vec<PartChange> {
    let (mut was, mut now) = (by_designator(was), by_designator(now));
    let designators: BTreeSet<&str> = was.keys().chain(now.keys()).copied().collect();
    let mut designators: Vec<&str> = designators.into_iter().collect();
    designators.sort_by(|a, b| natural_cmp(a, b));
    let mut out = Vec::new();
    for designator in designators {
        let mut was = was.remove(designator).unwrap_or_default();
        let mut now = now.remove(designator).unwrap_or_default();
        // Several parts share a designator before annotation (`R?`): the equal ones pair first
        was.retain(|old| {
            let mut candidates = now.iter();
            let same = candidates.position(|new| field_changes(old, new).is_empty());
            same.map(|i| now.remove(i)).is_none()
        });
        let both = was.len().min(now.len());
        let changed = was.iter().zip(&now);
        let kinds = changed
            .map(|(old, new)| PartChangeKind::Fields(field_changes(old, new)))
            .chain(was[both..].iter().map(|_| PartChangeKind::Removed))
            .chain(now[both..].iter().map(|_| PartChangeKind::Added));
        out.extend(kinds.map(|kind| PartChange {
            designator: designator.to_owned(),
            kind,
        }));
    }
    out
}

/// The BOM line a part is on: its first order code, else its value with the footprint's name, else its symbol
fn bom_line(view: View<'_>, id: PartId) -> String {
    if let Some((_, code)) = mpns(view, id).first() {
        return (*code).to_owned();
    }
    let field = |name: &str| view.field(id, name).and_then(filled);
    // The same footprint from another library is the same part to order
    let footprint = field("Footprint").map(|f| f.rsplit_once(':').map_or(f, |(_, name)| name));
    match (field("Value"), footprint) {
        (Some(value), Some(footprint)) => format!("{value}, {footprint}"),
        (Some(one), None) | (None, Some(one)) => one.to_owned(),
        (None, None) => filled(&view.board.part(id).lib_id)
            .unwrap_or("no value and no footprint")
            .to_owned(),
    }
}

fn bom_lines(board: &Board) -> BTreeMap<String, Vec<String>> {
    let view = View::base(board);
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in parts(board).filter(|p| view.in_bom(*p)) {
        out.entry(bom_line(view, id))
            .or_default()
            .push(board.part(id).designator.clone());
    }
    for designators in out.values_mut() {
        designators.sort_by(|a, b| natural_cmp(a, b));
    }
    out
}

fn bom_changes(was: &Board, now: &Board) -> Vec<BomChange> {
    let (mut was, mut now) = (bom_lines(was), bom_lines(now));
    let lines: BTreeSet<String> = was.keys().chain(now.keys()).cloned().collect();
    let mut out: Vec<BomChange> = lines
        .into_iter()
        .map(|line| BomChange {
            was: was.remove(&line).unwrap_or_default(),
            now: now.remove(&line).unwrap_or_default(),
            line,
        })
        .filter(|change| change.was.len() != change.now.len())
        .collect();
    out.sort_by(|a, b| natural_cmp(&a.line, &b.line));
    out
}

/// The design with the main file `main` as `revision` of its repository has it
fn at_revision(main: &Path, revision: &str) -> Result<Design, RevisionError> {
    let dir = match main.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let name = main.file_name().unwrap_or_default().to_string_lossy();
    let files = GitFiles::open(dir, revision)?;
    // A project file or a board added later: the schematic it belongs to is the older design
    let schematic = [".kicad_pro", ".kicad_pcb"]
        .iter()
        .find_map(|end| name.strip_suffix(end))
        .map(|stem| format!("{stem}.kicad_sch"));
    let found = std::iter::once(name.to_string())
        .chain(schematic)
        .find(|file| files.read(file).is_some());
    files.failure()?;
    let found = found.ok_or_else(|| RevisionError::NotInRevision {
        file: name.to_string(),
        revision: revision.to_owned(),
    })?;
    let source = Source::new(found, &files);
    let imported = Registry::default().import(&source, &ImportOptions::default());
    // A file git could not give is missing to the importer: the cause comes first
    files.failure()?;
    match imported {
        Ok(imported) => Ok(imported.design),
        Err(error) => Err(RevisionError::Import {
            revision: revision.to_owned(),
            error,
        }),
    }
}

/// The files of a directory as a commit has them, read from git's objects: the working tree is not touched
struct GitFiles<'a> {
    dir: &'a Path,
    revision: &'a str,
    /// The object name of the commit
    commit: String,
    /// What was read: importers look at a file several times
    read: RefCell<BTreeMap<String, Option<Vec<u8>>>>,
    /// The first file that is there and could not be read
    failed: RefCell<Option<RevisionError>>,
}

/// A file in a commit
struct Entry {
    path: String,
    symlink: bool,
    object: String,
    size_bytes: u64,
}

impl<'a> GitFiles<'a> {
    fn open(dir: &'a Path, revision: &'a str) -> Result<GitFiles<'a>, RevisionError> {
        let unknown = || RevisionError::NoSuchRevision(revision.to_owned());
        // No revision starts with a dash, and git would take it as an option
        if revision.starts_with('-') {
            return Err(unknown());
        }
        let commit = format!("{revision}^{{commit}}");
        let out = git(dir, &["rev-parse", "--verify", "--quiet", &commit])?;
        if !out.status.success() {
            // Quiet about a name it does not know, not about a repository it cannot use
            return Err(if out.stderr.trim_ascii().is_empty() {
                unknown()
            } else {
                refusal(&out)
            });
        }
        Ok(GitFiles {
            dir,
            revision,
            commit: String::from_utf8_lossy(&out.stdout).trim().to_owned(),
            read: RefCell::default(),
            failed: RefCell::default(),
        })
    }

    /// Why a file that is there could not be read
    fn failure(&self) -> Result<(), RevisionError> {
        self.failed.borrow().clone().map_or(Ok(()), Err)
    }

    /// The files in the directory, or the one at `path`
    fn entries(&self, path: Option<&str>) -> Result<Vec<Entry>, RevisionError> {
        let path = path.map(|p| format!("./{p}"));
        let mut args = vec!["ls-tree", "-z", "-l", self.commit.as_str()];
        if let Some(path) = &path {
            args.extend(["--", path.as_str()]);
        }
        let out = git(self.dir, &args)?;
        if !out.status.success() {
            return Err(refusal(&out));
        }
        let text = String::from_utf8_lossy(&out.stdout);
        Ok(text.split('\0').filter_map(Entry::parse).collect())
    }

    fn load(&self, path: &str) -> Result<Option<Vec<u8>>, RevisionError> {
        let entries = self.entries(Some(path))?;
        let Some(entry) = entries.first() else {
            return Ok(None);
        };
        let refused = |why: String| {
            let revision = self.revision;
            Err(RevisionError::Git(format!("{path} in {revision} {why}")))
        };
        if entry.symlink {
            return refused("is a symbolic link, which is not followed".to_owned());
        }
        if entry.size_bytes > REVISION_FILE_SIZE_BYTES_MAX {
            return refused(format!(
                "has {} bytes, at most {REVISION_FILE_SIZE_BYTES_MAX} are read",
                entry.size_bytes
            ));
        }
        // Not `git show`: it converts a file by the repository's `diff` attributes
        let out = git(self.dir, &["cat-file", "blob", &entry.object])?;
        if out.status.success() {
            Ok(Some(out.stdout))
        } else {
            Err(refusal(&out))
        }
    }

    /// Keeps the first failure for [`GitFiles::failure`]
    fn kept<T: Default>(&self, result: Result<T, RevisionError>) -> T {
        result.unwrap_or_else(|error| {
            self.failed.borrow_mut().get_or_insert(error);
            T::default()
        })
    }
}

impl Entry {
    /// A record of `git ls-tree -l`: `mode type object size<TAB>path`; `None` for a directory or a submodule
    fn parse(record: &str) -> Option<Entry> {
        let (head, path) = record.split_once('\t')?;
        let mut head = head.split_whitespace();
        let (mode, kind, object, size) = (head.next()?, head.next()?, head.next()?, head.next()?);
        (kind == "blob").then_some(())?;
        Some(Entry {
            path: path.to_owned(),
            symlink: mode == "120000",
            object: object.to_owned(),
            size_bytes: size.parse().ok()?,
        })
    }
}

impl Files for GitFiles<'_> {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        if let Some(known) = self.read.borrow().get(path) {
            return known.clone();
        }
        let contents = self.kept(self.load(path));
        self.read
            .borrow_mut()
            .insert(path.to_owned(), contents.clone());
        contents
    }

    fn list(&self) -> Vec<String> {
        let entries = self.kept(self.entries(None));
        let files = entries.into_iter().filter(|e| !e.symlink);
        let mut out: Vec<String> = files.map(|e| e.path).collect();
        out.sort();
        out
    }
}

/// Runs git in `dir`, on the repository `dir` is in. It asks nothing and fetches nothing: a partial clone could
/// start a program its configuration names.
fn git(dir: &Path, args: &[&str]) -> Result<std::process::Output, RevisionError> {
    Command::new("git")
        .args(args)
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| RevisionError::Git(format!("cannot be started in {}: {e}", dir.display())))
}

/// What git said when it failed
fn refusal(out: &std::process::Output) -> RevisionError {
    let text = String::from_utf8_lossy(&out.stderr);
    let text = text.trim();
    RevisionError::Git(if text.is_empty() {
        format!("failed without a message ({})", out.status)
    } else {
        text.strip_prefix("fatal: ").unwrap_or(text).to_owned()
    })
}
