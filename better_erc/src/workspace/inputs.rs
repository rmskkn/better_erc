//! The files a snapshot was read from, by content: whether it is still what is on disk, and which file changes
//! concern it.

use erc_model::{DirFiles, Files};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// How much of a file is hashed at a time
const PIECE_BYTES: usize = 64 << 10;

/// The SHA-256 of a file's contents
pub(super) type Hash = [u8; 32];

pub(super) fn hash(bytes: &[u8]) -> Hash {
    Sha256::digest(bytes).into()
}

/// The hash of the names a file set lists
pub(super) fn hash_names(names: &[String]) -> Hash {
    hash(names.join("\n").as_bytes())
}

/// Files with their contents' hashes and directories with their listings', as an open met them
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Inputs {
    /// `None`: looked for and not there
    files: BTreeMap<PathBuf, Option<Hash>>,
    listings: BTreeMap<PathBuf, Hash>,
}

impl Inputs {
    /// The files `paths` and the listings `dirs` as they are on disk now
    pub(super) fn read<'p>(
        paths: impl IntoIterator<Item = &'p Path>,
        dirs: impl IntoIterator<Item = &'p Path>,
    ) -> Inputs {
        let mut inputs = Inputs::default();
        for path in paths {
            inputs.file(path, read_hash(path));
        }
        for dir in dirs {
            inputs.listing(dir, list_hash(dir));
        }
        inputs
    }

    /// Notes a file as met; the first meeting counts
    pub(super) fn file(&mut self, path: &Path, hash: Option<Hash>) {
        self.files.entry(plain(path)).or_insert(hash);
    }

    /// Notes a directory's listing as met; the first meeting counts
    pub(super) fn listing(&mut self, dir: &Path, hash: Hash) {
        self.listings.entry(plain(dir)).or_insert(hash);
    }

    pub(super) fn extend(&mut self, other: &Inputs) {
        for (path, hash) in &other.files {
            self.files.entry(path.clone()).or_insert(*hash);
        }
        for (dir, hash) in &other.listings {
            self.listings.entry(dir.clone()).or_insert(*hash);
        }
    }

    /// Whether no file or listing of both was met with other contents
    pub(super) fn agrees(&self, other: &Inputs) -> bool {
        let differs = |a: Option<&Option<Hash>>, b| a.is_some_and(|a| a != b);
        !other
            .files
            .iter()
            .any(|(p, h)| differs(self.files.get(p), h))
            && other
                .listings
                .iter()
                .all(|(d, h)| self.listings.get(d).is_none_or(|was| was == h))
    }

    /// The same files and listings as they are on disk now
    pub(super) fn read_again(&self) -> Inputs {
        Inputs::read(
            self.files.keys().map(PathBuf::as_path),
            self.listings.keys().map(PathBuf::as_path),
        )
    }

    /// Whether these and `now` were met with other contents of `path` and of nothing else
    pub(super) fn differ_only_in(&self, now: &Inputs, path: &Path) -> bool {
        let path = plain(path);
        let others = |i: &Inputs| {
            let mut i = i.clone();
            i.files.remove(&path).map(|_| i)
        };
        self != now && others(self).is_some_and(|was| Some(was) == others(now))
    }

    /// Whether a change of `path` (as [`plain`] gives it) may change these
    pub(super) fn touches(&self, path: &Path) -> bool {
        self.files.contains_key(path)
            || self.listings.contains_key(path)
            || path
                .parent()
                .is_some_and(|dir| self.listings.contains_key(dir))
    }

    /// The directories whose changes concern these
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn dirs(&self) -> std::collections::BTreeSet<PathBuf> {
        let parents = self.files.keys().filter_map(|p| p.parent());
        parents
            .map(Path::to_path_buf)
            .chain(self.listings.keys().cloned())
            .collect()
    }
}

/// The hash of a file, read piece by piece; `None` when it cannot be read
fn read_hash(path: &Path) -> Option<Hash> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut digest = Sha256::new();
    let mut piece = vec![0; PIECE_BYTES];
    loop {
        match file.read(&mut piece) {
            Ok(0) => return Some(digest.finalize().into()),
            Ok(n) => digest.update(&piece[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
}

fn list_hash(dir: &Path) -> Hash {
    hash_names(&DirFiles(dir.to_path_buf()).list())
}

/// A path with its directory resolved, so one file has one path whether it exists or not
pub(super) fn plain(path: &Path) -> PathBuf {
    let Some(name) = path.file_name() else {
        // `/`, `.` or a path that ends in `..`
        return path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    };
    match path.parent() {
        Some(dir) if dir.as_os_str().is_empty() => plain(Path::new(".")).join(name),
        Some(dir) => dir.canonicalize().unwrap_or_else(|_| plain(dir)).join(name),
        None => path.to_path_buf(),
    }
}
