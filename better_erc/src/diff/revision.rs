//! Two revisions of a design compared (VIEW-50): the open one against an older one, by nets, parts and BOM lines. The
//! Compare page draws a [`DesignDiff`].
//!
//! The types are the contract. [`compare`] does not open a revision yet and says so.

use erc_model::Design;
use erc_model::netcmp::NetDiff;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::{Path, PathBuf};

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

/// A field of a part (`Value`, `Footprint`, `DNP`)
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldChange {
    pub field: String,
    /// `None`: the older revision does not have the field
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
    /// VIEW-50 is not there yet
    NotThereYet,
}

impl fmt::Display for RevisionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RevisionError::NotThereYet => f.write_str("two revisions cannot be compared yet"),
        }
    }
}

impl std::error::Error for RevisionError {}

/// Compares the design `new`, read from the main file `main`, with an older revision of it. It reads files and may
/// run git: not for the thread of a UI.
///
/// # Errors
///
/// The older revision cannot be read.
pub fn compare(_new: &Design, _main: &Path, _old: &Revision) -> Result<DesignDiff, RevisionError> {
    Err(RevisionError::NotThereYet)
}
