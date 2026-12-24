use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::Instant,
};

use czkawka_core::tools::{bad_names::NameIssues, same_music::MusicSimilarity};
use zelazo::{app::Task, i18n::Arg};

#[cfg(target_os = "android")]
use crate::android::{files_access, notifications_enabled};
use crate::{
    Batch, Cedinia, HIDDEN_PATTERNS, MAX_SIZES, MIN_SIZES, Msg, NAME_ALLOWED_PUNCTUATION, NOTIFICATION_TITLE,
    PROGRESS_INTERVAL, Phase, Source, ToolState,
    backend::{self, ScanRequest},
    data::Tool,
    default_root,
    i18n::{ids, tr, tr_with},
    mock,
    removal::{self, Removed},
    split_list, thumb_cache, thumbs,
    wake_lock::ScanWakeLock,
};
#[cfg(not(target_os = "android"))]
use crate::{files_access, notifications_enabled};
impl Cedinia {
    pub(crate) fn query_files_access(&self) -> Option<bool> {
        (self.source == Source::Real).then(files_access).flatten()
    }

    pub(crate) fn query_notifications(&self) -> Option<bool> {
        (self.source == Source::Real).then(notifications_enabled).flatten()
    }

    /// The typed patterns, and the ones that make hidden files go away.
    pub(crate) fn excluded_items(&self) -> Vec<String> {
        let mut items = split_list(&self.prefs.excluded_items);
        if let Some(folder) = thumb_cache::folder() {
            items.push(format!("{}/*", folder.to_string_lossy()));
        }
        if self.prefs.ignore_hidden {
            items.extend(HIDDEN_PATTERNS.map(str::to_owned));
        }
        items
    }

    pub(crate) fn request(&self, tool: Tool) -> ScanRequest {
        let paths = |list: &[String]| list.iter().map(PathBuf::from).collect();
        let included = if self.prefs.included.is_empty() {
            vec![PathBuf::from(default_root())]
        } else {
            paths(&self.prefs.included)
        };
        ScanRequest {
            tool,
            included,
            excluded: paths(&self.prefs.excluded),
            referenced: paths(&self.prefs.referenced),
            use_cache: self.prefs.use_cache,
            recursive: self.prefs.recursive,
            min_size: MIN_SIZES.get(self.prefs.min_size).map_or(0, |size| size.1),
            max_size: MAX_SIZES.get(self.prefs.max_size).map_or(u64::MAX, |size| size.1),
            choices: self.prefs.choices,
            ignore_same_size: self.prefs.ignore_same_size,
            ignore_same_resolution: self.prefs.ignore_same_resolution,
            name_issues: self.name_issues(),
            music_fields: self.music_fields(),
            music_approximate: self.prefs.music_approximate,
            accurate_categories: self.prefs.accurate_categories,
            excluded_items: if self.prefs.ignore_excluded_items && matches!(tool, Tool::DiskUsage | Tool::FileSearch) {
                Vec::new()
            } else {
                self.excluded_items()
            },
            allowed_extensions: split_list(&self.prefs.allowed_extensions),
            excluded_extensions: split_list(&self.prefs.excluded_extensions),
            broken_types: self.prefs.broken.checked(),
            temporary_extensions: split_list(&self.prefs.temporary_extensions.to_ascii_lowercase()),
        }
    }

    pub(crate) fn music_fields(&self) -> MusicSimilarity {
        let prefs = &self.prefs;
        [
            (prefs.music_title, MusicSimilarity::TRACK_TITLE),
            (prefs.music_artist, MusicSimilarity::TRACK_ARTIST),
            (prefs.music_year, MusicSimilarity::YEAR),
            (prefs.music_length, MusicSimilarity::LENGTH),
            (prefs.music_genre, MusicSimilarity::GENRE),
            (prefs.music_bitrate, MusicSimilarity::BITRATE),
        ]
        .into_iter()
        .filter(|(on, _)| *on)
        .fold(MusicSimilarity::NONE, |all, (_, field)| all | field)
    }

