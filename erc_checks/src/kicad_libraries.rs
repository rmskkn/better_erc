//! [`Libraries`] over the files of this PC: the KiCad library tables of a project and of the user
//! ([`erc_kicad::libtable`]), and the STEP files of the footprints' 3D models ([`crate::model3d`])

use crate::libraries::{FootprintModels, Libraries, LibraryGap, Model, ModelFile};
use crate::model3d::{self, ModelCache, ModelOptions, ModelReport, Resolved};
use erc_kicad::libtable::{
    FootprintLibraries, KicadVars, LibError, SymbolLibraries, kicad_config_dir,
};
use erc_model::layout::{FootprintId, Layout};
use erc_model::{LocalFootprint, SymbolDef, fphash};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// The most threads that read model files at once: each holds a file's whole mesh
const READERS_MAX: usize = 8;

/// How long one file may take: more than a viewer waits, since a file given up on reads as a broken one
const READ_BUDGET: Duration = Duration::from_secs(30);

/// The libraries and models of the project in a directory. Nothing is read before a check asks.
#[derive(Clone, Debug)]
pub struct KicadLibraries {
    dir: PathBuf,
    config: Option<PathBuf>,
}

impl KicadLibraries {
    /// The libraries KiCad would use for the project in `dir`
    pub fn of_project(dir: &Path) -> KicadLibraries {
        KicadLibraries::with_config(dir, kicad_config_dir())
    }

    /// The libraries of the project in `dir`, with `config` KiCad's configuration directory for the global tables and
    /// variables; `None`: the project's own tables only
    pub fn with_config(dir: &Path, config: Option<PathBuf>) -> KicadLibraries {
        KicadLibraries {
            dir: dir.to_path_buf(),
            config,
        }
    }
}

impl Libraries for KicadLibraries {
    fn symbols(&self, lib_ids: &BTreeSet<&str>) -> BTreeMap<String, Result<SymbolDef, LibraryGap>> {
        let mut libraries = SymbolLibraries::new(&self.dir, self.config.as_deref());
        lib_ids
            .iter()
            .map(|id| ((*id).to_owned(), libraries.symbol(id).map_err(gap)))
            .collect()
    }

    fn missing_footprints(&self, lib_ids: &BTreeSet<&str>) -> BTreeMap<String, LibraryGap> {
        let libraries = FootprintLibraries::new(&self.dir, self.config.as_deref());
        lib_ids
            .iter()
            .filter_map(|id| Some(((*id).to_owned(), gap(libraries.find(id).err()?))))
            .collect()
    }

    fn models(&self, layout: &Layout) -> Vec<FootprintModels> {
        let placed: Vec<LocalFootprint> = (0..layout.footprints.len())
            .map(|i| layout.local_footprint(FootprintId::from_index(i)))
            .collect();
        // Two hundred 0402 resistors are one footprint to measure
        let mut kinds: HashMap<String, usize> = HashMap::new();
        let mut first: Vec<&LocalFootprint> = Vec::new();
        let kind: Vec<usize> = placed
            .iter()
            .map(|f| {
                *kinds.entry(measured_by(f)).or_insert_with(|| {
                    first.push(f);
                    first.len() - 1
                })
            })
            .collect();
        let results: Vec<OnceLock<FootprintModels>> =
            first.iter().map(|_| OnceLock::new()).collect();
        let mut opts = ModelOptions {
            config: self.config.clone(),
            ..ModelOptions::default()
        };
        opts.read.budget = READ_BUDGET;
        let vars = KicadVars::new(&self.dir, self.config.as_deref());
        let cache = ModelCache::default();
        let next = AtomicUsize::new(0);
        let readers = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(READERS_MAX)
            .min(first.len());
        // Plain threads: each waits for a file whose mesher works on rayon's, which must stay free for it
        std::thread::scope(|s| {
            for _ in 0..readers {
                s.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some((footprint, slot)) = first.get(i).zip(results.get(i)) else {
                            break;
                        };
                        slot.get_or_init(|| self.measure(footprint, &vars, &cache, &opts));
                    }
                });
            }
        });
        let results: Vec<FootprintModels> = results
            .into_iter()
            .map(|r| r.into_inner().expect("every footprint was measured"))
            .collect();
        kind.into_iter().map(|k| results[k].clone()).collect()
    }
}

