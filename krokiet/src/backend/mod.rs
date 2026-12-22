//! The real source of data: scans by `czkawka_core` turned into the rows of the result lists.

pub mod action_run;
pub mod cells;
mod disk;
pub mod files;
mod groups;
mod media;
mod request;
mod search;
mod simple;

use std::{
    path::PathBuf,
    sync::{
        Arc, Once, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

use czkawka_core::{
    common::{
        config_cache_path::{print_infos_and_warnings, set_config_cache_path},
        format_time,
        progress_data::ProgressData,
        threads::set_number_of_threads,
        traits::PrintResults,
    },
    helpers::messages::MessageLimit,
};
pub use request::ScanRequest;

static FIXED_ELAPSED: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Makes every scan report this duration, so screenshots of one backend do not differ between runs.
pub fn fix_scan_time(text: &str) {
    drop(FIXED_ELAPSED.set(text.to_owned()));
}

use crate::{
    data::{Row, Tool},
    scan::Stage,
};

/// The table of File Search, shared between the worker, the application and the filter; a delete marks entries removed
/// under the write lock, every other user only reads.
#[derive(Clone, Debug)]
pub struct SharedTable(
    Arc<std::sync::RwLock<crate::reaper::Reaped<czkawka_core::tools::file_search::entry::EntryTable>>>,
);

impl SharedTable {
    pub fn new(table: czkawka_core::tools::file_search::entry::EntryTable) -> Self {
        Self(Arc::new(std::sync::RwLock::new(crate::reaper::Reaped::new(table))))
    }

    pub fn read(
        &self,
    ) -> std::sync::RwLockReadGuard<'_, crate::reaper::Reaped<czkawka_core::tools::file_search::entry::EntryTable>>
    {
        self.0.read().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Marks the entries (and everything below them) as removed.
    pub fn remove(&self, indices: &[u32]) {
        let mut guard = self.0.write().unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.remove(indices);
    }
}

impl PartialEq for SharedTable {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for SharedTable {}

/// The measured tree of Disk Usage, shared like the table of File Search.
#[derive(Clone, Debug)]
pub struct SharedTree(pub Arc<crate::disk_tree::Node>);

impl PartialEq for SharedTree {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for SharedTree {}

/// Writes the results of a finished scan in the files of `czkawka_core` (txt and two json), as Krokiet's Save does: it
/// keeps the tool until the next scan.
#[derive(Clone)]
pub struct Saver(Arc<dyn Fn(&str) -> std::io::Result<()> + Send + Sync>);

impl Saver {
    pub fn new<T: PrintResults + Send + 'static>(tool: T, kind: crate::data::Tool) -> Self {
        let tool = std::sync::Mutex::new(tool);
        let name = results_name(kind);
        Self(Arc::new(move |folder| {
            let tool = tool.lock().map_err(|error| std::io::Error::other(error.to_string()))?;
            tool.save_all_in_one(folder, name)
        }))
    }

    pub fn save(&self, folder: &str) -> std::io::Result<()> {
        (self.0)(folder)
    }
}

impl std::fmt::Debug for Saver {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Saver")
    }
}

impl PartialEq for Saver {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Saver {}

/// The base name of the saved files of a tool, the same as Krokiet's.
fn results_name(tool: crate::data::Tool) -> &'static str {
    use crate::data::Tool;
    match tool {
        Tool::DuplicateFiles => "results_duplicates",
        Tool::EmptyFolders => "results_empty_directories",
        Tool::EmptyFiles => "results_empty_files",
        Tool::TemporaryFiles => "results_temporary_files",
        Tool::BigFiles => "results_big_files",
        Tool::SimilarImages => "results_similar_images",
        Tool::SimilarVideos => "results_similar_videos",
        Tool::MusicDuplicates => "results_same_music",
        Tool::InvalidSymlinks => "results_invalid_symlinks",
        Tool::BrokenFiles => "results_broken_files",
        Tool::BadExtensions => "results_bad_extensions",
        Tool::BadNames => "results_bad_names",
        Tool::ExifRemover => "results_exif_remover",
        Tool::VideoOptimizer => "results_video_optimizer",
        Tool::DiskUsage => "results_disk_usage",
        Tool::FileSearch => "results_file_search",
    }
}

/// What a finished scan hands to the application.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanOutput {
    /// Only File Search has one: the rows are made from it by the filter.
    pub table: Option<SharedTable>,
    /// Only Disk Usage has one.
    pub tree: Option<SharedTree>,
    pub saver: Option<Saver>,
    pub rows: Vec<Row>,
    pub summary: String,
    pub messages: Vec<String>,
    pub stopped: bool,
    /// The scan could not run; the summary is the critical message.
    pub failed: bool,
}

impl ScanOutput {
    fn failed(message: impl Into<String>) -> Self {
        let message = message.into();
        Self {
            rows: Vec::new(),
            summary: message.clone(),
            messages: vec![message],
            stopped: false,
            failed: true,
            table: None,
            tree: None,
            saver: None,
        }
    }
}

/// How `czkawka_core` reports progress while a worker thread runs.
pub struct Context<'a> {
    pub request: &'a ScanRequest,
    pub stop: &'a Arc<AtomicBool>,
    pub progress: crossbeam_channel::Sender<ProgressData>,
    pub started: Instant,
    /// How long `czkawka_core` searched, which is the time Krokiet reports (the rows are made after it).
    searched: std::cell::Cell<Option<std::time::Duration>>,
}

impl Context<'_> {
    pub fn elapsed(&self) -> String {
        FIXED_ELAPSED
            .get()
            .cloned()
            .unwrap_or_else(|| format_time(self.searched.get().unwrap_or_else(|| self.started.elapsed())))
    }

    /// Runs the search of `tool` and remembers how long it took.
    pub fn search<T: czkawka_core::common::traits::Search>(&self, tool: &mut T) {
        let started = Instant::now();
        tool.search(self.stop, Some(&self.progress));
        self.searched.set(Some(started.elapsed()));
    }

    /// The summary line of a finished scan (only File Search and Disk Usage warn that a stopped scan is incomplete, as
    /// in Krokiet): Krokiet's message `key` in the chosen language, `english` otherwise.
    pub fn found(
        &self,
        key: &str,
        counts: (usize, Option<usize>),
        size: Option<String>,
        english: String,
        stopped: bool,
    ) -> String {
        let mut args = vec![("items_found", counts.0.to_string()), ("time", self.elapsed())];
        args.extend(counts.1.map(|groups| ("groups", groups.to_string())));
        args.extend(size.map(|size| ("size", size)));
        let found = crate::widgets::i18n::fl(key, &args, english);
        if stopped && matches!(self.request.tool, Tool::FileSearch | Tool::DiskUsage) {
            crate::widgets::i18n::fl(
                "rust_scan_stopped_incomplete",
                &[("summary", found.clone())],
                format!("Scan was stopped, {found}"),
            )
        } else {
            found
        }
    }
}

