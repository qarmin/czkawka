//! Cooperative cancellation shared by every strategy.
//!
//! One repair operation runs at a time per process, so the flag is process-wide: threading it
//! through every strategy would touch dozens of signatures for no extra isolation.

use std::sync::{
    Arc, RwLock,
    atomic::{AtomicBool, Ordering},
};

static CURRENT: RwLock<Option<Arc<AtomicBool>>> = RwLock::new(None);

/// Installs `flag` as the cancellation flag until dropped.
pub struct CancelScope;

impl CancelScope {
    pub fn install(flag: Arc<AtomicBool>) -> Self {
        if let Ok(mut current) = CURRENT.write() {
            *current = Some(flag);
        }
        Self
    }
}

impl Drop for CancelScope {
    fn drop(&mut self) {
        if let Ok(mut current) = CURRENT.write() {
            *current = None;
        }
    }
}

/// The flag of the running operation, to hand to code that polls its own.
pub fn current_flag() -> Option<Arc<AtomicBool>> {
    CURRENT.read().ok().and_then(|current| current.clone())
}

pub fn is_cancelled() -> bool {
    CURRENT
        .read()
        .is_ok_and(|current| current.as_ref().is_some_and(|flag| flag.load(Ordering::Relaxed)))
}
