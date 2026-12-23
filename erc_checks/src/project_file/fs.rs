//! The project file on disk: found beside the design, read with a size limit, edited in one step.

use super::edit::{self, Edit, EditError, Seen};
use super::{FILE_SIZE_BYTES_MAX, ProjectFile, ProjectFileError, candidate_names};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// The project file of a design whose main file is `main` in `dir`: its name, when one is there
pub fn find(dir: &Path, main: &str) -> Option<String> {
    candidate_names(main)
        .into_iter()
        .find(|n| dir.join(n).is_file())
}

/// Reads the project file `name` in `dir`
pub fn load(dir: &Path, name: &str) -> Result<ProjectFile, ProjectFileError> {
    ProjectFile::parse(name, &text(dir, name)?)
}

fn text(dir: &Path, name: &str) -> Result<String, ProjectFileError> {
    let read_err = |error| ProjectFileError::Read {
        file: name.to_owned(),
        error,
    };
    let f = std::fs::File::open(dir.join(name)).map_err(read_err)?;
    let mut bytes = Vec::new();
    f.take(FILE_SIZE_BYTES_MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(read_err)?;
    if bytes.len() as u64 > FILE_SIZE_BYTES_MAX {
        return Err(ProjectFileError::TooLarge {
            file: name.to_owned(),
            size_bytes: bytes.len() as u64,
        });
    }
    String::from_utf8(bytes)
        .map_err(|e| read_err(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))
}

/// Does `edits` to the project file of the design `main` in `dir`, all of them or none, and gives its path. A design
/// without one gets `<name>.berc.toml`. `seen` is the file the edits were made for: when another is there now, they
/// are refused.
pub fn write(dir: &Path, main: &str, seen: &Seen, edits: &[Edit]) -> Result<PathBuf, EditError> {
    let (name, before) = now(dir, main, seen)?;
    let after = edit::apply(&name, &before, edits)?;
    let path = dir.join(&name);
    if after == before {
        return Ok(path);
    }
    let write_err = |error| EditError::Write {
        path: path.clone(),
        error,
    };
    let staged = Staged::new(&path, &after).map_err(write_err)?;
    // The new text took a while to reach the disk
    now(dir, main, seen)?;
    staged.commit().map_err(write_err)?;
    Ok(path)
}

/// The name and the text of the project file now, when it is the one `seen`
fn now(dir: &Path, main: &str, seen: &Seen) -> Result<(String, String), EditError> {
    let (name, text, is) = match find(dir, main) {
        Some(name) => {
            let text = text(dir, &name).map_err(EditError::Unusable)?;
            let is = Seen::file(&name, &text);
            (name, text, is)
        }
        None => {
            let [own, _] = candidate_names(main);
            (own, String::new(), Seen::Absent)
        }
    };
    match is == *seen {
        true => Ok((name, text)),
        false => Err(EditError::Changed { file: name }),
    }
}

/// A file's new text on disk beside it: [`Staged::commit`] puts it in the file's place in one step, a drop removes it
#[derive(Debug)]
pub struct Staged {
    temp: PathBuf,
    path: PathBuf,
}

impl Staged {
    /// Writes `text` beside `path`. A link is followed, and a file that is there keeps its permissions.
    pub fn new(path: &Path, text: &str) -> std::io::Result<Staged> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let mut name = OsString::from(".");
        name.push(path.file_name().unwrap_or_default());
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        name.push(format!(".{}-{count}.tmp", std::process::id()));
        let staged = Staged {
            temp: path.with_file_name(name),
            path,
        };
        let mut f = std::fs::File::create(&staged.temp)?;
        if let Ok(existing) = std::fs::metadata(&staged.path) {
            f.set_permissions(existing.permissions())?;
        }
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        Ok(staged)
    }

    /// Puts the text in the file's place
    pub fn commit(self) -> std::io::Result<()> {
        std::fs::rename(&self.temp, &self.path)
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        // Gone already after a commit
        std::fs::remove_file(&self.temp).ok();
    }
}
