use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};

use super::ServerStatus;

/// The last status each server address answered. Clones share one book.
#[derive(Debug, Clone, Default)]
pub struct StatusBook {
    by_address: Arc<RwLock<HashMap<String, ServerStatus>>>,
}

impl StatusBook {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&self, host: &str, port: u16, status: ServerStatus) {
        let mut map = self.by_address.write().unwrap_or_else(PoisonError::into_inner);
        map.insert(Self::address(host, port), status);
    }

    pub fn get(&self, host: &str, port: u16) -> Option<ServerStatus> {
        let map = self.by_address.read().unwrap_or_else(PoisonError::into_inner);
        map.get(&Self::address(host, port)).cloned()
    }

    fn address(host: &str, port: u16) -> String {
        format!("{}:{port}", host.to_ascii_lowercase())
    }
}