    pub(crate) fn name_issues(&self) -> NameIssues {
        let prefs = &self.prefs;
        NameIssues {
            uppercase_extension: prefs.name_uppercase_ext,
            emoji_used: prefs.name_emoji,
            space_at_start_or_end: prefs.name_spaces,
            non_ascii_graphical: prefs.name_non_ascii,
            restricted_charset_allowed: prefs.name_non_ascii.then(|| NAME_ALLOWED_PUNCTUATION.to_vec()),
            remove_duplicated_non_alphanumeric: prefs.name_duplicated,
        }
    }

    /// One scan runs at a time, so a tool cannot start while another one runs.
    pub(crate) fn scan_running(&self) -> bool {
        self.scans
            .values()
            .any(|state| matches!(state.phase, Phase::Scanning(_)))
    }

    pub(crate) fn scanning_state(&self) -> Option<(Tool, &ToolState)> {
        self.scans
            .iter()
            .find(|(_, state)| matches!(state.phase, Phase::Scanning(_)))
            .map(|(tool, state)| (*tool, state))
    }

    pub(crate) fn scan_stopping(&self) -> bool {
        self.scans
            .values()
            .any(|state| state.stopping && matches!(state.phase, Phase::Scanning(_)))
    }

    pub(crate) fn start_scan(&mut self, tool: Tool) -> Task<Msg> {
        if self.scan_running() {
            log::warn!("scan of {tool:?} not started: another scan is running");
            return Task::none();
        }
        if self.files_access == Some(false) {
            log::warn!("scan of {tool:?} not started: no file access");
            let state = self.scans.entry(tool).or_default();
            state.summary = tr(ids::SCAN_NOT_STARTED);
            self.status_tool = Some(tool);
            return Task::none();
        }
        self.scan_counter += 1;
        let id = self.scan_counter;
        self.status_tool = Some(tool);
        let state = self.scans.entry(tool).or_default();
        crate::state::discard_rows(std::mem::take(&mut state.rows));
        *state = ToolState {
            phase: Phase::Scanning(id),
            ..ToolState::default()
        };
        let stop = Arc::clone(&state.stop);
        if self.source == Source::Mock {
            let count = self.mock_results;
            return Task::run(move || Msg::Finished(tool, id, Box::new(mock::scan(tool, count))));
        }
        let request = self.request(tool);
        Task::stream(move |sender| {
            let _wake_lock = ScanWakeLock::acquire();
            let started = Instant::now();
            let last = AtomicU64::new(0);
            let output = backend::scan(&request, &stop, &|stage| {
                let now = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
                let interval = u64::try_from(PROGRESS_INTERVAL.as_millis()).unwrap_or(0);
                if now.saturating_sub(last.load(Ordering::Relaxed)) >= interval {
                    last.store(now, Ordering::Relaxed);
                    sender.send(Msg::Progress(tool, id, stage));
                }
            });
            Msg::Finished(tool, id, Box::new(output))
        })
    }

    /// Makes the thumbnails of the image rows in view that have none yet, one message each; what is in view is
    /// what the list reported last.
    pub(crate) fn load_visible(&mut self, tool: Tool, rows: Vec<usize>) -> Task<Msg> {
        let (source, cover) = (self.source, self.prefs.gallery_cover);
        if !tool.compares_resolutions() {
            return Task::none();
        }
        let Some(state) = self.scans.get_mut(&tool) else {
            return Task::none();
        };
        let paths: Vec<String> = thumbs::wanted(&state.rows, rows.iter().copied())
            .into_iter()
            .filter(|path| state.thumbs_requested.insert(path.clone()))
            .collect();
        state.visible_rows = rows;
        if paths.is_empty() {
            return Task::none();
        }
        log::info!("thumbnails: {} for {tool:?}", paths.len());
        Task::stream(move |sender| {
            let next = AtomicUsize::new(0);
            std::thread::scope(|scope| {
                for _ in 0..thumbs::WORKERS {
                    scope.spawn(|| {
                        while let Some(path) = paths.get(next.fetch_add(1, Ordering::Relaxed)) {
                            if let Some(thumbnail) = thumbs::make(source, path, cover) {
                                sender.send(Msg::Thumbnail(tool, path.clone(), thumbnail));
                            }
                        }
                    });
                }
            });
            Msg::ThumbnailsDone
        })
    }

