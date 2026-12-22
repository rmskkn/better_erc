//! Every part of a design with its fields and pins, the design read once: the library side of `berc parts list`.

use super::{LookupError, LookupOptions, Opened, PartReport, SCHEMA_VERSION, part};
use erc_model::{BoardId, natural_cmp};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The parts of several designs
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartsReport {
    /// [`SCHEMA_VERSION`]
    pub schema: u32,
    /// In the order asked for
    pub designs: Vec<DesignParts>,
}

/// The parts of one design
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DesignParts {
    /// The path the design was asked for by
    pub path: PathBuf,
    /// Why the design could not be read; its list is then empty
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Every component, fitted or not, board by board and by reference in natural order; no power symbols
    pub parts: Vec<PartReport>,
}

impl PartsReport {
    /// The lists of several designs as one report
    pub fn new(designs: Vec<DesignParts>) -> PartsReport {
        PartsReport {
            schema: SCHEMA_VERSION,
            designs,
        }
    }

    /// Whether every design was read
    pub fn is_complete(&self) -> bool {
        self.designs.iter().all(|d| d.error.is_none())
    }
}

impl DesignParts {
    /// The parts of the design at `path` ([`parts`]), or why it could not be read
    pub fn of(path: &Path, opts: &LookupOptions) -> DesignParts {
        let (parts, error) = match parts(path, opts) {
            Ok(parts) => (parts, None),
            Err(e) => (Vec::new(), Some(e.to_string())),
        };
        DesignParts {
            path: path.to_path_buf(),
            error,
            parts,
        }
    }
}

/// The report of every part of the design at `path`, as [`super::part()`] gives it for one, without findings
///
/// # Errors
///
/// The design does not open, or one of its boards has no variant of the name asked for.
pub fn parts(path: &Path, opts: &LookupOptions) -> Result<Vec<PartReport>, LookupError> {
    let opened = Opened::open(path)?;
    let mut out = Vec::new();
    for i in 0..opened.design().boards.len() {
        let cx = opened.ctx(BoardId::from_index(i), opts)?;
        let mut reports: Vec<PartReport> = cx
            .view()
            .components()
            .map(|id| part::of(&cx, id, None))
            .collect();
        reports.sort_by(|a, b| natural_cmp(&a.reference, &b.reference));
        out.append(&mut reports);
    }
    Ok(out)
}
