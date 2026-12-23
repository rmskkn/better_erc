//! Linked boards (NET-13): a board of its own, read from another KiCad project or schematic, plugged into a part of
//! the host.
//!
//! `[internals.NAME] project = "../dir"` or `schematic = "file"` in the host's project file names the board. A host
//! part whose `Internals` names it with a header (`bluepill@A:P4`) is linked to that header part of the board: each
//! instance (`bluepill@A`, `bluepill@B`) is a board of its own, with its own copy of the parts. `[parts.REF] map`
//! says how the pins pair. [`ProjectFile::read_linked`](crate::project_file::ProjectFile::read_linked) reads the
//! boards when the project opens; [`apply`] adds one per instance to the design before a run, and fills
//! [`Design::links`].

use crate::ctx::Config;
use crate::internals::{self, Spec};
use crate::project::{BoardSource, ImportRequest};
use erc_import::Registry;
use erc_model::{
    Board, BoardId, BoardLink, Design, DirFiles, ImportOptions, LinkMap, PartId, Provenance, Source,
};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

pub mod cable;
pub(crate) mod locate;
#[cfg(test)]
mod tests;

/// What a linked board is read from
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkedKind {
    /// A directory with a design in it, read as `berc check DIR` reads one
    Project,
    /// One schematic file and its sheets
    Schematic,
}

impl LinkedKind {
    /// The project-file key that names it
    pub fn key(self) -> &'static str {
        match self {
            LinkedKind::Project => "project",
            LinkedKind::Schematic => "schematic",
        }
    }
}

/// `[internals.NAME]` with `project` or `schematic`: a board to link to the host's parts
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkedDef {
    pub kind: LinkedKind,
    /// Relative to the host's project directory
    pub path: String,
    pub description: String,
    /// The board as read, its sheet files relative to the host's project directory; `None` until
    /// [`ProjectFile::read_linked`](crate::project_file::ProjectFile::read_linked)
    #[serde(skip)]
    pub board: Option<Arc<Board>>,
}

/// Reads the board `def` names, `dir` the host's project directory; its import comes from `boards` when given
pub fn read(
    dir: &Path,
    def: &LinkedDef,
    opts: &ImportOptions,
    boards: Option<&dyn BoardSource>,
) -> Result<Board, String> {
    let registry = Registry::default();
    let path = Path::new(&def.path);
    let (base, main, prefix) = match def.kind {
        LinkedKind::Project => {
            let base = dir.join(path);
            let main = crate::project::pick_main(&registry, &base).map_err(|e| e.to_string())?;
            (base, main, def.path.trim_end_matches('/').to_owned())
        }
        LinkedKind::Schematic => {
            let parent = path.parent().unwrap_or(Path::new(""));
            let main = path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(|| format!("{} names no file", def.path))?;
            let prefix = parent.to_str().unwrap_or_default().to_owned();
            (dir.join(parent), main.to_owned(), prefix)
        }
    };
    let files = DirFiles(base.clone());
    let src = Source::new(main.clone(), &files);
    let (importer, _) = registry
        .pick(&src)
        .ok_or_else(|| format!("no importer reads {main}"))?;
    let request = ImportRequest {
        dir: &base,
        main: &main,
        files: &files,
        importer,
        options: opts,
    };
    let imported = request.from(boards).map_err(|e| e.to_string())?;
    let mut board = imported
        .design
        .boards
        .into_iter()
        .next()
        .ok_or_else(|| format!("{main} holds no board"))?;
    if !prefix.is_empty() {
        for s in &mut board.sheets {
            s.file = format!("{prefix}/{}", s.file);
        }
    }
    Ok(board)
}

/// A link found on the host, before its board is placed
struct Found {
    /// The host part
    part: PartId,
    /// The instance's board name (`bluepill@A`)
    instance: String,
    /// The entry's name (`bluepill`)
    name: String,
    header: String,
    origin: String,
}

/// The design with a board for each linked instance the host's parts name, and the links between them; notes on
/// links that could not be made. The design is copied only when there is a link.
pub fn apply<'d>(design: &'d Design, config: &Config) -> (Cow<'d, Design>, Vec<String>) {
    let mut notes = Vec::new();
    let Some(host) = design.boards.first() else {
        return (Cow::Borrowed(design), notes);
    };
    let found = found(host, config, &mut notes);
    if found.is_empty() {
        return (Cow::Borrowed(design), notes);
    }
    let mut out = design.clone();
    let mut boards: BTreeMap<String, BoardId> = BTreeMap::new();
    let mut headers: BTreeMap<(String, String), PartId> = BTreeMap::new();
    for f in found {
        let def = &config.linked[&f.name];
        let Some(board) = &def.board else {
            notes.push(format!(
                "{}: the board of {} was not read, not linked",
                f.origin, f.name
            ));
            continue;
        };
        let Some(header) = board.part_by_designator(&f.header) else {
            notes.push(format!(
                "{}: {} has no part {}, not linked",
                f.origin, def.path, f.header
            ));
            continue;
        };
        if let Some(other) = headers.insert((f.instance.clone(), f.header.clone()), f.part) {
            notes.push(format!(
                "{}: {} is also {}:{}; name the instances ({}@A:{h}, {}@B:{h}), not linked",
                f.origin,
                host.part(other).designator,
                f.instance,
                f.header,
                f.name,
                f.name,
                h = f.header
            ));
            continue;
        }
        let id = *boards.entry(f.instance.clone()).or_insert_with(|| {
            let mut b = Board::clone(board);
            b.name.clone_from(&f.instance);
            out.boards.push(b);
            BoardId::from_index(out.boards.len() - 1)
        });
        let settings = config.parts.get(&host.part(f.part).designator);
        let map = match settings.map(|s| (&s.map, &s.cable)) {
            Some((Some(map), _)) => map.clone(),
            Some((None, Some(cable))) => cable.map(host, f.part, board, header),
            _ => LinkMap::ByNumber,
        };
        out.links.push(BoardLink {
            a: (BoardId(0), f.part),
            b: (id, header),
            map,
            source: Provenance::ProjectFile {
                file: config.file.clone().unwrap_or_default(),
                key: format!("internals.{}.{}", f.name, def.kind.key()),
            },
        });
    }
    (Cow::Owned(out), notes)
}

/// The host's parts whose internals name a linked board, in part order
fn found(host: &Board, config: &Config, notes: &mut Vec<String>) -> Vec<Found> {
    let mut out = Vec::new();
    for (i, part) in host.parts.iter().enumerate() {
        let Some((text, origin)) = internals::named(part, config, true) else {
            continue;
        };
        let Some(spec) = Spec::parse(&text) else {
            continue;
        };
        if !config.linked.contains_key(&spec.name) {
            continue;
        }
        let Some(header) = spec.header.clone() else {
            notes.push(format!(
                "{origin}: {text:?} names no header part of {}: write {}:REF, not linked",
                spec.name, spec.name
            ));
            continue;
        };
        let instance = match &spec.instance {
            Some(i) => format!("{}@{i}", spec.name),
            None => spec.name.clone(),
        };
        out.push(Found {
            part: PartId::from_index(i),
            instance,
            name: spec.name,
            header,
            origin,
        });
    }
    out
}
