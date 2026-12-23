//! The list of open projects as the app keeps it between two runs.

use better_erc::workspace::ProjectName;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Where the list is in the app's storage
const KEY: &str = "open_projects";

/// An open project as the next session opens it again
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedProject {
    pub path: PathBuf,
    /// The other files of a design whose files were picked one by one
    #[serde(default)]
    pub others: Vec<PathBuf>,
    /// The name it went by, so that saved items still name it
    #[serde(default)]
    pub name: Option<ProjectName>,
    /// The power state chosen; `None`: everything on
    #[serde(default)]
    pub power_state: Option<String>,
    /// Its tab was in front
    #[serde(default)]
    pub in_front: bool,
}

/// The projects saved in `storage`; none when nothing is saved or it does not read (logged)
pub(crate) fn load(storage: &dyn eframe::Storage) -> Vec<SavedProject> {
    let Some(text) = storage.get_string(KEY) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_else(|e| {
        log::warn!("the list of open projects does not read, starting without: {e}");
        Vec::new()
    })
}

/// Writes the projects into `storage`
pub(crate) fn save(storage: &mut dyn eframe::Storage, projects: &[SavedProject]) {
    match serde_json::to_string(projects) {
        Ok(text) => storage.set_string(KEY, text),
        Err(e) => log::error!("the list of open projects is not saved: {e}"),
    }
}