/// The key of Krokiet's message of the summary of a tool that lists a flat result.
fn flat_key(tool: crate::data::Tool) -> &'static str {
    use crate::data::Tool;
    match tool {
        Tool::EmptyFolders => "rust_found_empty_folders",
        Tool::EmptyFiles => "rust_found_empty_files",
        Tool::TemporaryFiles => "rust_found_temporary_files",
        Tool::BigFiles => "rust_found_big_files",
        Tool::InvalidSymlinks => "rust_found_invalid_symlinks",
        Tool::BrokenFiles => "rust_found_broken_files",
        Tool::BadExtensions => "rust_found_bad_extensions",
        Tool::BadNames => "rust_found_bad_names",
        Tool::ExifRemover => "rust_found_exif_files",
        Tool::VideoOptimizer => "rust_found_video_optimizer",
        Tool::SimilarImages => "rust_found_similar_images",
        Tool::SimilarVideos => "rust_found_similar_videos",
        Tool::MusicDuplicates => "rust_found_similar_music_files",
        Tool::DuplicateFiles => "rust_found_duplicate_files",
        Tool::DiskUsage => "rust_found_disk_usage",
        Tool::FileSearch => "rust_found_file_search",
    }
}

/// The stage line and the bars for what `czkawka_core` reported, `None` for the stages that only load or save caches.
pub fn stage_of(data: &ProgressData) -> Option<Stage> {
    if data.stage.is_special_non_tool_stage() {
        return None;
    }
    Some(stage_from(data))
}

