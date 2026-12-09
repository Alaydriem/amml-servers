use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};

use super::DetailsFile;

#[derive(Debug, Default)]
struct State {
    files: HashMap<String, Arc<DetailsFile>>,
    problems: HashMap<String, String>,
    version: u64,
}

/// The last good details file of each URL, and the problem of the last fetch that failed. Clones share one book.
#[derive(Debug, Clone, Default)]
pub struct DetailsBook {
    state: Arc<RwLock<State>>,
}

impl DetailsBook {
    pub fn new() -> Self {
        Self::default()
    }

    /// Keeps `file` as the good copy of `url` and clears the URL's problem.
    pub fn record(&self, url: &str, file: Arc<DetailsFile>) {
        let mut state = self.state.write().unwrap_or_else(PoisonError::into_inner);
        state.files.insert(url.to_string(), file);
        state.problems.remove(url);
        state.version += 1;
    }

    pub fn get(&self, url: &str) -> Option<Arc<DetailsFile>> {
        let state = self.state.read().unwrap_or_else(PoisonError::into_inner);
        state.files.get(url).cloned()
    }

    /// Notes why the last fetch of `url` failed. The good copy stays.
    pub fn fail(&self, url: &str, reason: String) {
        let mut state = self.state.write().unwrap_or_else(PoisonError::into_inner);
        if state.problems.get(url) == Some(&reason) {
            return;
        }
        state.problems.insert(url.to_string(), reason);
        state.version += 1;
    }

    pub fn problem(&self, url: &str) -> Option<String> {
        let state = self.state.read().unwrap_or_else(PoisonError::into_inner);
        state.problems.get(url).cloned()
    }

    /// Rises with every `record` and with every `fail` that gives a new reason.
    pub fn version(&self) -> u64 {
        self.state.read().unwrap_or_else(PoisonError::into_inner).version
    }
}
