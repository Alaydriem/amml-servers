use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use super::status_probe::StatusProbe;
use super::watch_state::WatchState;
use crate::{ServerError, StatusBook};

type Shared = Arc<(Mutex<WatchState>, Condvar)>;

/// Keeps the status book of the listed servers fresh on a background thread: it asks every server at once as soon
/// as it gets the list, then again every `interval`. Answers read the book and never wait on a server.
pub struct StatusWatcher {
    shared: Shared,
}

impl StatusWatcher {
    pub fn start(book: StatusBook, probe: StatusProbe, interval: Duration) -> Result<Self, ServerError> {
        let shared: Shared = Arc::new((Mutex::new(WatchState::default()), Condvar::new()));
        let thread_shared = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("servers-status".into())
            .spawn(move || Self::run(&thread_shared, &book, &probe, interval))
            .map_err(ServerError::Thread)?;
        Ok(Self { shared })
    }

    /// Replaces the servers to ask and asks them now.
    pub fn watch(&self, targets: Vec<(String, u16)>) {
        let (lock, wake) = &*self.shared;
        let mut state = lock.lock().unwrap_or_else(PoisonError::into_inner);
        state.targets = targets;
        state.wake = true;
        wake.notify_all();
    }

    fn run(shared: &Shared, book: &StatusBook, probe: &StatusProbe, interval: Duration) {
        let (lock, wake) = &**shared;
        let mut state = lock.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            state = wake
                .wait_timeout_while(state, interval, |state| !state.wake && !state.stop)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
            if state.stop {
                return;
            }
            state.wake = false;
            let targets = state.targets.clone();
            drop(state);
            std::thread::scope(|scope| {
                for (host, port) in &targets {
                    scope.spawn(move || {
                        if let Some(status) = probe.fetch(host, *port) {
                            book.record(host, *port, status);
                        }
                    });
                }
            });
            state = lock.lock().unwrap_or_else(PoisonError::into_inner);
        }
    }
}

impl Drop for StatusWatcher {
    // The thread ends after the round it is in; it is not joined, so a slow server never holds the caller.
    fn drop(&mut self) {
        let (lock, wake) = &*self.shared;
        lock.lock().unwrap_or_else(PoisonError::into_inner).stop = true;
        wake.notify_all();
    }
}
