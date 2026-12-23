//! The state all threads of a workspace share, and the workers that load its projects.

use super::cache::BoardCache;
use super::event::{Event, Sender, Stage};
use super::inputs::{Inputs, plain};
use super::load::{Loaded, load};
use super::snapshot::Snapshot;
use super::{LoadError, LoadState, OpenSpec, ProjectInfo, ProjectName, WorkspaceOptions};
#[cfg(not(target_arch = "wasm32"))]
use erc_checks::project::design_of;
use std::collections::BTreeSet;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Why a project is to be loaded
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Reason {
    /// Its files may have changed: load it only when they did
    Changed,
    /// It was asked for
    Asked,
}

/// What changed of a project since its last load
enum Changed {
    Nothing,
    /// The review file alone, which no check reads: the last load with the verdicts of now
    Reviews(Box<Loaded>),
    /// Any other file, or it is not known what
    Design,
}

/// An open project
#[derive(Debug)]
pub(super) struct Entry {
    /// Tells it from a project of the same name opened after it was closed
    id: u64,
    pub name: ProjectName,
    pub spec: Arc<OpenSpec>,
    queued: Option<Reason>,
    running: bool,
    /// The stage of a load that runs
    loading: Option<LoadState>,
    pub snapshot: Option<Arc<Snapshot>>,
    error: Option<Arc<LoadError>>,
    /// The files the last load rests on, a failed one's too
    inputs: Option<Arc<Inputs>>,
    pub power_state: Option<String>,
}

