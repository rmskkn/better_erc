//! Watches the directories of the open projects' files and has a project looked at when one of them changes.
//!
//! An event only says "look again": the contents' hashes decide whether a project is loaded again, so a file written
//! again the same, or a neighbour's change, loads nothing.

use super::event::Event;
use super::job::Shared;
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};

/// File events waiting for the thread; past it every project is looked at
const EVENTS_MAX: usize = 1024;

enum Message {
    /// Other projects or files may be open, or the workspace is gone
    Look,
    Files(notify::Event),
}

/// The workspace's end of the watching thread
#[derive(Debug)]
pub(super) struct Handle {
    messages: SyncSender<Message>,
}

impl Handle {
    /// Has the thread read the workspace's state again
    pub(super) fn look(&self) {
        if self.messages.try_send(Message::Look).is_err() {
            // Full: the thread has messages to read and reads the state after them
        }
    }
}

/// Starts to watch the files of the projects of `shared`
///
/// # Errors
///
/// The system gives no watcher or no thread.
pub(super) fn start(shared: &Arc<Shared>) -> Result<(), notify::Error> {
    let (messages, received) = sync_channel(EVENTS_MAX);
    let overflowed = Arc::new(AtomicBool::new(false));
    let handler = {
        let (messages, overflowed) = (messages.clone(), overflowed.clone());
        move |event: notify::Result<notify::Event>| {
            let lost = match event {
                Ok(event) if matches!(event.kind, EventKind::Access(_)) => false,
                Ok(event) => {
                    event.need_rescan() || messages.try_send(Message::Files(event)).is_err()
                }
                Err(_) => true,
            };
            if lost {
                overflowed.store(true, Ordering::SeqCst);
                if messages.try_send(Message::Look).is_err() {
                    // Full: the flag is read after the messages
                }
            }
        }
    };
    let mut thread = Watching {
        watcher: notify::recommended_watcher(handler)?,
        shared: shared.clone(),
        received,
        overflowed,
        dirs: BTreeSet::new(),
        refused: false,
    };
    std::thread::Builder::new()
        .name("berc-watch".to_owned())
        .spawn(move || thread.run())
        .map_err(notify::Error::io)?;
    shared
        .watcher
        .set(Handle { messages })
        .expect("a workspace starts one watcher");
    Ok(())
}

struct Watching {
    watcher: RecommendedWatcher,
    shared: Arc<Shared>,
    received: Receiver<Message>,
    overflowed: Arc<AtomicBool>,
    /// The directories watched
    dirs: BTreeSet<PathBuf>,
    /// A directory could not be watched, and the reader knows
    refused: bool,
}

impl Watching {
    fn run(&mut self) {
        while let Ok(first) = self.received.recv() {
            let mut paths = Vec::new();
            self.read(first, &mut paths);
            if !paths.is_empty() {
                self.settle(&mut paths);
            }
            if self.shared.stopped() {
                return;
            }
            if self.overflowed.swap(false, Ordering::SeqCst) {
                self.shared.dirs_changed(None);
            } else if !paths.is_empty() {
                self.shared.files_changed(&paths);
            }
            self.watch_dirs();
        }
    }

    /// Reads events until none came for the debounce time: a save is often several writes
    fn settle(&mut self, paths: &mut Vec<PathBuf>) {
        while paths.len() < EVENTS_MAX {
            match self.received.recv_timeout(self.shared.options.debounce) {
                Ok(message) => self.read(message, paths),
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn read(&mut self, message: Message, paths: &mut Vec<PathBuf>) {
        let Message::Files(event) = message else {
            return;
        };
        if matches!(
            event.kind,
            EventKind::Remove(_) | EventKind::Modify(notify::event::ModifyKind::Name(_))
        ) {
            // A directory that went away is watched again when it is back
            for path in &event.paths {
                if self.dirs.remove(path) && self.watcher.unwatch(path).is_err() {
                    // The system dropped the watch with the directory
                }
            }
        }
        paths.extend(event.paths);
    }

    /// Watches the directories the projects' files are in now
    fn watch_dirs(&mut self) {
        let wanted = self.shared.dirs();
        for gone in self.dirs.difference(&wanted) {
            if self.watcher.unwatch(gone).is_err() {
                // The system dropped the watch with the directory
            }
        }
        self.dirs.retain(|d| wanted.contains(d));
        let mut new = BTreeSet::new();
        for dir in wanted.difference(&self.dirs).filter(|d| d.is_dir()) {
            match self.watcher.watch(dir, RecursiveMode::NonRecursive) {
                Ok(()) => {
                    new.insert(dir.clone());
                }
                Err(e) if !self.refused => {
                    self.refused = true;
                    self.shared.send(Event::NotWatching { why: e.to_string() });
                }
                Err(_) => {}
            }
        }
        if !new.is_empty() {
            // Files may have changed between the load and the watch
            self.shared.dirs_changed(Some(&new));
            self.dirs.append(&mut new);
        }
    }
}