impl KicadLibraries {
    fn measure(
        &self,
        f: &LocalFootprint,
        vars: &KicadVars,
        cache: &ModelCache,
        opts: &ModelOptions,
    ) -> FootprintModels {
        let report = model3d::analyze(
            f.footprint.lib_id.clone(),
            None,
            f,
            &self.dir,
            &|name| vars.get(name),
            cache,
            opts,
        );
        FootprintModels {
            bare_pads: model3d::bare_pads(&report.models)
                .unwrap_or_default()
                .into_iter()
                .map(str::to_owned)
                .collect(),
            models: report
                .models
                .iter()
                .filter(|m| !m.entry.hide)
                .map(|m| Model {
                    path: m.entry.path.clone(),
                    file: model_file(m),
                })
                .collect(),
        }
    }
}

/// What the measurement of a footprint's models rests on: two footprints of the same text measure the same
fn measured_by(f: &LocalFootprint) -> String {
    format!(
        "{}\n{:?}\n{}",
        f.footprint.lib_id,
        f.footprint.models,
        fphash::canonical(f).join("\n")
    )
}

fn model_file(m: &ModelReport) -> ModelFile {
    match (&m.resolved, &m.analysis) {
        (Resolved::UnknownVar { var }, _) => ModelFile::UnknownVariable(var.clone()),
        (Resolved::NotFound { .. }, _) => ModelFile::NotFound,
        (Resolved::Found { .. }, Some(a)) => ModelFile::Placed {
            unit: a.unit.clone(),
            unit_mm: a.unit_mm,
            overhang_mm: a.courtyard.as_ref().map(|c| c.overhang),
        },
        (Resolved::Found { .. }, None) => m
            .broken_step()
            .map_or(ModelFile::NotStep, |why| ModelFile::Unreadable(why.into())),
    }
}

/// A reader's error in the checks' terms: without the paths of this PC, which a report should not carry
fn gap(e: LibError) -> LibraryGap {
    let library = |nick: String, why: String| LibraryGap::Library { nick, why };
    match e {
        LibError::NoNickname(_) => LibraryGap::NoLibrary,
        LibError::NotInTable { nick, kind } => {
            library(nick, format!("is in no {}", kind.table_file()))
        }
        LibError::Disabled { nick } => library(nick, "is disabled in its library table".to_owned()),
        LibError::Variable { nick, uri } => library(nick, format!("needs a variable of {uri} set")),
        LibError::Unsupported { nick, kind } => library(
            nick,
            format!("is of type {kind}, and only KiCad's are read"),
        ),
        LibError::Unreadable { nick, .. } => library(
            nick,
            "is in the library table, but its files are not there".to_owned(),
        ),
        LibError::NotFound { .. } | LibError::Invalid { .. } => LibraryGap::NotInLibrary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No table lists it, no `Lib:` in it: told apart, without a path of this PC
    #[test]
    fn gaps_name_no_paths() {
        let libraries = KicadLibraries::with_config(Path::new("/nonexistent"), None);
        let ids = BTreeSet::from(["Lib:Name", "Name"]);
        let missing = libraries.missing_footprints(&ids);
        assert_eq!(missing["Name"], LibraryGap::NoLibrary);
        assert_eq!(
            missing["Lib:Name"],
            LibraryGap::Library {
                nick: "Lib".to_owned(),
                why: "is in no fp-lib-table".to_owned()
            }
        );
        let symbols = libraries.symbols(&ids);
        assert_eq!(symbols["Name"], Err(LibraryGap::NoLibrary));
    }
}