    /// Throws the thumbnails away and makes them again, for the rows in view, in the shape the setting asks for.
    pub(crate) fn remake_thumbnails(&mut self, previous_cover: bool) -> Task<Msg> {
        let tools: Vec<Tool> = self.scans.keys().copied().collect();
        let mut tasks = Vec::new();
        for tool in tools {
            let Some(state) = self.scans.get_mut(&tool) else {
                continue;
            };
            state.clear_thumbnails(previous_cover);
            let rows = state.visible_rows.clone();
            tasks.push(self.load_visible(tool, rows));
        }
        Task::batch(tasks)
    }

    /// Makes the preview of the picture of a row that was opened, once.
    pub(crate) fn make_preview(&self, tool: Tool, index: usize) -> Task<Msg> {
        let Some(path) = self
            .scan_state(tool)
            .and_then(|state| state.rows.get(index))
            .map(|row| row.path.clone())
            .filter(|path| thumbs::is_image(path) && !self.previews.contains_key(path))
        else {
            return Task::none();
        };
        let source = self.source;
        Task::run(move || {
            let preview = thumbs::make_preview(source, &path);
            Msg::Preview(path, preview)
        })
    }

    /// The notification of a finished real scan, unless the settings keep it quiet while the app is in front.
    pub(crate) fn finished_notice(&self, found: usize) -> Task<Msg> {
        let quiet =
            !self.prefs.notify || self.source == Source::Mock || (self.prefs.notify_only_background && self.focused);
        if quiet {
            return Task::none();
        }
        let body = tr_with(
            ids::SCAN_COMPLETED_NOTIFICATION,
            &[("file_count", Arg::Number(found as f64))],
        );
        Task::notify(NOTIFICATION_TITLE, body)
    }

    pub(crate) fn fix_checked(&mut self, tool: Tool) -> Task<Msg> {
        let (Some(kind), Some(state)) = (tool.fix(), self.scans.get(&tool)) else {
            return Task::none();
        };
        let rows: Vec<_> = state
            .rows
            .iter()
            .filter(|row| state.checked.contains(&row.path))
            .cloned()
            .collect();
        let source = self.source;
        self.run_batch(rows.len(), move |stop, progress| {
            let result = match source {
                Source::Real => removal::fix(kind, &rows, stop, progress),
                Source::Mock => Removed {
                    done: rows.into_iter().map(|row| row.path).collect(),
                    errors: Vec::new(),
                },
            };
            Msg::Fixed(tool, result)
        })
    }

    pub(crate) fn remove_checked(&mut self, tool: Tool) -> Task<Msg> {
        let paths: Vec<String> = self.scans.get(&tool).map_or_else(Vec::new, |state| {
            state.removal_summary().map_or_else(
                || state.visible_checked().map(|row| row.path.clone()).collect(),
                |summary| summary.top_level,
            )
        });
        let source = self.source;
        self.run_batch(paths.len(), move |stop, progress| {
            let result = match source {
                Source::Real => removal::remove(&paths, stop, progress),
                Source::Mock => Removed {
                    done: paths,
                    errors: Vec::new(),
                },
            };
            Msg::Removed(tool, result)
        })
    }

    pub(crate) fn remove_disk_entry(&mut self, path: String, name: String) -> Task<Msg> {
        let source = self.source;
        self.run_batch(1, move |stop, progress| {
            let paths = vec![path];
            let result = match source {
                Source::Real => removal::remove(&paths, stop, progress),
                Source::Mock => Removed {
                    done: paths,
                    errors: Vec::new(),
                },
            };
            Msg::DiskRemoved(name, result)
        })
    }

    /// Runs `work` on a worker while the modal progress dialog counts the items; the dialog closes with the final message.
    fn run_batch(
        &mut self,
        total: usize,
        work: impl FnOnce(&AtomicBool, removal::Progress) -> Msg + Send + 'static,
    ) -> Task<Msg> {
        let stop = Arc::new(AtomicBool::new(false));
        self.batch = Some(Batch {
            done: 0,
            total,
            stop: Arc::clone(&stop),
        });
        Task::stream(move |sender| work(&stop, &|done, total| sender.send(Msg::BatchProgress(done, total))))
    }
}

/// What was done to the checked files, for the line of the summary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Deleted,
    Renamed,
    CleanedExif,
}

