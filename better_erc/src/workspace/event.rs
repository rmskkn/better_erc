//! What the session tells its reader: [`Event`]s on a bounded channel ([`Events`]).

use super::{LoadError, ProjectName};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError, sync_channel};
use std::time::Duration;

/// Something that changed in the workspace
#[derive(Clone, Debug)]
pub enum Event {
    /// A load of the project began
    Started {
        project: ProjectName,
    },
    /// The load reached a stage
    Stage {
        project: ProjectName,
        stage: Stage,
    },
    /// A new snapshot is there
    Loaded {
        project: ProjectName,
        generation: u64,
    },
    /// A load failed; the snapshot from before stays
    Failed {
        project: ProjectName,
        error: Arc<LoadError>,
    },
    Closed {
        project: ProjectName,
    },
    /// Another power state is chosen; `None`: everything on
    PowerState {
        project: ProjectName,
        state: Option<String>,
    },
    /// Files cannot be watched, and why: a project is read again only on [`Workspace::reload`](super::Workspace::reload)
    NotWatching {
        why: String,
    },
    /// Events were dropped because nobody read them: read the state of every project again
    Missed,
}

pub use erc_checks::Stage;

/// The reading end of a workspace's events
#[derive(Debug)]
pub struct Events {
    events: Receiver<Event>,
    missed: Arc<AtomicBool>,
}

impl Events {
    /// The next event, when one is waiting
    pub fn try_next(&self) -> Option<Event> {
        match self.events.try_recv() {
            Ok(event) => Some(self.read(event)),
            Err(TryRecvError::Empty | TryRecvError::Disconnected) => self.take_missed(),
        }
    }

    /// The next event, waiting for it at most `timeout`
    pub fn next_within(&self, timeout: Duration) -> Option<Event> {
        self.try_next()
            .or_else(|| match self.events.recv_timeout(timeout) {
                Ok(event) => Some(self.read(event)),
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                    self.take_missed()
                }
            })
    }

    /// The next event, waiting for it; `None` once the workspace is gone
    pub fn next_blocking(&self) -> Option<Event> {
        self.try_next()
            .or_else(|| self.events.recv().ok().map(|event| self.read(event)))
    }

    fn read(&self, event: Event) -> Event {
        if matches!(event, Event::Missed) {
            self.missed.store(false, Ordering::SeqCst);
        }
        event
    }

    fn take_missed(&self) -> Option<Event> {
        self.missed
            .swap(false, Ordering::SeqCst)
            .then_some(Event::Missed)
    }
}

/// The writing end, which never waits for the reader
#[derive(Debug)]
pub(super) struct Sender {
    events: SyncSender<Event>,
    missed: Arc<AtomicBool>,
}

impl Sender {
    pub(super) fn send(&self, event: Event) {
        // An error is a full channel or a reader that is gone
        if self.events.try_send(event).is_err() {
            self.missed.store(true, Ordering::SeqCst);
            // The reader may have emptied the channel before it could see the flag, and wait
            if self.events.try_send(Event::Missed).is_err() {
                // Still full: the reader finds the flag when it has read the rest
            }
        }
    }
}

/// A channel of at most `events_max` waiting events
pub(super) fn channel(events_max: usize) -> (Sender, Events) {
    let (sender, receiver) = sync_channel(events_max.max(1));
    let missed = Arc::new(AtomicBool::new(false));
    (
        Sender {
            events: sender,
            missed: missed.clone(),
        },
        Events {
            events: receiver,
            missed,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_channel_ends_in_missed() {
        let (sender, events) = channel(2);
        let closed = || Event::Closed {
            project: ProjectName::new("a").unwrap(),
        };
        for _ in 0..4 {
            sender.send(closed());
        }
        assert!(matches!(events.try_next(), Some(Event::Closed { .. })));
        assert!(matches!(events.try_next(), Some(Event::Closed { .. })));
        assert!(matches!(events.try_next(), Some(Event::Missed)));
        assert!(events.try_next().is_none(), "told once");
        sender.send(closed());
        assert!(matches!(events.try_next(), Some(Event::Closed { .. })));
        drop(sender);
        assert!(events.next_blocking().is_none());
    }
}