/// The stage line and the bars of a running action (delete, move, link, rename, optimize, EXIF).
pub fn action_stage_of(data: &ProgressData) -> Stage {
    stage_from(data)
}

fn stage_from(data: &ProgressData) -> Stage {
    let display = data.to_display();
    Stage {
        label: display.label,
        current_percent: display
            .current_progress
            .filter(|value| *value >= 0)
            .map(|value| value as u32),
        current_size_percent: display
            .current_progress_size
            .filter(|value| *value >= 0)
            .map(|value| value as u32),
        all_percent: display.all_progress.max(0) as u32,
        index: u32::from(data.stage.current_stage_idx()),
        count: u32::from(data.stage.max_stage_idx()) + 1,
        indeterminate: data.stage.is_indeterminate(),
    }
}

/// Runs the scan of `request.tool` on a thread with the stack size Krokiet gives its scans (the task thread's is much
/// smaller); `report` gets every stage change.
pub fn scan(request: &ScanRequest, stop: &Arc<AtomicBool>, report: &(dyn Fn(Stage) + Sync)) -> ScanOutput {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(czkawka_core::common::consts::DEFAULT_THREAD_SIZE)
            .spawn_scoped(scope, || scan_on_this_thread(request, stop, report))
            .map_or_else(
                |error| ScanOutput::failed(format!("Cannot start the scan thread: {error}")),
                |handle| {
                    handle
                        .join()
                        .unwrap_or_else(|_| ScanOutput::failed("The scan crashed, see the log of the application"))
                },
            )
    })
}

fn scan_on_this_thread(request: &ScanRequest, stop: &Arc<AtomicBool>, report: &(dyn Fn(Stage) + Sync)) -> ScanOutput {
    init_paths(None);
    init_threads(request.settings.number(crate::options::TextField::Threads).unwrap_or(0));
    if let Some(problem) = request.problem() {
        log::warn!("Cannot start the scan of {}: {problem}", request.tool.name());
        return ScanOutput::failed(problem);
    }
    log::info!(
        "Scan of {} started: {} folders to search ({} of them reference folders), {} excluded folders",
        request.tool.name(),
        request.included.len(),
        request.referenced.len(),
        request.excluded.len()
    );
    let (progress, receiver) = crossbeam_channel::unbounded();
    let context = Context {
        request,
        stop,
        progress,
        started: Instant::now(),
        searched: std::cell::Cell::new(None),
    };
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while let Ok(data) = receiver.recv() {
                if let Some(stage) = stage_of(&data) {
                    report(stage);
                }
            }
        });
        let output = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&context))).unwrap_or_else(|_| {
            // The progress thread of a tool that panicked keeps its sender until told to stop.
            context.stop.store(true, Ordering::Relaxed);
            log::error!("The scan of {} panicked", request.tool.name());
            ScanOutput::failed("The scan crashed, see the log of the application")
        });
        // The forwarder above ends when the last sender is gone.
        let elapsed = context.started.elapsed();
        drop(context);
        let outcome = if output.failed {
            "failed"
        } else if output.stopped {
            "stopped"
        } else {
            "finished"
        };
        log::info!(
            "Scan of {} {outcome} in {elapsed:.2?}: {} (rows {}, messages {})",
            request.tool.name(),
            output.summary,
            output.rows.len(),
            output.messages.len()
        );
        output
    })
}

