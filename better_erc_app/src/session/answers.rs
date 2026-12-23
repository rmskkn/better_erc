//! The answers of the workspace's queries, asked once and kept while they are right.
//!
//! A view calls [`Session::ask`] in every frame. While [`Selection::key`] is the one a kept answer rests on, that
//! answer comes back at once. Else a worker thread runs the query, and the old answer stays until the new one is
//! there.

use super::{Session, lock};
use crate::task;
use better_erc::workspace::{Scope, Selection, SelectionKey};
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::fmt::Debug;
use std::hash::Hash;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use ve_app::Repainter;

/// A question to the selected boards, with everything its answer depends on: a filter, an item
pub trait Query: Clone + Eq + Hash + Debug + Send + Sync + 'static {
    /// Plain data to draw
    type Answer: Send + Sync + 'static;

    /// Answers on a worker thread; it may take its time
    fn run(&self, on: &Selection) -> Self::Answer;
}

/// What is known of a query's answer now
#[derive(Debug)]
pub struct Reply<T> {
    /// The answer, or the last good one while `pending` or after an error; `None` before the first
    pub value: Option<Arc<T>>,
    /// The answer to the boards as they are now is being worked out
    pub pending: bool,
    /// Why there is no answer to the boards as they are now
    pub error: Option<String>,
}

impl<T> Reply<T> {
    /// The reply with `last`, the answer drawn last, in place of one that is still missing; for a query whose own
    /// value changes, so that the view does not blink. Keeps the answer in `last` for the next frame.
    #[must_use]
    pub fn or_last(mut self, last: &mut Option<Arc<T>>) -> Reply<T> {
        match &self.value {
            None if self.pending => self.value = last.clone(),
            value => *last = value.clone(),
        }
        self
    }
}

/// How queries are answered
#[derive(Clone, Copy, Debug)]
pub struct AnswerOptions {
    /// The threads that run queries
    pub threads: usize,
    /// How many queries wait for a thread; one more waits for the next frame
    pub waiting: usize,
    /// How many answers are kept of each kind of query; the least recently used one goes first
    pub kept: usize,
}

impl Default for AnswerOptions {
    fn default() -> AnswerOptions {
        AnswerOptions {
            threads: 2,
            waiting: 32,
            kept: 32,
        }
    }
}

type Job = Box<dyn FnOnce() + Send>;

/// The kept answers and the threads that make them
#[derive(Debug)]
pub(super) struct Answers {
    options: AnswerOptions,
    shared: Arc<Shared>,
    /// The way to the threads, started by the first query; why there are none
    jobs: OnceLock<Result<SyncSender<Job>, String>>,
}

#[derive(Debug, Default)]
struct Shared {
    /// A [`Table`] for each kind of query
    tables: Mutex<HashMap<TypeId, Box<dyn Any + Send>>>,
    running: Mutex<usize>,
    done: Condvar,
}

struct Table<Q: Query> {
    slots: HashMap<(Scope, Q), Slot<Q::Answer>>,
    /// Counts the questions, to tell which answer was used last
    clock: u64,
}

struct Slot<T> {
    value: Option<Arc<T>>,
    /// The boards that `value` or `error` answers for
    answered: Option<SelectionKey>,
    error: Option<String>,
    is_running: bool,
    used: u64,
}

impl<Q: Query> Default for Table<Q> {
    fn default() -> Self {
        Table {
            slots: HashMap::new(),
            clock: 0,
        }
    }
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Slot {
            value: None,
            answered: None,
            error: None,
            is_running: false,
            used: 0,
        }
    }
}

impl<Q: Query> Table<Q> {
    /// The slot of a question, now the one used last; the oldest beyond `kept` goes
    fn slot(&mut self, scope: &Scope, query: &Q, kept: usize) -> &mut Slot<Q::Answer> {
        let key = (scope.clone(), query.clone());
        if !self.slots.contains_key(&key) && self.slots.len() >= kept.max(1) {
            let idle = self.slots.iter().filter(|(_, s)| !s.is_running);
            let oldest = idle.min_by_key(|(_, s)| s.used).map(|(k, _)| k.clone());
            if let Some(oldest) = oldest {
                self.slots.remove(&oldest);
            }
        }
        self.clock += 1;
        let slot = self.slots.entry(key).or_default();
        slot.used = self.clock;
        slot
    }
}

impl Shared {
    fn with_table<Q: Query, R>(&self, f: impl FnOnce(&mut Table<Q>) -> R) -> R {
        let mut tables = lock(&self.tables);
        let table = tables
            .entry(TypeId::of::<Q>())
            .or_insert_with(|| Box::new(Table::<Q>::default()));
        let table = table
            .downcast_mut::<Table<Q>>()
            .expect("a table is kept under the type of its query");
        f(table)
    }

