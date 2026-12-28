//! The real scans: `czkawka_core` tools turned into rows, and the removal of the checked ones.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Once,
        atomic::{AtomicBool, Ordering},
    },
};

use czkawka_core::{
    common::{
        config_cache_path::{print_infos_and_warnings, set_config_cache_path},
        model::CheckingMethod,
        path_utils::{path_to_text, text_for_display},
        progress_data::ProgressData,
        tool_data::CommonData,
        traits::{ResultEntry, Search},
    },
    tools::{
        bad_extensions::{BadExtensions, BadExtensionsParameters},
        bad_names::{BadNames, BadNamesParameters, NameIssues},
        big_file::{BigFile, BigFileParameters},
        broken_files::{BrokenFiles, BrokenFilesParameters, CheckedTypes},
        disk_usage::ContentDetection,
        duplicate::{DuplicateEntry, DuplicateFinder, DuplicateFinderParameters},
        empty_files::{EmptyFiles, EmptyFilesParameters},
        empty_folder::EmptyFolder,
        same_music::MusicSimilarity,
        similar_images::{
            ImagesEntry, SimilarImages, SimilarImagesParameters, return_similarity_from_similarity_preset,
        },
        temporary::{Temporary, TemporaryParameters},
    },
};
use humansize::{BINARY, format_size};

use crate::{
    data::{Row, Tool},
    disk::{self, Disk},
    i18n::{self, ids, tr_with},
    media,
    options::Choices,
    search::{self, FileSearchData},
};

const CACHE_NAME: &str = "cedinia";
const CONFIG_NAME: &str = "cedinia";
const CACHE_ENV: &str = "CZKAWKA_CACHE_PATH";
const CONFIG_ENV: &str = "CZKAWKA_CONFIG_PATH";

/// Everything a scan needs, copied out of the application so that a worker thread owns it.
#[derive(Clone, Debug)]
pub struct ScanRequest {
    pub tool: Tool,
    pub included: Vec<PathBuf>,
    pub excluded: Vec<PathBuf>,
    /// Included folders whose files are originals: never listed for deletion.
    pub referenced: Vec<PathBuf>,
    pub use_cache: bool,
    pub recursive: bool,
    pub min_size: u64,
    pub max_size: u64,
    pub choices: Choices,
    pub ignore_same_size: bool,
    pub ignore_same_resolution: bool,
    pub name_issues: NameIssues,
    pub music_fields: MusicSimilarity,
    pub music_approximate: bool,
    /// Disk usage and file search read the header of large files to tell their type.
    pub accurate_categories: bool,
    pub excluded_items: Vec<String>,
    pub allowed_extensions: Vec<String>,
    pub excluded_extensions: Vec<String>,
    pub broken_types: CheckedTypes,
    /// The endings of temporary files; empty keeps the list of the core.
    pub temporary_extensions: Vec<String>,
}

impl ScanRequest {
    pub(crate) const fn content_detection(&self) -> ContentDetection {
        if self.accurate_categories {
            ContentDetection::LargeFiles
        } else {
            ContentDetection::ExtensionOnly
        }
    }

    pub(crate) fn configure<T: CommonData>(&self, tool: &mut T) {
        tool.set_included_paths(self.included.clone());
        tool.set_excluded_paths(self.excluded.clone());
        tool.set_reference_paths(self.referenced.clone());
        tool.set_recursive_search(self.recursive);
        tool.set_use_cache(self.use_cache);
        // `set_minimal_file_size(0)` means 1 byte, so "None" leaves the default (0): empty files stay in
        if self.min_size > 0 {
            tool.set_minimal_file_size(self.min_size);
        }
        tool.set_maximal_file_size(self.max_size);
        tool.set_excluded_items(self.excluded_items.clone());
        tool.set_allowed_extensions(self.allowed_extensions.clone());
        tool.set_excluded_extensions(self.excluded_extensions.clone());
    }
}

/// What a finished scan hands to the application.
#[derive(Clone, Debug)]
pub struct ScanOutput {
    pub rows: Vec<Row>,
    pub summary: String,
    pub stopped: bool,
    /// The number of items found, `None` when the scan crashed.
    pub found: Option<usize>,
    /// The tree of the disk usage tool, whose rows are made from it.
    pub disk: Option<Disk>,
    /// The table of the file search tool.
    pub search: Option<FileSearchData>,
}

