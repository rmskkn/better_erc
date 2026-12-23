//! Work off the UI thread.

use std::io;
use std::thread::JoinHandle;

/// Runs `work` on a thread of its own, named `name`. Every thread of the app starts here. The UI thread waits for
/// none but `berc-events`, when the app closes.
///
/// A thread can outlive the window, so `work` holds no `egui::Context`, no `Session`, no `Repainter`, `Jobs` or
/// `Messages`: the last owner frees the window's textures, and doing that while the process exits crashes. It gets a
/// `better_erc_review::Wake` and sends its result over a channel.
///
/// # Errors
///
/// The system gives no thread.
pub(crate) fn spawn(
    name: &str,
    work: impl FnOnce() + Send + 'static,
) -> io::Result<JoinHandle<()>> {
    std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(work)
}
