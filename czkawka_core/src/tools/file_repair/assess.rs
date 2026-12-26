use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use crate::{
    file_fixer::{
        Budget, RepairAction, RepairOptions, cancel::CancelScope, format::detect_by_extension, io::SourceFile,
        output::strategy_was_passthrough, repair_data,
    },
    helpers::long_operation_watcher::run_with_long_operation_warnings,
    tools::file_repair::{AssessParameters, ProfileStore, RepairPreset, Repairability},
};

pub fn is_repair_supported(path: &Path) -> bool {
    detect_by_extension(path).is_some()
}

/// Makes `stop` abort running repairs, including their child processes, until the guard is dropped.
/// A child process (ffmpeg) of the repairs is killed after `child_timeout` too, so a file cannot outlive its time budget.
pub fn cancel_scope(stop: &Arc<AtomicBool>, child_timeout: Duration) -> impl Drop + use<> {
    CancelScope::install(Arc::clone(stop), child_timeout)
}

/// Tries the presets from the safest up and reports the first that improves on the file.
///
/// Returns `None` when `stop` was set, because a result computed against killed child processes is meaningless.
pub fn assess_file(path: &Path, size: u64, params: &AssessParameters, stop: &Arc<AtomicBool>) -> Option<Repairability> {
    run_with_long_operation_warnings("repair_assessment", &path.to_string_lossy(), || {
        assess_file_inner(path, size, params, stop)
    })
}

fn assess_file_inner(
    path: &Path,
    size: u64,
    params: &AssessParameters,
    stop: &Arc<AtomicBool>,
) -> Option<Repairability> {
    log::debug!("assessing the repair of {}", path.display());
    if !is_repair_supported(path) {
        return Some(Repairability::NotRepairable);
    }
    if params.max_file_size > 0 && size > params.max_file_size {
        return Some(Repairability::TooLarge);
    }

    ProfileStore::ensure_loaded();
    let source = match SourceFile::open(path) {
        Ok(source) => source,
        Err(error) => {
            log::debug!("cannot assess {}: {error}", path.display());
            return Some(Repairability::NotRepairable);
        }
    };

    let deadline = Instant::now() + params.time_budget;
    let mut timed_out = false;
    for preset in RepairPreset::ALL {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            timed_out = true;
            break;
        }
        let options = RepairOptions {
            mode: preset.into(),
            budget: Budget {
                deadline: Some(remaining),
                ..Budget::default()
            },
            ..RepairOptions::default()
        };
        let result = repair_data(path, source.data(), &options);
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        if let Some(winner) = result.winner.as_ref().filter(|_| !strategy_was_passthrough(&result)) {
            return Some(Repairability::Repairable(
                preset,
                RepairAction::from_strategy(&winner.strategy),
            ));
        }
        timed_out |= result.report.budget_exhausted;
    }
    Some(if timed_out {
        Repairability::TimedOut
    } else {
        Repairability::NotRepairable
    })
}