impl Outcome {
    pub const fn of_fix(tool: Tool) -> Self {
        match tool {
            Tool::ExifRemover => Self::CleanedExif,
            _ => Self::Renamed,
        }
    }

    /// The words before the count, after it, and after the count of failures.
    fn words(self) -> (String, String, String) {
        let (prefix, suffix, errors) = match self {
            Self::Deleted => (
                ids::DELETED_ITEMS_PREFIX,
                ids::DELETED_ITEMS_SUFFIX,
                ids::DELETED_ERRORS_SUFFIX,
            ),
            Self::Renamed => (
                ids::RENAMED_PREFIX,
                ids::RENAMED_FILES_SUFFIX,
                ids::RENAMED_ERRORS_SUFFIX,
            ),
            Self::CleanedExif => (
                ids::CLEANED_EXIF_PREFIX,
                ids::CLEANED_EXIF_SUFFIX,
                ids::CLEANED_EXIF_ERRORS_SUFFIX,
            ),
        };
        (tr(prefix), tr(suffix), tr(errors))
    }
}

/// The line after deleting in file search, with the ids of that screen.
pub fn search_deleted_text(result: &Removed) -> String {
    match result.errors.first() {
        Some(error) => tr_with(
            ids::FILE_SEARCH_DELETE_FAILED,
            &[
                ("count", Arg::Number(result.errors.len() as f64)),
                ("error", Arg::from(error.as_str())),
            ],
        ),
        None => tr_with(
            ids::FILE_SEARCH_DELETED,
            &[("count", Arg::Number(result.done.len() as f64))],
        ),
    }
}

/// "Deleted 3 items", with the count of failures when there were some; the failures dialog has the details.
pub fn outcome_text(outcome: Outcome, result: &Removed) -> String {
    let (prefix, suffix, errors) = outcome.words();
    let done = format!("{prefix} {} {suffix}", result.done.len());
    if result.errors.is_empty() {
        done
    } else {
        format!("{done}, {} {errors}", result.errors.len())
    }
}

/// "Deleted "name"" or "Could not delete "name": error", as Cedinia words the result of a disk usage delete.
pub fn disk_deleted_text(name: &str, result: &Removed) -> String {
    match result.errors.first() {
        Some(error) => tr_with(
            ids::DISK_USAGE_DELETE_FAILED,
            &[("name", name.into()), ("error", error.as_str().into())],
        ),
        None => tr_with(ids::DISK_USAGE_DELETED, &[("name", name.into())]),
    }
}

#[cfg(test)]
mod tests {
    use zelazo::app::App;

    use super::*;
    #[test]

    fn an_empty_directory_list_scans_the_default_root() {
        let mut app = Cedinia::real();
        app.prefs.included.clear();
        assert_eq!(
            app.request(Tool::EmptyFiles).included,
            vec![PathBuf::from(default_root())]
        );
    }

    #[test]
    fn a_scan_without_storage_access_does_not_start() {
        let mut app = Cedinia::real();
        app.files_access = Some(false);
        let _ = app.start_scan(Tool::EmptyFiles);
        let state = app.scans.get(&Tool::EmptyFiles).expect("state");
        assert_eq!(state.phase, Phase::Idle);
        assert_eq!(state.summary, tr(ids::SCAN_NOT_STARTED));
    }

    #[test]
    fn only_one_scan_runs_at_a_time() {
        let mut app = Cedinia::mock();
        let _ = app.start_scan(Tool::EmptyFiles);
        assert!(app.scan_running());
        let _ = app.start_scan(Tool::EmptyFolders);
        assert!(!app.scans.contains_key(&Tool::EmptyFolders));
        assert!(!app.scan_stopping());
        let _ = app.update(Msg::StopScan(Tool::EmptyFiles));
        assert!(app.scan_stopping());
    }

    #[test]
    fn file_search_delete_text_counts_items_and_failures() {
        let done = Removed {
            done: vec!["a".into(), "b".into()],
            errors: Vec::new(),
        };
        assert!(search_deleted_text(&done).contains('2'));
        let failed = Removed {
            done: Vec::new(),
            errors: vec!["denied".into()],
        };
        assert!(search_deleted_text(&failed).contains("denied"));
    }
}