    fn count(&self, change: impl FnOnce(&mut usize)) {
        change(&mut lock(&self.running));
        self.done.notify_all();
    }

    /// Runs a query and keeps its answer
    fn answer<Q: Query>(&self, query: Q, on: &Selection) {
        let result = catch_unwind(AssertUnwindSafe(|| query.run(on)));
        self.with_table::<Q, _>(|table| {
            let slot = table.slots.entry((on.scope.clone(), query)).or_default();
            slot.is_running = false;
            slot.answered = Some(on.key());
            match result {
                Ok(answer) => {
                    slot.value = Some(Arc::new(answer));
                    slot.error = None;
                }
                Err(panic) => slot.error = Some(panic_text(panic.as_ref())),
            }
        });
    }
}

fn panic_text(panic: &(dyn Any + Send)) -> String {
    let text = panic.downcast_ref::<String>().map(String::as_str);
    let text = text.or_else(|| panic.downcast_ref::<&str>().copied());
    format!("The query failed: {}", text.unwrap_or("no reason given"))
}

impl Answers {
    pub(super) fn new(options: AnswerOptions) -> Answers {
        Answers {
            options,
            shared: Arc::default(),
            jobs: OnceLock::new(),
        }
    }

    fn ask<Q: Query>(
        &self,
        on: Selection,
        query: &Q,
        repainter: Option<&Repainter>,
    ) -> Reply<Q::Answer> {
        let kept = self.options.kept;
        if on.projects.is_empty() {
            // Nothing is loaded: no query has rows to give, and an empty answer would look like a result
            return self.shared.with_table::<Q, _>(|table| Reply {
                value: table.slot(&on.scope, query, kept).value.clone(),
                pending: false,
                error: None,
            });
        }
        let key = on.key();
        let scope = on.scope.clone();
        // The reply is what is known before the query starts, however fast that is
        let (start, mut reply) = self.shared.with_table::<Q, _>(|table| {
            let slot = table.slot(&scope, query, kept);
            let answered = slot.answered.as_ref() == Some(&key);
            let start = !answered && !slot.is_running;
            slot.is_running |= start;
            let reply = Reply {
                value: slot.value.clone(),
                pending: !answered,
                error: slot.error.clone().filter(|_| answered),
            };
            (start, reply)
        });
        if !start {
            return reply;
        }
        if let Err(refused) = self.start(on, query.clone(), repainter.cloned()) {
            self.shared.with_table::<Q, _>(|table| {
                let slot = table.slot(&scope, query, kept);
                slot.is_running = false;
                if let Refused::NoThread(why) = refused {
                    slot.answered = Some(key);
                    slot.error = Some(why.clone());
                    reply.pending = false;
                    reply.error = Some(why);
                }
            });
        }
        reply
    }

    fn start<Q: Query>(
        &self,
        on: Selection,
        query: Q,
        repainter: Option<Repainter>,
    ) -> Result<(), Refused> {
        let jobs = self.jobs.get_or_init(|| workers(self.options));
        let jobs = jobs.as_ref().map_err(|e| Refused::NoThread(e.clone()))?;
        let shared = self.shared.clone();
        shared.count(|n| *n += 1);
        let job: Job = Box::new(move || {
            shared.answer(query, &on);
            shared.count(|n| *n -= 1);
            if let Some(repainter) = repainter {
                repainter.repaint();
            }
        });
        jobs.try_send(job).map_err(|e| {
            self.shared.count(|n| *n -= 1);
            match e {
                // A job that ends repaints, and the frame asks again
                TrySendError::Full(_) => Refused::Busy,
                TrySendError::Disconnected(_) => {
                    Refused::NoThread("The threads that answer queries ended".to_owned())
                }
            }
        })
    }

    fn wait(&self, timeout: Duration) -> bool {
        let end = Instant::now() + timeout;
        let mut running = lock(&self.shared.running);
        while *running > 0 {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            let waited = self.shared.done.wait_timeout(running, left);
            running = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
        true
    }
}

/// Why a query was not started
enum Refused {
    /// All threads have enough to do
    Busy,
    NoThread(String),
}

/// Starts the threads; they end when the sender is dropped
fn workers(options: AnswerOptions) -> Result<SyncSender<Job>, String> {
    let (jobs, queue) = sync_channel::<Job>(options.waiting);
    let queue = Arc::new(Mutex::new(queue));
    for _ in 0..options.threads.max(1) {
        let queue = queue.clone();
        task::spawn("berc-query", move || work(&queue))
            .map_err(|e| format!("No thread to answer queries: {e}"))?;
    }
    Ok(jobs)
}

fn work(queue: &Mutex<Receiver<Job>>) {
    loop {
        let job = lock(queue).recv();
        match job {
            Ok(job) => job(),
            Err(_) => return,
        }
    }
}

impl Session {
    /// The answer to `query` on the boards of `scope`. Call it in every frame: it never blocks, and a new answer
    /// repaints the window.
    pub fn ask<Q: Query>(&self, scope: &Scope, query: &Q) -> Reply<Q::Answer> {
        let on = self.workspace().select(scope);
        let repainter = self.0.bar.get().map(|bar| &bar.repainter);
        self.0.answers.ask(on, query, repainter)
    }