/// Where a scan is: the stage line and the percent of the current stage, `None` while the stage has no known total.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Stage {
    pub label: String,
    pub percent: Option<u32>,
}

static PATHS: Once = Once::new();

/// Tells `czkawka_core` where the cache and the configuration live, once. On Android the application's own directories
/// come first as the two environment variables, because there is no home directory.
pub fn init_paths(own: Option<(PathBuf, PathBuf)>) {
    PATHS.call_once(|| {
        if let Some((cache, config)) = own {
            // SAFETY: runs once, before the first scan reads the variables and before the window starts any thread of its own.
            unsafe {
                std::env::set_var(CACHE_ENV, cache);
                std::env::set_var(CONFIG_ENV, config);
            }
        }
        let result = set_config_cache_path(CACHE_NAME, CONFIG_NAME);
        print_infos_and_warnings(result.infos, result.warnings);
    });
}

fn stage_of(data: &ProgressData) -> Option<Stage> {
    if data.stage.is_special_non_tool_stage() {
        return None;
    }
    let display = data.to_display();
    Some(Stage {
        label: display.label,
        percent: display
            .current_progress
            .map(|percent| u32::try_from(percent.max(0)).unwrap_or(0)),
    })
}

/// Runs the scan of `request.tool` on the calling thread; `report` gets every stage change.
pub fn scan(request: &ScanRequest, stop: &Arc<AtomicBool>, report: &(dyn Fn(Stage) + Sync)) -> ScanOutput {
    init_paths(None);
    log::info!(
        "scan {:?}: included {:?}, excluded {:?}, referenced {:?}, recursive {}, cache {}, size {}..{}, excluded items {:?}, extensions allowed {:?} excluded {:?}",
        request.tool,
        request.included,
        request.excluded,
        request.referenced,
        request.recursive,
        request.use_cache,
        request.min_size,
        request.max_size,
        request.excluded_items,
        request.allowed_extensions,
        request.excluded_extensions,
    );
    if request.included.is_empty() {
        return failed("Add a directory to scan first");
    }
    let (progress, receiver) = crossbeam_channel::unbounded();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while let Ok(data) = receiver.recv() {
                if let Some(stage) = stage_of(&data) {
                    report(stage);
                }
            }
        });
        let output = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(request, stop, &progress)))
            .unwrap_or_else(|_| {
                // The progress thread of a tool that panicked keeps its sender until told to stop.
                stop.store(true, Ordering::Relaxed);
                failed("The scan crashed, see the log of the application")
            });
        drop(progress);
        output
    })
}

fn failed(message: &str) -> ScanOutput {
    ScanOutput {
        rows: Vec::new(),
        summary: message.to_owned(),
        stopped: false,
        found: None,
        disk: None,
        search: None,
    }
}

fn run(
    request: &ScanRequest,
    stop: &Arc<AtomicBool>,
    progress: &crossbeam_channel::Sender<ProgressData>,
) -> ScanOutput {
    if request.tool == Tool::DiskUsage {
        return disk::scan(request, stop, progress);
    }
    if request.tool == Tool::FileSearch {
        return search::scan(request, stop, progress);
    }
    let (rows, stopped) = match request.tool {
        Tool::DuplicateFiles => duplicates(request, stop, progress),
        Tool::EmptyFolders => empty_folders(request, stop, progress),
        Tool::EmptyFiles => empty_files(request, stop, progress),
        Tool::BigFiles => big_files(request, stop, progress),
        Tool::TemporaryFiles => temporary_files(request, stop, progress),
        Tool::SimilarImages => similar_images(request, stop, progress),
        Tool::BrokenFiles => broken_files(request, stop, progress),
        Tool::BadExtensions => bad_extensions(request, stop, progress),
        Tool::BadNames => bad_names(request, stop, progress),
        Tool::SimilarVideos => media::similar_videos(request, stop, progress),
        Tool::SameMusic => media::same_music(request, stop, progress),
        Tool::ExifRemover => media::exif_remover(request, stop, progress),
        Tool::DiskUsage | Tool::FileSearch => unreachable!("handled above"),
    };
    let found = rows.iter().filter(|row| !row.header).count();
    log::info!("scan {:?} finished: {found} rows, stopped {stopped}", request.tool);
    let summary = i18n::found_text(found, stopped);
    ScanOutput {
        rows,
        summary,
        stopped,
        found: Some(found),
        disk: None,
        search: None,
    }
}

