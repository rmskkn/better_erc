//! Waking the window from a thread that does not keep it alive.
//!
//! An [`egui::Context`] keeps textures and callbacks alive, and the thread that drops the last clone frees them. On a
//! thread that outlives the window this happens while the process exits and the graphics driver is gone. So a thread
//! gets a [`Wake`]: only the UI's [`Waker`] has the context, and takes it back on the UI thread.

use egui::Context;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

type Shared = Arc<Mutex<Option<Context>>>;

fn lock(shared: &Shared) -> MutexGuard<'_, Option<Context>> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The UI's end; when it is dropped, its [`Wake`]s do nothing any more
#[derive(Default)]
pub struct Waker(Shared);

impl Waker {
    /// A handle for a thread to wake `ctx` with
    pub fn wake(&self, ctx: &Context) -> Wake {
        lock(&self.0).get_or_insert_with(|| ctx.clone());
        self.handle()
    }

    /// A handle that does nothing until [`Self::wake`] gave a context
    pub fn handle(&self) -> Wake {
        Wake(self.0.clone())
    }

    /// Takes the context back, on the calling thread
    pub fn end(&self) {
        let ctx = lock(&self.0).take();
        drop(ctx);
    }
}

impl Drop for Waker {
    fn drop(&mut self) {
        self.end();
    }
}

impl std::fmt::Debug for Waker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Waker").finish_non_exhaustive()
    }
}

/// A thread's end: asks for a frame while the window is there
#[derive(Clone, Default)]
pub struct Wake(Shared);

impl Wake {
    /// Asks for a frame
    pub fn wake(&self) {
        // Under the lock, so that the context is never freed here
        if let Some(ctx) = lock(&self.0).as_ref() {
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_handle_does_not_keep_the_context() {
        let ctx = Context::default();
        let kept = Arc::new(());
        let gone = Arc::downgrade(&kept);
        ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, kept));
        let waker = Waker::default();
        let wake = waker.wake(&ctx);
        drop(ctx);
        wake.wake();
        assert!(gone.upgrade().is_some());
        drop(waker);
        assert!(gone.upgrade().is_none());
        wake.wake();
    }
}