    /// Waits until no query runs, for tests and tools; false after `timeout`
    pub fn wait_answers(&self, timeout: Duration) -> bool {
        self.0.answers.wait(timeout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use better_erc::workspace::{OpenSpec, Workspace, WorkspaceOptions};
    use std::path::Path;

    const PATIENCE: Duration = Duration::from_secs(60);

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    enum Ask {
        Parts,
        Fail,
        Number(usize),
    }

    impl Query for Ask {
        type Answer = usize;

        fn run(&self, on: &Selection) -> usize {
            match self {
                Ask::Parts => on.parts().len(),
                Ask::Fail => panic!("made to fail"),
                Ask::Number(n) => *n,
            }
        }
    }

    fn loaded() -> Workspace {
        let (workspace, _events) = Workspace::new(WorkspaceOptions {
            watch: false,
            ..WorkspaceOptions::default()
        });
        let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
        workspace.open(OpenSpec::new(
            sources.join("i2c-10_non_equal_pull_ups.kicad_sch"),
        ));
        assert!(workspace.wait_idle(PATIENCE));
        workspace
    }

    fn settled(answers: &Answers, workspace: &Workspace, query: &Ask) -> Reply<usize> {
        let on = || workspace.select(&Scope::Workspace);
        assert!(answers.ask(on(), query, None).pending);
        assert!(answers.wait(PATIENCE));
        answers.ask(on(), query, None)
    }

    #[test]
    fn an_answer_is_kept_until_the_boards_change() {
        let workspace = loaded();
        let answers = Answers::new(AnswerOptions::default());
        let first = settled(&answers, &workspace, &Ask::Parts);
        assert!(!first.pending && first.error.is_none());
        let first = first.value.unwrap();
        assert!(*first > 0);

        let project = workspace.projects()[0].name.clone();
        workspace.reload(&project);
        assert!(workspace.wait_idle(PATIENCE));
        let on = workspace.select(&Scope::Workspace);
        let old = answers.ask(on.clone(), &Ask::Parts, None);
        assert!(old.pending, "a reload asks again");
        assert!(
            Arc::ptr_eq(&old.value.unwrap(), &first),
            "the old one stays"
        );
        assert!(answers.wait(PATIENCE));
        assert!(!answers.ask(on, &Ask::Parts, None).pending);
    }

    #[test]
    fn a_query_that_fails_says_so_once() {
        let workspace = loaded();
        let answers = Answers::new(AnswerOptions::default());
        let reply = settled(&answers, &workspace, &Ask::Fail);
        assert!(!reply.pending);
        assert_eq!(reply.error.unwrap(), "The query failed: made to fail");
    }

    #[test]
    fn the_answer_used_last_stays() {
        let workspace = loaded();
        let answers = Answers::new(AnswerOptions {
            kept: 2,
            ..AnswerOptions::default()
        });
        for n in [1, 2, 1, 3] {
            answers.ask(workspace.select(&Scope::Workspace), &Ask::Number(n), None);
            assert!(answers.wait(PATIENCE));
        }
        let on = workspace.select(&Scope::Workspace);
        assert!(!answers.ask(on.clone(), &Ask::Number(1), None).pending);
        assert!(answers.ask(on, &Ask::Number(2), None).pending);
    }

    #[test]
    fn nothing_open_asks_nothing() {
        let (workspace, _events) = Workspace::new(WorkspaceOptions::default());
        let answers = Answers::new(AnswerOptions::default());
        let reply = answers.ask(workspace.select(&Scope::Workspace), &Ask::Parts, None);
        assert!(reply.value.is_none() && !reply.pending);
    }

    #[test]
    fn the_last_answer_stands_in_until_the_next() {
        let reply = |value: Option<u8>, pending| Reply {
            value: value.map(Arc::new),
            pending,
            error: None,
        };
        let mut last = None;
        let shown = |r: Reply<u8>| r.value.map(|v| *v);
        assert_eq!(shown(reply(Some(1), false).or_last(&mut last)), Some(1));
        assert_eq!(shown(reply(None, true).or_last(&mut last)), Some(1));
        assert_eq!(shown(reply(None, false).or_last(&mut last)), None);
        assert_eq!(last, None);
    }
}
