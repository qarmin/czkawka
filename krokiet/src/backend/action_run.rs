//! The progress and the stop flag of a running action (delete, move, link, rename, optimize, EXIF), shared between the
//! worker and the view.

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

use czkawka_core::common::progress_data::{ProgressData, ToolStage};

#[derive(Clone, Debug, Default)]
pub struct ActionRun {
    stop: Arc<AtomicBool>,
    started: Arc<AtomicUsize>,
    total: usize,
    stage: Option<ToolStage>,
    /// Progress an action reports itself (stages of its own), which replaces the item counter when present.
    live: Arc<Mutex<Option<ProgressData>>>,
    /// How many threads the parallel actions use; 0 means all, as the setting says.
    threads: usize,
}

impl ActionRun {
    pub fn new(total: usize) -> Self {
        Self {
            total,
            ..Self::default()
        }
    }

    pub fn with_stage(total: usize, stage: ToolStage) -> Self {
        Self {
            stage: Some(stage),
            ..Self::new(total)
        }
    }

    /// The thread count of the Threads setting, which Krokiet's actions follow through the shared rayon pool.
    #[must_use]
    pub const fn with_threads(mut self, threads: usize) -> Self {
        self.threads = threads;
        self
    }

    pub const fn threads(&self) -> usize {
        self.threads
    }

    /// What `czkawka_core` would report for this action: the items finished so far out of all.
    pub fn data(&self) -> Option<ProgressData> {
        if let Some(data) = self.live.lock().ok().and_then(|live| *live) {
            return Some(data);
        }
        let mut data = ProgressData::new(self.stage?, self.total, 0);
        data.entries_checked = self.started.load(Ordering::Relaxed).saturating_sub(1);
        Some(data)
    }

    pub fn publish(&self, data: ProgressData) {
        if let Ok(mut live) = self.live.lock() {
            *live = Some(data);
        }
    }

    pub fn request_stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// The flag the video tools of `czkawka_core` poll, so Stop also ends a running transcode.
    pub fn stop_flag(&self) -> &Arc<AtomicBool> {
        &self.stop
    }

    /// Called at the start of each item: false when Stop was pressed, the item must be left alone.
    pub fn begin(&self) -> bool {
        if self.stopped() {
            return false;
        }
        self.started.fetch_add(1, Ordering::Relaxed);
        true
    }

    /// The item being processed (1 based) and how many there are.
    pub fn progress(&self) -> (usize, usize) {
        (self.started.load(Ordering::Relaxed), self.total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn begin_counts_items_until_stop() {
        let run = ActionRun::new(3);
        assert!(run.begin());
        assert!(run.begin());
        assert_eq!(run.progress(), (2, 3));
        run.request_stop();
        assert!(!run.begin());
        assert_eq!(run.progress(), (2, 3));
    }

    #[test]
    fn the_data_counts_the_finished_items_of_the_stage() {
        let run = ActionRun::with_stage(3, ToolStage::DeletingFiles);
        assert_eq!(run.data().map(|data| data.entries_checked), Some(0));
        run.begin();
        run.begin();
        let data = run.data().unwrap();
        assert_eq!((data.entries_checked, data.entries_to_check), (1, 3));
        assert!(ActionRun::new(3).data().is_none());
    }
}
