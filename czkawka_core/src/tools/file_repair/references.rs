use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Once,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use crossbeam_channel::Sender;
use humansize::{BINARY, format_size};
use rayon::prelude::*;

use crate::{
    common::{
        config_cache_path::get_config_cache_path,
        progress_data::{ProgressData, ToolStage},
        progress_stop_handler::prepare_thread_handler_common,
    },
    file_fixer::formats::{
        mp4_profile::{self, harvest_file},
        mp4_profile_store,
    },
};

/// Camera profiles remembered between runs, kept next to the other caches.
pub struct ProfileStore;

impl ProfileStore {
    pub fn path() -> Option<PathBuf> {
        get_config_cache_path().map(|paths| paths.cache_folder.join("video_profiles.json"))
    }

    /// Loads the remembered profiles into memory once per process; returns how many are known.
    pub fn ensure_loaded() -> usize {
        static LOADED: Once = Once::new();
        LOADED.call_once(|| {
            if let Some(path) = Self::path() {
                mp4_profile_store::load(&path);
            }
        });
        mp4_profile::learned().len()
    }

    /// How many profiles the store on disk holds, which is what a repair will use.
    pub fn stored_count() -> usize {
        Self::path().map_or(0, |path| mp4_profile_store::read(&path).profiles.len())
    }

    pub fn clear() -> Result<(), String> {
        let path = Self::path().ok_or_else(|| "cache folder is not available".to_string())?;
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("cannot remove {}: {error}", path.display())),
        }
        mp4_profile::forget_all();
        Ok(())
    }
}

/// A video found while listing, with the size read from the directory entry so it is not asked for twice.
struct Candidate {
    path: PathBuf,
    size: u64,
}

/// What a search of the folders left in the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollectedReferences {
    pub stored: usize,
    pub dropped: usize,
}

/// Learns decoder settings from the healthy videos under `directories` and saves them.
///
/// Two steps: a quick listing of the files with a video extension, then reading the camera settings of each of them.
/// `max_profiles` limits the store (0 for no limit). Returns what the store holds, or `None` when stopped before anything was saved.
pub fn collect_references(
    directories: &[PathBuf],
    max_profiles: usize,
    stop: &Arc<AtomicBool>,
    progress_sender: Option<&Sender<ProgressData>>,
) -> Result<Option<CollectedReferences>, String> {
    let store_path = ProfileStore::path().ok_or_else(|| "cache folder is not available".to_string())?;
    let started = Instant::now();
    ProfileStore::ensure_loaded();
    let known = ProfileStore::stored_count();
    log::info!(
        "Find references: {} folders, {known} profiles already remembered in {}",
        directories.len(),
        store_path.display()
    );

    let files = list_video_files(directories, stop, progress_sender);
    let total_size: u64 = files.iter().map(|file| file.size).sum();
    log::info!(
        "Find references: found {} videos ({}) in {:.2?}",
        files.len(),
        format_size(total_size, BINARY),
        started.elapsed()
    );
    if stop.load(Ordering::Relaxed) {
        log::info!("Find references: stopped while listing, nothing saved");
        return Ok(None);
    }

    let reading_started = Instant::now();
    let progress = prepare_thread_handler_common(
        progress_sender,
        ToolStage::CollectingVideoReferences,
        files.len(),
        total_size,
    );
    let harvested: Vec<_> = files
        .par_iter()
        .take_any_while(|_| !stop.load(Ordering::Relaxed))
        .flat_map_iter(|file| {
            let profiles = harvest_file(&file.path);
            log::debug!(
                "Find references: {} gave {} profiles",
                file.path.display(),
                profiles.len()
            );
            progress.increase_items(1);
            progress.increase_size(file.size);
            profiles
        })
        .collect();
    progress.join_thread();
    if stop.load(Ordering::Relaxed) {
        log::info!("Find references: stopped while reading, nothing saved");
        return Ok(None);
    }
    log::info!(
        "Find references: read {} videos in {:.2?}, {} profiles before merging",
        files.len(),
        reading_started.elapsed(),
        harvested.len()
    );

    mp4_profile::learn(harvested);
    let stored = mp4_profile_store::save_limited(&store_path, max_profiles)
        .map_err(|error| format!("cannot save {}: {error}", store_path.display()))?;
    // What was dropped over the limit must not stay in memory, or a repair in this process would use more than the store keeps.
    mp4_profile::forget_all();
    mp4_profile_store::load(&store_path);
    log::info!(
        "Find references: {} profiles saved to {} ({} over the limit of {max_profiles} dropped) in {:.2?}",
        stored.count,
        store_path.display(),
        stored.dropped,
        started.elapsed()
    );
    Ok(Some(CollectedReferences {
        stored: stored.count,
        dropped: stored.dropped,
    }))
}

const LISTING_REPORT_INTERVAL: Duration = Duration::from_millis(150);

/// Lists the files with a video extension only; `entries_checked` is the number of files looked at and
/// `entries_to_check` the number of videos found among them so far.
fn list_video_files(
    directories: &[PathBuf],
    stop: &AtomicBool,
    progress_sender: Option<&Sender<ProgressData>>,
) -> Vec<Candidate> {
    let report = |scanned: usize, found: usize| {
        if let Some(sender) = progress_sender {
            let mut data = ProgressData::new(ToolStage::ListingVideoReferences, 0, 0);
            data.entries_checked = scanned;
            data.entries_to_check = found;
            let _ = sender.send(data);
        }
    };
    let mut last_report = Instant::now();
    report(0, 0);
    let mut scanned = 0;
    let mut pending: Vec<PathBuf> = directories.to_vec();
    let mut files = Vec::new();
    while let Some(directory) = pending.pop() {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let entries = match std::fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) => {
                log::warn!(
                    "Find references: cannot read the folder {}: {error}",
                    directory.display()
                );
                continue;
            }
        };
        for entry in entries.flatten() {
            if last_report.elapsed() >= LISTING_REPORT_INTERVAL {
                report(scanned, files.len());
                last_report = Instant::now();
            }
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            scanned += 1;
            if file_type.is_dir() {
                pending.push(path);
            } else if file_type.is_file() && is_profile_source(&path) {
                let size = entry.metadata().map_or(0, |meta| meta.len());
                files.push(Candidate { path, size });
            }
        }
    }
    report(scanned, files.len());
    files
}

const PROFILE_SOURCE_EXTENSIONS: [&str; 5] = ["mp4", "m4v", "mov", "3gp", "3g2"];

/// Only the video extensions: the audio and picture containers detected as MP4 carry no camera settings.
fn is_profile_source(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            PROFILE_SOURCE_EXTENSIONS
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}
