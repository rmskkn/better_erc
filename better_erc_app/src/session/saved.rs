//! The list of open projects as the app keeps it between two runs.

use super::PageFilters;
use better_erc::diff::revision::Revision;
use better_erc::workspace::ProjectName;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Where the list is in the app's storage
const KEY: &str = "open_projects";
/// Where it is whether the pages show their panels
const PAGE_PANEL_KEY: &str = "page_panel";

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
    /// What its pages are filtered by; a filter of another version of the app is dropped
    #[serde(default, deserialize_with = "readable")]
    pub filters: PageFilters,
    /// What the Compare page compares it with
    #[serde(default)]
    pub older: Option<Revision>,
}

/// The filters, or none when they do not read: the project opens all the same
fn readable<'de, D: serde::Deserializer<'de>>(from: D) -> Result<PageFilters, D::Error> {
    let value = serde_json::Value::deserialize(from)?;
    Ok(serde_json::from_value(value).unwrap_or_else(|e| {
        log::warn!("the filters of a project's pages do not read, starting without: {e}");
        PageFilters::default()
    }))
}

/// Whether the pages show their panels; `true` when nothing is saved
pub(crate) fn load_page_panel(storage: &dyn eframe::Storage) -> bool {
    storage.get_string(PAGE_PANEL_KEY).as_deref() != Some("false")
}

/// Writes whether the pages show their panels into `storage`
pub(crate) fn save_page_panel(storage: &mut dyn eframe::Storage, shows: bool) {
    storage.set_string(PAGE_PANEL_KEY, shows.to_string());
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
