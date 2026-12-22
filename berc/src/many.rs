//! One task over many designs, several at a time, for the commands that take more than one.

use crate::progress::Delayed;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// How many designs a command works on at a time
#[derive(clap::Args)]
pub struct Jobs {
    /// How many designs to work on at a time
    #[arg(long, value_name = "N", default_value = "4")]
    jobs: NonZeroUsize,
}

impl Jobs {
    /// `run` on each design, the results in the order of `designs`; `spinner` counts the designs done
    pub fn map<T: Send>(
        &self,
        designs: &[PathBuf],
        spinner: &Delayed,
        run: impl Fn(&Path) -> T + Sync,
    ) -> Vec<T> {
        let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let worker = || {
            let mut mine: Vec<(usize, T)> = Vec::new();
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(design) = designs.get(i) else {
                    break mine;
                };
                mine.push((i, run(design)));
                let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                spinner.set(format!("{n} of {} designs done", designs.len()));
            }
        };
        let mut results: Vec<(usize, T)> = std::thread::scope(|s| {
            let workers: Vec<_> = (0..self.jobs.get().min(designs.len()))
                .map(|_| s.spawn(worker))
                .collect();
            workers
                .into_iter()
                .flat_map(|w| w.join().expect("no design makes a worker panic"))
                .collect()
        });
        results.sort_by_key(|(i, _)| *i);
        results.into_iter().map(|(_, t)| t).collect()
    }
}