impl Entry {
    pub(super) fn info(&self) -> ProjectInfo {
        let state = if let Some(stage) = self.loading {
            stage
        } else if self.inputs.is_none() {
            LoadState::Loading
        } else if self.error.is_some() {
            LoadState::Failed
        } else {
            LoadState::Ready
        };
        ProjectInfo {
            name: self.name.clone(),
            path: self.spec.path.clone(),
            state,
            error: self.error.clone(),
            generation: self.snapshot.as_ref().map(|s| s.generation),
            power_state: self.power_state.clone(),
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct State {
    /// In the order they were opened
    pub projects: Vec<Entry>,
    /// The projects with [`Entry::queued`], each once
    queue: VecDeque<u64>,
    ids: u64,
    generation: u64,
    stop: bool,
}

impl State {
    pub(super) fn entry(&self, name: &ProjectName) -> Option<&Entry> {
        self.projects.iter().find(|e| e.name == *name)
    }

    pub(super) fn entry_mut(&mut self, name: &ProjectName) -> Option<&mut Entry> {
        self.projects.iter_mut().find(|e| e.name == *name)
    }

    fn by_id(&mut self, id: u64) -> Option<&mut Entry> {
        self.projects.iter_mut().find(|e| e.id == id)
    }

    /// `name` with the first count that makes it new
    fn free_name(&self, name: ProjectName) -> ProjectName {
        let mut free = name.clone();
        let mut count = 2;
        while self.entry(&free).is_some() {
            free = ProjectName(format!("{name}~{count}"));
            count += 1;
        }
        free
    }

    fn queue(&mut self, id: u64, reason: Reason) {
        let Some(entry) = self.by_id(id) else {
            return;
        };
        if entry.queued.is_none() {
            entry.queued = Some(reason);
            self.queue.push_back(id);
        } else {
            entry.queued = entry.queued.max(Some(reason));
        }
    }

    fn idle(&self) -> bool {
        self.queue.is_empty() && !self.projects.iter().any(|e| e.running)
    }

    /// The first queued project that no worker has
    fn take(&mut self) -> Option<Job> {
        let at = (0..self.queue.len()).find(|i| {
            let id = self.queue[*i];
            self.projects.iter().any(|e| e.id == id && !e.running)
        })?;
        let id = self.queue.remove(at)?;
        let entry = self.by_id(id)?;
        entry.running = true;
        Some(Job {
            id,
            name: entry.name.clone(),
            spec: entry.spec.clone(),
            reason: entry.queued.take()?,
            inputs: entry.inputs.clone(),
        })
    }
}

/// A load a worker does
struct Job {
    id: u64,
    name: ProjectName,
    spec: Arc<OpenSpec>,
    reason: Reason,
    inputs: Option<Arc<Inputs>>,
}

/// What the workspace, its workers and its watcher share
#[derive(Debug)]
pub(super) struct Shared {
    pub options: WorkspaceOptions,
    pub cache: Arc<BoardCache>,
    state: Mutex<State>,
    /// Work was queued or finished, or the workspace is gone
    changed: Condvar,
    events: Sender,
    #[cfg(not(target_arch = "wasm32"))]
    pub watcher: std::sync::OnceLock<super::watch::Handle>,
}

impl Shared {
    pub(super) fn new(options: WorkspaceOptions, events: Sender) -> Shared {
        Shared {
            cache: Arc::new(BoardCache::new(options.boards_max)),
            options,
            state: Mutex::default(),
            changed: Condvar::new(),
            events,
            #[cfg(not(target_arch = "wasm32"))]
            watcher: std::sync::OnceLock::new(),
        }
    }

    /// The state, never held across a load or a file read
    pub(super) fn lock(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .expect("nothing panics while the state is locked")
    }

    pub(super) fn send(&self, event: Event) {
        self.events.send(event);
    }

    /// Has the watcher look at the directories again
    fn look(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(watcher) = self.watcher.get() {
            watcher.look();
        }
    }

    pub(super) fn open(&self, mut spec: OpenSpec) -> ProjectName {
        // So a design is one project whichever of its files opens it
        spec.path = design_of(&spec.path);
        let place = |spec: &OpenSpec| {
            let others: Vec<PathBuf> = spec.others.iter().map(|p| plain(p)).collect();
            (plain(&spec.path), others)
        };
        let here = place(&spec);
        let open: Vec<(ProjectName, Arc<OpenSpec>)> = {
            let state = self.lock();
            let projects = state.projects.iter();
            projects.map(|e| (e.name.clone(), e.spec.clone())).collect()
        };
        if let Some((name, _)) = open.into_iter().find(|(_, spec)| place(spec) == here) {
            return name;
        }
        let wanted = spec.name.clone().unwrap_or_else(|| name_of(&spec.path));
        let mut state = self.lock();
        let name = state.free_name(wanted);
        state.ids += 1;
        let id = state.ids;
        state.projects.push(Entry {
            id,
            name: name.clone(),
            spec: Arc::new(spec),
            queued: None,
            running: false,
            loading: None,
            snapshot: None,
            error: None,
            inputs: None,
            power_state: None,
        });
        state.queue(id, Reason::Asked);
        drop(state);
        self.changed.notify_all();
        name
    }

    pub(super) fn close(&self, name: &ProjectName) -> bool {
        let mut state = self.lock();
        let Some(at) = state.projects.iter().position(|e| e.name == *name) else {
            return false;
        };
        let closed = state.projects.remove(at);
        state.queue.retain(|id| *id != closed.id);
        drop(state);
        self.changed.notify_all();
        self.look();
        self.send(Event::Closed {
            project: closed.name,
        });
        true
    }

    pub(super) fn reload(&self, name: &ProjectName) -> bool {
        let mut state = self.lock();
        let Some(id) = state.entry(name).map(|e| e.id) else {
            return false;
        };
        state.queue(id, Reason::Asked);
        drop(state);
        self.changed.notify_all();
        true
    }

    /// Queues the projects whose files `touched` says may have changed
    fn queue_touched(&self, touched: impl Fn(&Inputs) -> bool) {
        let mut state = self.lock();
        let ids: Vec<u64> = state
            .projects
            .iter()
            // One that never finished a load is loading, and looks at its files after
            .filter(|e| e.running || e.inputs.as_ref().is_some_and(|i| touched(i)))
            .map(|e| e.id)
            .collect();
        for id in &ids {
            state.queue(*id, Reason::Changed);
        }
        drop(state);
        if !ids.is_empty() {
            self.changed.notify_all();
        }
    }

    pub(super) fn files_changed(&self, paths: &[PathBuf]) {
        let paths: Vec<PathBuf> = paths.iter().map(|p| plain(p)).collect();
        self.queue_touched(|inputs| paths.iter().any(|p| inputs.touches(p)));
    }

    /// Looks at the projects with files in `dirs`, or at every project
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn dirs_changed(&self, dirs: Option<&BTreeSet<PathBuf>>) {
        self.queue_touched(|inputs| dirs.is_none_or(|dirs| !inputs.dirs().is_disjoint(dirs)));
    }

    /// The directories of every project's files
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn dirs(&self) -> BTreeSet<PathBuf> {
        let state = self.lock();
        let inputs = state.projects.iter().filter_map(|e| e.inputs.as_ref());
        inputs.flat_map(|i| i.dirs()).collect()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn stopped(&self) -> bool {
        self.lock().stop
    }

    /// Has every thread end once it is done with what it does
    pub(super) fn stop(&self) {
        self.lock().stop = true;
        self.changed.notify_all();
        self.look();
    }

    /// Waits until no project is queued or loading; `false` when that takes longer than `timeout`
    pub(super) fn wait_idle(&self, timeout: Duration) -> bool {
        let start = Instant::now();
        let mut state = self.lock();
        while !state.idle() {
            let Some(left) = timeout.checked_sub(start.elapsed()) else {
                return false;
            };
            state = self
                .changed
                .wait_timeout(state, left)
                .expect("nothing panics while the state is locked")
                .0;
        }
        true
    }

    fn next_job(&self) -> Option<Job> {
        let mut state = self.lock();
        loop {
            if state.stop {
                return None;
            }
            if let Some(job) = state.take() {
                return Some(job);
            }
            state = self
                .changed
                .wait(state)
                .expect("nothing panics while the state is locked");
        }
    }

    /// A worker thread: loads projects until the workspace is gone
    pub(super) fn work(&self) {
        while let Some(job) = self.next_job() {
            self.run(&job);
        }
    }

    fn run(&self, job: &Job) {
        match self.changed_since(job) {
            Changed::Nothing => {}
            Changed::Reviews(loaded) => self.finish(job, *loaded),
            Changed::Design => self.load(job),
        }
        // Idle only once its events are out
        if let Some(entry) = self.lock().by_id(job.id) {
            entry.running = false;
        }
        self.changed.notify_all();
    }

    /// What a job has to read again
    fn changed_since(&self, job: &Job) -> Changed {
        let Some(was) = job
            .inputs
            .as_ref()
            .filter(|_| job.reason == Reason::Changed)
        else {
            return Changed::Design;
        };
        let now = was.read_again();
        if now == **was {
            return Changed::Nothing;
        }
        let snapshot = {
            let mut state = self.lock();
            let entry = state.by_id(job.id).filter(|e| e.error.is_none());
            entry.and_then(|e| e.snapshot.clone())
        };
        let Some(snapshot) = snapshot.filter(|s| was.differ_only_in(&now, &s.review_path())) else {
            return Changed::Design;
        };
        let result = Ok(snapshot.with_reviews_of_now());
        // Else a file changed while the verdicts were read
        match was.read_again() == now {
            true => Changed::Reviews(Box::new(Loaded {
                result,
                inputs: now,
            })),
            false => Changed::Design,
        }
    }

    fn load(&self, job: &Job) {
        if let Some(entry) = self.lock().by_id(job.id) {
            entry.loading = Some(LoadState::Loading);
        }
        self.send(Event::Started {
            project: job.name.clone(),
        });
        let tries_max = self.options.load_tries_max;
        let loaded = load(&job.spec, &job.name, &self.cache, tries_max, &mut |stage| {
            if let Some(entry) = self.lock().by_id(job.id) {
                entry.loading = Some(match stage {
                    Stage::Importing(_) => LoadState::Loading,
                    Stage::Checking => LoadState::Checking,
                });
            }
            self.send(Event::Stage {
                project: job.name.clone(),
                stage,
            });
        });
        self.finish(job, loaded);
    }

    /// Publishes what a load gave, unless the project was closed meanwhile
    fn finish(&self, job: &Job, loaded: Loaded) {
        let Loaded { result, inputs } = loaded;
        let project = job.name.clone();
        let mut events = Vec::new();
        // The snapshot replaced is dropped after the lock
        let mut replaced = None;
        let mut state = self.lock();
        let generation = state.generation + 1;
        if let Some(entry) = state.by_id(job.id) {
            entry.loading = None;
            entry.inputs = Some(Arc::new(inputs.clone()));
            match result {
                Ok(mut snapshot) => {
                    snapshot.generation = generation;
                    snapshot.inputs = inputs;
                    let known = |s: &String| snapshot.power_states().contains(&s.as_str());
                    let gone = entry.power_state.as_ref().is_some_and(|s| !known(s));
                    replaced = entry.snapshot.replace(Arc::new(snapshot));
                    entry.error = None;
                    events.push(Event::Loaded {
                        project: project.clone(),
                        generation,
                    });
                    if gone {
                        entry.power_state = None;
                        events.push(Event::PowerState {
                            project,
                            state: None,
                        });
                    }
                    state.generation = generation;
                }
                Err(error) => {
                    let error = Arc::new(error);
                    entry.error = Some(error.clone());
                    events.push(Event::Failed { project, error });
                }
            }
        }
        drop(state);
        drop(replaced);
        self.look();
        for event in events {
            self.send(event);
        }
    }
}

/// A project's name from its path: the main file's name without its extension, or the directory's
fn name_of(path: &Path) -> ProjectName {
    let resolved = plain(path);
    let stem = if resolved.is_dir() {
        resolved.file_name()
    } else {
        resolved.file_stem()
    };
    stem.and_then(|s| ProjectName::new(&s.to_string_lossy()))
        .unwrap_or_else(|| ProjectName("project".to_owned()))
}