/// A group of equal files, with the original of a referenced folder when there is one.
pub(crate) struct Group<'a, E> {
    pub reference: Option<&'a E>,
    pub files: Vec<&'a E>,
}

impl<'a, E> Group<'a, E> {
    pub fn plain(files: impl IntoIterator<Item = &'a E>) -> Self {
        Self {
            reference: None,
            files: files.into_iter().collect(),
        }
    }

    pub fn all_referenced(pairs: impl IntoIterator<Item = &'a (E, Vec<E>)>) -> Vec<Self>
    where
        E: 'a,
    {
        pairs
            .into_iter()
            .map(|(original, others)| Self::referenced(original, others))
            .collect()
    }

    pub fn referenced(reference: &'a E, files: &'a [E]) -> Self {
        Self {
            reference: Some(reference),
            files: files.iter().collect(),
        }
    }

    pub fn len(&self) -> usize {
        self.files.len() + usize::from(self.reference.is_some())
    }

    fn all(&self) -> impl Iterator<Item = &'a E> + '_ {
        self.reference.into_iter().chain(self.files.iter().copied())
    }
}

/// Rows of groups, the biggest group first, each under the header `header` makes; groups of one file are dropped.
pub(crate) fn grouped_rows<E>(
    mut groups: Vec<Group<E>>,
    size: impl Fn(&E) -> u64,
    header: impl Fn(&Group<E>) -> String,
    row: impl Fn(&E) -> Row,
) -> Vec<Row> {
    groups.retain(|group| group.len() > 1);
    groups.sort_by_key(|group| std::cmp::Reverse(group.all().map(&size).sum::<u64>()));
    let mut rows = Vec::new();
    for group in &groups {
        rows.push(Row::header(header(group)));
        if let Some(reference) = group.reference {
            rows.push(row(reference).with_reference());
        }
        rows.extend(group.files.iter().map(|entry| row(entry)));
    }
    rows
}

/// The rows of a scan and whether it was stopped.
pub(crate) type Scanned = (Vec<Row>, bool);

/// The order of Cedinia for flat results: by folder, then by file name.
pub(crate) fn by_path_then_name(rows: impl IntoIterator<Item = Row>) -> Vec<Row> {
    let mut rows: Vec<Row> = rows.into_iter().collect();
    rows.sort_by(|a, b| (&a.detail, &a.title).cmp(&(&b.detail, &b.title)));
    rows
}

pub(crate) fn split(path: &Path) -> (String, String) {
    let shown = |part: &Path| text_for_display(&path_to_text(part)).into_owned();
    let name = path.file_name().map(|name| shown(Path::new(name)));
    let directory = path.parent().map(shown);
    (directory.unwrap_or_default(), name.unwrap_or_default())
}

fn file_row(entry: &impl ResultEntry, size: Option<u64>) -> Row {
    let path = entry.get_path();
    let (directory, name) = split(path);
    let row = Row::file(path_to_text(path).into_owned(), name, directory);
    match size {
        Some(size) => row.with_size(size),
        None => row,
    }
}

/// Files smaller than this are hashed again instead of being cached.
const MIN_CACHE_FILE_SIZE: u64 = 8 * 1024;

fn duplicates(
    request: &ScanRequest,
    stop: &Arc<AtomicBool>,
    progress: &crossbeam_channel::Sender<ProgressData>,
) -> Scanned {
    let method = request.choices.duplicate_method();
    let hash = request.choices.duplicate_hash();
    let params = DuplicateFinderParameters::new(method, hash, request.use_cache, MIN_CACHE_FILE_SIZE, 0, false);
    let mut tool = DuplicateFinder::new(params);
    request.configure(&mut tool);
    tool.search(stop, Some(progress));
    let groups: Vec<Group<DuplicateEntry>> = if tool.get_use_reference() {
        match method {
            CheckingMethod::Name => Group::all_referenced(tool.get_files_with_identical_name_referenced().values()),
            CheckingMethod::SizeName => {
                Group::all_referenced(tool.get_files_with_identical_size_names_referenced().values())
            }
            CheckingMethod::Size => Group::all_referenced(tool.get_files_with_identical_size_referenced().values()),
            _ => Group::all_referenced(tool.get_files_with_identical_hashes_referenced().values().flatten()),
        }
    } else {
        match method {
            CheckingMethod::Name => tool.get_files_sorted_by_names().values().map(Group::plain).collect(),
            CheckingMethod::SizeName => tool
                .get_files_sorted_by_size_name()
                .values()
                .map(Group::plain)
                .collect(),
            CheckingMethod::Size => tool.get_files_sorted_by_size().values().map(Group::plain).collect(),
            _ => tool
                .get_files_sorted_by_hash()
                .values()
                .flatten()
                .map(Group::plain)
                .collect(),
        }
    };
    let rows = grouped_rows(
        groups,
        |entry| entry.size,
        |group| {
            let size = group.all().next().map_or(0, |entry| entry.size);
            tr_with(
                ids::DUPLICATES_GROUP_HEADER,
                &[
                    ("count", group.len().into()),
                    ("per_file", format_size(size, BINARY).into()),
                    ("total", format_size(size * group.len() as u64, BINARY).into()),
                ],
            )
        },
        |entry| file_row(entry, Some(entry.size)),
    );
    (rows, tool.get_stopped_search())
}

fn empty_folders(
    request: &ScanRequest,
    stop: &Arc<AtomicBool>,
    progress: &crossbeam_channel::Sender<ProgressData>,
) -> Scanned {
    let mut tool = EmptyFolder::new();
    request.configure(&mut tool);
    tool.search(stop, Some(progress));
    let rows = by_path_then_name(tool.get_empty_folder_list().values().map(|entry| file_row(entry, None)));
    (rows, tool.get_stopped_search())
}

fn empty_files(
    request: &ScanRequest,
    stop: &Arc<AtomicBool>,
    progress: &crossbeam_channel::Sender<ProgressData>,
) -> Scanned {
    let mut tool = EmptyFiles::new(EmptyFilesParameters::default());
    request.configure(&mut tool);
    tool.search(stop, Some(progress));
    let rows = by_path_then_name(
        tool.get_empty_files()
            .iter()
            .map(|entry| file_row(entry, Some(entry.get_size()))),
    );
    (rows, tool.get_stopped_search())
}

fn big_files(
    request: &ScanRequest,
    stop: &Arc<AtomicBool>,
    progress: &crossbeam_channel::Sender<ProgressData>,
) -> Scanned {
    let mode = request.choices.big_files_mode();
    let count = request.choices.big_files_count();
    let mut tool = BigFile::new(BigFileParameters::new(count, mode));
    request.configure(&mut tool);
    tool.search(stop, Some(progress));
    let rows = tool
        .get_big_files()
        .iter()
        .map(|entry| file_row(entry, Some(entry.size)))
        .collect();
    (rows, tool.get_stopped_search())
}

fn temporary_files(
    request: &ScanRequest,
    stop: &Arc<AtomicBool>,
    progress: &crossbeam_channel::Sender<ProgressData>,
) -> Scanned {
    let mut params = TemporaryParameters::default();
    if !request.temporary_extensions.is_empty() {
        params.extensions.clone_from(&request.temporary_extensions);
    }
    let mut tool = Temporary::new(params);
    request.configure(&mut tool);
    tool.search(stop, Some(progress));
    let rows = by_path_then_name(
        tool.get_temporary_files()
            .iter()
            .map(|entry| file_row(entry, Some(entry.size))),
    );
    (rows, tool.get_stopped_search())
}

fn similar_images(
    request: &ScanRequest,
    stop: &Arc<AtomicBool>,
    progress: &crossbeam_channel::Sender<ProgressData>,
) -> Scanned {
    let choices = &request.choices;
    let hash_size = choices.hash_size();
    let preset = choices.similarity();
    let hash_alg = choices.hash_alg();
    let filter = choices.image_filter();
    let geometric = choices.geometric();
    let params = SimilarImagesParameters::new(
        return_similarity_from_similarity_preset(preset, hash_size),
        hash_size,
        hash_alg,
        filter,
        request.ignore_same_size,
        request.ignore_same_resolution,
        geometric,
    );
    let mut tool = SimilarImages::new(params);
    request.configure(&mut tool);
    tool.search(stop, Some(progress));
    let groups: Vec<Group<ImagesEntry>> = if tool.get_use_reference() {
        Group::all_referenced(tool.get_similar_images_referenced())
    } else {
        tool.get_similar_images().iter().map(Group::plain).collect()
    };
    let rows = grouped_rows(
        groups,
        |entry| entry.size,
        |group| tr_with(ids::SIMILAR_IMAGES_GROUP_HEADER, &[("count", group.len().into())]),
        |entry| {
            let (directory, name) = split(&entry.path);
            Row::file(path_to_text(&entry.path).into_owned(), name, directory)
                .with_extra(format!("{}x{}  Δ{}", entry.width, entry.height, entry.difference))
                .with_size(entry.size)
                .with_pixels(entry.width, entry.height)
        },
    );
    (rows, tool.get_stopped_search())
}

fn broken_files(
    request: &ScanRequest,
    stop: &Arc<AtomicBool>,
    progress: &crossbeam_channel::Sender<ProgressData>,
) -> Scanned {
    let mut tool = BrokenFiles::new(BrokenFilesParameters::new(request.broken_types));
    request.configure(&mut tool);
    tool.search(stop, Some(progress));
    let rows = by_path_then_name(tool.get_broken_files().iter().map(|entry| {
        let (directory, name) = split(&entry.path);
        Row::file(path_to_text(&entry.path).into_owned(), name, directory)
            .with_extra(entry.get_error_string())
            .with_size(entry.size)
    }));
    (rows, tool.get_stopped_search())
}

fn bad_extensions(
    request: &ScanRequest,
    stop: &Arc<AtomicBool>,
    progress: &crossbeam_channel::Sender<ProgressData>,
) -> Scanned {
    let mut tool = BadExtensions::new(BadExtensionsParameters::new());
    request.configure(&mut tool);
    tool.search(stop, Some(progress));
    let mut rows: Vec<Row> = tool
        .get_bad_extensions_files()
        .iter()
        .map(|entry| {
            let (directory, name) = split(&entry.path);
            let extra = format!(".{} \u{2192} .{}", entry.current_extension, entry.proper_extension);
            Row::file(path_to_text(&entry.path).into_owned(), name, directory)
                .with_extra(extra)
                .with_size(entry.size)
                .with_fix(&entry.proper_extension)
        })
        .collect();
    rows.sort_by(|a, b| {
        b.size
            .cmp(&a.size)
            .then_with(|| (&a.detail, &a.title).cmp(&(&b.detail, &b.title)))
    });
    (rows, tool.get_stopped_search())
}

fn bad_names(
    request: &ScanRequest,
    stop: &Arc<AtomicBool>,
    progress: &crossbeam_channel::Sender<ProgressData>,
) -> Scanned {
    let mut tool = BadNames::new(BadNamesParameters::new(request.name_issues.clone()));
    request.configure(&mut tool);
    tool.search(stop, Some(progress));
    let rows = by_path_then_name(tool.get_bad_names_files().iter().map(|entry| {
        let (directory, name) = split(&entry.path);
        Row::file(path_to_text(&entry.path).into_owned(), name, directory)
            .with_extra(entry.new_name.clone())
            .with_size(entry.size)
            .with_fix(&entry.new_name)
    }));
    (rows, tool.get_stopped_search())
}

#[cfg(test)]
mod order_tests {
    use super::*;

    #[test]
    fn flat_results_are_sorted_by_folder_then_name() {
        let rows = by_path_then_name([
            Row::file("/b/a".into(), "a".into(), "/b".into()),
            Row::file("/a/z".into(), "z".into(), "/a".into()),
            Row::file("/a/c".into(), "c".into(), "/a".into()),
        ]);
        let paths: Vec<&str> = rows.iter().map(|row| row.path.as_str()).collect();
        assert_eq!(paths, ["/a/c", "/a/z", "/b/a"]);
    }
}
