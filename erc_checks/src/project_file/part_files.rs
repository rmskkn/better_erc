//! The project's own part database files, `parts/*.toml` beside the project file (CFG-5), and the bounded read every
//! file a project names goes through

use super::FILE_SIZE_BYTES_MAX;
use std::collections::BTreeMap;
use std::fmt::Display;
use std::io::Read;
use std::path::Path;

/// The directory of the part files in the project directory
pub const DIR: &str = "parts";

/// The most part files a project has
pub const FILES_MAX: usize = 256;

/// The text of a file, at most 4 MiB
///
/// # Errors
///
/// A file that cannot be read, is not UTF-8 or is too large; the message starts with `key` and the path.
pub(crate) fn read_text(key: &str, path: &Path) -> Result<String, String> {
    let why = |e: &dyn Display| format!("{key}: {}: {e}", path.display());
    let file = std::fs::File::open(path).map_err(|e| why(&e))?;
    let mut text = String::new();
    file.take(FILE_SIZE_BYTES_MAX + 1)
        .read_to_string(&mut text)
        .map_err(|e| why(&e))?;
    if text.len() as u64 > FILE_SIZE_BYTES_MAX {
        return Err(why(&"larger than 4 MiB"));
    }
    Ok(text)
}

/// Whether a file of the directory is a part file: a visible `.toml` that is no parts snapshot, which `[parts] lock`
/// may keep there
fn is_part_file(name: &str) -> bool {
    name.ends_with(".toml") && !name.ends_with(".lock.toml") && !name.starts_with('.')
}

/// The part files in `parts/` of the project directory `dir`, text by file name; none without that directory. Only
/// files directly in it are read, so no name leads out of the project directory.
///
/// # Errors
///
/// More than [`FILES_MAX`] files, or one [`read_text`] refuses.
pub(crate) fn read(dir: &Path) -> Result<BTreeMap<String, String>, String> {
    let parts = dir.join(DIR);
    let mut out = BTreeMap::new();
    if !parts.is_dir() {
        return Ok(out);
    }
    let why = |e: &dyn Display| format!("{DIR}: {}: {e}", parts.display());
    for entry in std::fs::read_dir(&parts).map_err(|e| why(&e))? {
        let path = entry.map_err(|e| why(&e))?.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !is_part_file(name) || !path.is_file() {
            continue;
        }
        if out.len() == FILES_MAX {
            return Err(why(&format!("more than {FILES_MAX} part files")));
        }
        out.insert(name.to_owned(), read_text(DIR, &path)?);
    }
    Ok(out)
}
