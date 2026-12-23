//! Work off the UI thread.

use std::io;

/// Runs `work` on a thread of its own, named `name`. Every thread of the app starts here; the UI thread never waits
/// for one.
///
/// # Errors
///
/// The system gives no thread.
pub(crate) fn spawn(name: &str, work: impl FnOnce() + Send + 'static) -> io::Result<()> {
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(work)
        .map(drop)
}