static PATHS: Once = Once::new();
static THREADS: Once = Once::new();

/// Builds the global thread pool before the first parallel work, because it can be built once and a changed number
/// takes effect after a restart.
pub fn init_threads(number: usize) {
    THREADS.call_once(|| set_number_of_threads(number));
}
static PATHS_REPORT: OnceLock<(Vec<String>, Vec<String>)> = OnceLock::new();
static PATHS_REPORTED: AtomicBool = AtomicBool::new(false);

/// Tells `czkawka_core` where the cache and the configuration live, once: the application's own choice (shared with
/// Krokiet) or, for a test, two directories of its own so that the user's cache stays untouched.
pub fn init_paths(own: Option<(PathBuf, PathBuf)>) {
    PATHS.call_once(|| {
        if let Some((cache, config)) = own {
            // SAFETY: runs once, before czkawka_core reads the variables below, and a test calls it before any scan.
            unsafe {
                std::env::set_var(CACHE_ENV, cache);
                std::env::set_var(CONFIG_ENV, config);
            }
        }
        let result = set_config_cache_path(CACHE_NAME, CONFIG_NAME);
        drop(PATHS_REPORT.set((result.infos, result.warnings)));
    });
    if log::max_level() != log::LevelFilter::Off {
        log_paths_report();
    }
}

/// Logs what choosing the folders found (once), as Krokiet does right after starting its logger.
pub fn log_paths_report() {
    if let Some((infos, warnings)) = PATHS_REPORT.get()
        && !PATHS_REPORTED.swap(true, Ordering::Relaxed)
    {
        print_infos_and_warnings(infos.clone(), warnings.clone());
    }
}

const CACHE_ENV: &str = "CZKAWKA_CACHE_PATH";
const CONFIG_ENV: &str = "CZKAWKA_CONFIG_PATH";

const CACHE_NAME: &str = "Czkawka";
const CONFIG_NAME: &str = "Krokiet";

fn run(context: &Context<'_>) -> ScanOutput {
    match context.request.tool {
        Tool::DuplicateFiles => groups::duplicates(context),
        Tool::SimilarImages => groups::similar_images(context),
        Tool::EmptyFolders => simple::empty_folders(context),
        Tool::EmptyFiles => simple::empty_files(context),
        Tool::BigFiles => simple::big_files(context),
        Tool::TemporaryFiles => simple::temporary_files(context),
        Tool::InvalidSymlinks => simple::invalid_symlinks(context),
        Tool::BadExtensions => simple::bad_extensions(context),
        Tool::BadNames => simple::bad_names(context),
        Tool::BrokenFiles => simple::broken_files(context),
        Tool::SimilarVideos => media::similar_videos(context),
        Tool::MusicDuplicates => media::music(context),
        Tool::ExifRemover => media::exif(context),
        Tool::FileSearch => search::file_search(context),
        Tool::DiskUsage => disk::disk_usage(context),
        Tool::VideoOptimizer => media::video_optimizer(context),
    }
}

/// The messages `czkawka_core` collected, one line each, and the critical one when the scan could not run.
fn messages_of<T: czkawka_core::common::tool_data::CommonData>(tool: &T) -> (Option<String>, Vec<String>) {
    let messages = tool.get_text_messages();
    if let Some(critical) = &messages.critical {
        log::error!("{critical}");
    }
    messages.errors.iter().for_each(|error| log::error!("{error}"));
    messages.warnings.iter().for_each(|warning| log::warn!("{warning}"));
    messages.messages.iter().for_each(|message| log::info!("{message}"));
    let text = messages.create_messages_text(MessageLimit::NoLimit);
    (
        messages.critical.clone(),
        text.lines()
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect(),
    )
}
