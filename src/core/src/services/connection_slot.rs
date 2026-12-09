use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// One of the limited connection thread slots; released on drop.
pub struct ConnectionSlot {
    active: Arc<AtomicUsize>,
}

impl ConnectionSlot {
    /// Takes a slot, or `None` when `max` are in use.
    pub fn take(active: &Arc<AtomicUsize>, max: usize) -> Option<Self> {
        if active.fetch_add(1, Ordering::AcqRel) >= max {
            active.fetch_sub(1, Ordering::AcqRel);
            return None;
        }
        Some(Self { active: Arc::clone(active) })
    }
}

impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        self.active.fetch_sub(1, Ordering::AcqRel);
    }
}
