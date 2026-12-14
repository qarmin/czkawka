use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, RecvTimeoutError},
    },
    thread,
    time::Duration,
};

use czkawka_core::tools::file_search::{
    filter::{Filter, FilterParams, FilterResult},
    sort::{SortOrder, sort_indices},
};
use log::error;
use slint::Weak;

use crate::{MainWindow, file_search::model::SharedTable};

/// Typing sends a job per key press; only the last one of a burst is worth computing.
const DEBOUNCE: Duration = Duration::from_millis(100);

pub(super) struct Job {
    pub generation: u64,
    pub params: FilterParams,
    pub order: SortOrder,
    pub table: SharedTable,
}

pub(super) enum Outcome {
    Ready(FilterResult),
    InvalidPattern,
}

pub(super) fn spawn(receiver: Receiver<Job>, latest_generation: Arc<AtomicU64>, app: Weak<MainWindow>) {
    let spawned = thread::Builder::new().name("file-search-filter".into()).spawn(move || {
        while let Ok(mut job) = receiver.recv() {
            loop {
                match receiver.recv_timeout(DEBOUNCE) {
                    Ok(newer) => job = newer,
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            if job.generation != latest_generation.load(Ordering::Acquire) {
                continue;
            }
            let generation = job.generation;
            let outcome = run(&job);
            if generation != latest_generation.load(Ordering::Acquire) {
                continue;
            }
            let sent = app.upgrade_in_event_loop(move |app| super::apply_outcome(&app, generation, outcome));
            if let Err(e) = sent {
                error!("Failed to show the file search results: {e}");
            }
        }
    });
    if let Err(e) = spawned {
        error!("Failed to start the file search filter thread: {e}");
    }
}

fn run(job: &Job) -> Outcome {
    let Ok(filter) = Filter::new(&job.params) else {
        return Outcome::InvalidPattern;
    };
    let table = job.table.read().expect("Table lock poisoned");
    let mut result = filter.apply(&table);
    sort_indices(&table, &mut result.indices, job.order);
    Outcome::Ready(result)
}
