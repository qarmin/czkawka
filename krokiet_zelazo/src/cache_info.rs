use std::path::{Path, PathBuf};

use czkawka_core::common::{
    cache::{CacheCleaningStatistics, clean_all_cache_files},
    config_cache_path::get_config_cache_path,
    video_utils::VIDEO_THUMBNAILS_SUBFOLDER,
};
use humansize::{BINARY, format_size};
use krokiet_zelazo_widgets::i18n::fl;

const CACHE_EXTENSIONS: &[&str] = &["bin", "json"];
const LOG_EXTENSIONS: &[&str] = &["log"];
const THUMBNAIL_EXTENSIONS: &[&str] = &["jpg"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub bytes: u64,
    pub files: u64,
}

/// What the Cache page of the settings lists, read from the real folders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheInfo {
    pub cache: Usage,
    pub thumbnails: Usage,
    pub logs: Usage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Folder {
    Config,
    Cache,
}

pub fn folder(which: Folder) -> Option<PathBuf> {
    crate::backend::init_paths(None);
    get_config_cache_path().map(|paths| match which {
        Folder::Config => paths.config_folder,
        Folder::Cache => paths.cache_folder,
    })
}

fn usage(path: &Path, extensions: &[&str]) -> Usage {
    let Ok(entries) = std::fs::read_dir(path) else {
        return Usage::default();
    };
    entries
        .flatten()
        .filter(|entry| {
            let matches = entry
                .path()
                .extension()
                .is_some_and(|extension| extensions.iter().any(|wanted| extension.eq_ignore_ascii_case(wanted)));
            matches && entry.path().is_file()
        })
        .filter_map(|entry| entry.metadata().ok())
        .fold(Usage::default(), |total, metadata| Usage {
            bytes: total.bytes + metadata.len(),
            files: total.files + 1,
        })
}

impl CacheInfo {
    pub fn read() -> Self {
        let Some(cache) = folder(Folder::Cache) else {
            return Self::default();
        };
        Self {
            cache: usage(&cache, CACHE_EXTENSIONS),
            thumbnails: usage(&cache.join(VIDEO_THUMBNAILS_SUBFOLDER), THUMBNAIL_EXTENSIONS),
            logs: usage(&cache, LOG_EXTENSIONS),
        }
    }

    /// The three lines of the Cache page with Krokiet's messages.
    pub fn lines(&self) -> [String; 3] {
        [
            line("settings_cache_number_size_text", "Cache files size", self.cache),
            line(
                "settings_video_thumbnails_number_size_text",
                "Video thumbnails size",
                self.thumbnails,
            ),
            line("settings_log_number_size_text", "Log files size", self.logs),
        ]
    }
}

fn line(key: &str, label: &str, usage: Usage) -> String {
    let size = format_size(usage.bytes, BINARY);
    let english = format!("{label}: {size}, number of files: {}", usage.files);
    fl(key, &[("size", size), ("number", usage.files.to_string())], english)
}

/// Runs Krokiet's cache cleaning and returns the one summary line the message log gets.
pub fn clean_outdated() -> String {
    crate::backend::init_paths(None);
    let started = std::time::Instant::now();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    summary(clean_all_cache_files(&stop, None), &format!("{:?}", started.elapsed()))
}

fn summary(result: Result<CacheCleaningStatistics, String>, elapsed: &str) -> String {
    let stats = match result {
        Ok(stats) => stats,
        Err(error) => return error,
    };
    let removed = stats.total_entries_removed.to_string();
    let all = stats.total_entries_before.to_string();
    let left = stats.total_entries_left.to_string();
    let freed = format_size(stats.total_size_before.saturating_sub(stats.total_size_after), BINARY);
    let mut parts = vec![
        fl(
            "rust_cache_processed_files",
            &[("files", stats.total_files_found.to_string())],
            format!("Processed {} cache files", stats.total_files_found),
        ),
        fl(
            "rust_cache_entries_stats",
            &[
                ("removed", removed.clone()),
                ("all", all.clone()),
                ("left", left.clone()),
            ],
            format!("Removed {removed} entries out of all {all}, {left} left"),
        ),
        fl(
            "rust_cache_size_reduced",
            &[("size", freed.clone())],
            format!("Reduced cache files size by {freed}"),
        ),
        fl(
            "rust_cache_time_elapsed",
            &[("time", elapsed.to_owned())],
            format!("Time elapsed: {elapsed}"),
        ),
    ];
    parts.extend(stats.errors);
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_with_the_wanted_extensions_are_counted() {
        let dir = std::env::temp_dir().join(format!("kz_cache_info_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.bin"), [0u8; 10]).unwrap();
        std::fs::write(dir.join("b.JSON"), [0u8; 5]).unwrap();
        std::fs::write(dir.join("c.log"), [0u8; 7]).unwrap();
        let found = usage(&dir, CACHE_EXTENSIONS);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found, Usage { bytes: 15, files: 2 });
    }

    #[test]
    fn the_lines_use_binary_units() {
        let info = CacheInfo {
            cache: Usage { bytes: 2048, files: 2 },
            ..CacheInfo::default()
        };
        assert_eq!(info.lines()[0], "Cache files size: 2 KiB, number of files: 2");
    }

    #[test]
    fn the_cleaning_summary_lists_counts_and_errors() {
        let stats = CacheCleaningStatistics {
            total_files_found: 3,
            total_entries_before: 10,
            total_entries_removed: 4,
            total_entries_left: 6,
            total_size_before: 2048,
            total_size_after: 1024,
            errors: vec!["bad file".to_owned()],
            ..CacheCleaningStatistics::default()
        };
        let line = summary(Ok(stats), "1s");
        assert!(line.contains("3 cache files") && line.contains("Removed 4 entries out of all 10, 6 left"));
        assert!(line.contains("1 KiB") && line.ends_with("bad file"));
        assert_eq!(summary(Err("no folder".to_owned()), "1s"), "no folder");
    }
}
