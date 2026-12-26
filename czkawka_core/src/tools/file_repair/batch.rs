use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use crossbeam_channel::Sender;
use rayon::{ThreadPool, prelude::*};

use crate::{
    common::{
        progress_data::{ProgressData, ToolStage},
        progress_stop_handler::prepare_thread_handler_common,
    },
    tools::file_repair::{
        AssessParameters, FixOutcome, FixParameters, Repairability, assess_file, cancel_scope, fix_file,
    },
};

/// Repairs hold whole files in memory and spawn ffmpeg, so only a couple may run at once.
const MAX_PARALLEL_REPAIRS: usize = 2;
/// Decoders and rebuilds of corrupt files use far more stack than the 2 MiB a rayon worker gets by default (a real
/// scan overflowed it); only a couple of workers exist and the stack is reserved lazily, so a big one is cheap.
const REPAIR_THREAD_STACK: usize = 64 * 1024 * 1024;

fn repair_pool() -> Result<ThreadPool, String> {
    rayon::ThreadPoolBuilder::new()
        .num_threads(MAX_PARALLEL_REPAIRS)
        .stack_size(REPAIR_THREAD_STACK)
        .build()
        .map_err(|error| format!("cannot start repair threads: {error}"))
}

/// Fixes every file, in input order. Files not reached before `stop` was set come back as `Cancelled`.
pub fn fix_files(
    files: &[(PathBuf, u64)],
    params: &FixParameters,
    stop: &Arc<AtomicBool>,
    progress_sender: Option<&Sender<ProgressData>>,
) -> Vec<(PathBuf, FixOutcome)> {
    let _cancel = cancel_scope(stop, params.time_budget);
    let progress = prepare_thread_handler_common(
        progress_sender,
        ToolStage::RepairingFiles,
        files.len(),
        files.iter().map(|(_, size)| size).sum(),
    );
    let fix_all = |pool: &ThreadPool| {
        pool.install(|| {
            files
                .par_iter()
                .map(|(path, size)| {
                    let outcome = fix_file(path, params, stop);
                    progress.increase_items(1);
                    progress.increase_size(*size);
                    (path.clone(), outcome)
                })
                .collect()
        })
    };
    let results = match repair_pool() {
        Ok(pool) => fix_all(&pool),
        Err(error) => files
            .iter()
            .map(|(path, _)| (path.clone(), FixOutcome::Failed(error.clone())))
            .collect(),
    };
    progress.join_thread();
    results
}

/// Assesses every file, in input order; `None` when `stop` interrupted the run.
pub fn assess_files(
    files: &[(PathBuf, u64)],
    params: &AssessParameters,
    stop: &Arc<AtomicBool>,
    progress_sender: Option<&Sender<ProgressData>>,
) -> Vec<Option<Repairability>> {
    let _cancel = cancel_scope(stop, params.time_budget);
    let progress = prepare_thread_handler_common(
        progress_sender,
        ToolStage::BrokenFilesAssessingRepair,
        files.len(),
        files.iter().map(|(_, size)| size).sum(),
    );
    let Ok(pool) = repair_pool() else {
        progress.join_thread();
        return vec![None; files.len()];
    };
    let results: Vec<Option<Repairability>> = pool.install(|| {
        files
            .par_iter()
            .map(|(path, size)| {
                if stop.load(Ordering::Relaxed) {
                    return None;
                }
                let result = assess_file(path, *size, params, stop);
                progress.increase_items(1);
                progress.increase_size(*size);
                result
            })
            .collect()
    });
    progress.join_thread();
    results
}

#[cfg(test)]
mod tests {
    use super::repair_pool;

    #[test]
    fn repair_workers_have_room_for_a_deep_stack() {
        const FRAME: usize = 1024 * 1024;
        const DEPTH: usize = 8;
        #[expect(clippy::large_stack_arrays, reason = "the point of the test is a big stack frame")]
        fn deep(level: usize) -> usize {
            let buffer = std::hint::black_box([level as u8; FRAME]);
            let below = if level == 0 { 0 } else { deep(level - 1) };
            below + usize::from(buffer[FRAME / 2])
        }
        let pool = repair_pool().expect("pool");
        assert_eq!(pool.install(|| deep(DEPTH)), (1..=DEPTH).sum::<usize>());
    }
}
