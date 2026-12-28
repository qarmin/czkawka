//! The file search tool: every entry below the included directories in one table, filtered by a typed text.

use std::{
    collections::HashSet,
    sync::{
        Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use czkawka_core::{
    common::{
        path_utils::{path_to_text, text_for_display},
        progress_data::ProgressData,
        tool_data::CommonData,
        traits::Search as _,
    },
    tools::{
        disk_usage::category::{CATEGORY_COUNT, FileCategory},
        file_search::{
            FileSearch, FileSearchParameters,
            entry::EntryTable,
            filter::{CategorySet, Filter, FilterParams, TextMode},
            sort::{SortKey, SortOrder, sort_indices},
        },
    },
};

use crate::{
    backend::{ScanOutput, ScanRequest},
    data::Row,
    i18n::{found_text, ids, tr},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchSort {
    Size,
    Name,
    Modified,
    Path,
}

impl SearchSort {
    pub const ALL: [Self; 4] = [Self::Name, Self::Size, Self::Modified, Self::Path];

    pub fn label(self) -> String {
        tr(match self {
            Self::Size => ids::FILE_SEARCH_SORT_SIZE,
            Self::Name => ids::FILE_SEARCH_SORT_NAME,
            Self::Modified => ids::FILE_SEARCH_SORT_MODIFIED,
            Self::Path => ids::FILE_SEARCH_SORT_PATH,
        })
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Size => "size",
            Self::Name => "name",
            Self::Modified => "modified",
            Self::Path => "path",
        }
    }

    const fn key(self) -> SortKey {
        match self {
            Self::Size => SortKey::Size,
            Self::Name => SortKey::Name,
            Self::Modified => SortKey::Modified,
            Self::Path => SortKey::Path,
        }
    }

    /// Size and date start with the biggest and the newest, names with A.
    const fn first_descending(self) -> bool {
        !matches!(self, Self::Name | Self::Path)
    }
}

/// The switches next to the text of the search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchOption {
    Regex,
    CaseSensitive,
    FullPath,
}

impl SearchOption {
    pub const ALL: [Self; 3] = [Self::Regex, Self::CaseSensitive, Self::FullPath];

    pub fn label(self) -> String {
        tr(match self {
            Self::Regex => ids::FILE_SEARCH_REGEX,
            Self::CaseSensitive => ids::FILE_SEARCH_CASE_SENSITIVE,
            Self::FullPath => ids::FILE_SEARCH_FULL_PATH,
        })
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Regex => "regex",
            Self::CaseSensitive => "case",
            Self::FullPath => "full-path",
        }
    }
}

/// What a deletion of the selected rows removes: the top-level paths and what they cover.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RemovalSummary {
    pub top_level: Vec<String>,
    pub files: usize,
    pub directories: usize,
    pub bytes: u64,
}

/// What one change of the filter asks of a worker; it gives up when a newer one was made meanwhile.
pub struct SearchJob {
    table: Arc<RwLock<EntryTable>>,
    params: FilterParams,
    order: SortOrder,
    delay: Duration,
    generation: u64,
    latest: Arc<AtomicU64>,
}

#[derive(Clone, Debug)]
pub struct Found {
    rows: Vec<Row>,
    counts: [usize; CATEGORY_COUNT],
    matching: usize,
}

#[derive(Clone, Debug)]
pub struct SearchResult {
    generation: u64,
    found: Option<Found>,
}

impl SearchJob {
    fn superseded(&self) -> bool {
        self.latest.load(Ordering::SeqCst) != self.generation
    }

    /// `None` when a newer job was made; a broken regex gives a result without rows.
    pub fn run(self) -> Option<SearchResult> {
        if !self.delay.is_zero() {
            std::thread::sleep(self.delay);
        }
        if self.superseded() {
            return None;
        }
        let generation = self.generation;
        let Ok(filter) = Filter::new(&self.params) else {
            return Some(SearchResult {
                generation,
                found: None,
            });
        };
        let table = self.table.read().unwrap_or_else(PoisonError::into_inner);
        let found = filter.apply(&table);
        let mut indices = found.indices;
        sort_indices(&table, &mut indices, self.order);
        let matching = indices.len();
        let rows = indices
            .iter()
            .filter_map(|&index| {
                let entry = table.get(index)?;
                let directory = text_for_display(&path_to_text(&table.parent_path(index))).into_owned();
                let mut row = Row::file(
                    path_to_text(&table.path(index)).into_owned(),
                    text_for_display(&entry.name).into_owned(),
                    directory,
                )
                .with_size(entry.size)
                .with_folder(entry.category == FileCategory::Folder);
                row.category = entry.category;
                Some(row)
            })
            .collect();
        Some(SearchResult {
            generation,
            found: Some(Found {
                rows,
                counts: found.category_counts,
                matching,
            }),
        })
    }
}

#[derive(Clone, Debug)]
pub struct FileSearchData {
    table: Arc<RwLock<EntryTable>>,
    pub text: String,
    pub regex: bool,
    pub case_sensitive: bool,
    pub full_path: bool,
    pub categories: CategorySet,
    /// Entries per category that match the text, whatever categories are chosen.
    pub counts: [usize; CATEGORY_COUNT],
    /// The text is not a valid regular expression.
    pub invalid: bool,
    pub sort: SearchSort,
    pub descending: bool,
    /// The row of switches and sorts under the text field is shown.
    pub options_open: bool,
    /// How many entries match the text.
    pub matching: usize,
    generation: u64,
    latest: Arc<AtomicU64>,
}

impl FileSearchData {
    pub fn new(table: EntryTable) -> Self {
        Self {
            table: Arc::new(RwLock::new(table)),
            text: String::new(),
            regex: false,
            case_sensitive: false,
            full_path: false,
            categories: CategorySet::default(),
            counts: [0; CATEGORY_COUNT],
            invalid: false,
            sort: SearchSort::Size,
            descending: true,
            options_open: false,
            matching: 0,
            generation: 0,
            latest: Arc::new(AtomicU64::new(0)),
        }
    }

    fn read(&self) -> RwLockReadGuard<'_, EntryTable> {
        self.table.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self) -> RwLockWriteGuard<'_, EntryTable> {
        self.table.write().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sorts by `sort`; asking again for the same one turns the order around.
    pub fn sort_by(&mut self, sort: SearchSort) {
        self.descending = if sort == self.sort {
            !self.descending
        } else {
            sort.first_descending()
        };
        self.sort = sort;
    }

    pub fn toggle(&mut self, option: SearchOption) {
        let flag = match option {
            SearchOption::Regex => &mut self.regex,
            SearchOption::CaseSensitive => &mut self.case_sensitive,
            SearchOption::FullPath => &mut self.full_path,
        };
        *flag = !*flag;
    }

    pub fn toggle_category(&mut self, category: FileCategory) {
        self.categories = self.categories.toggled(category);
    }

    /// The work of one change of the text or of an option; `delay` is how long it waits to be superseded by the next one.
    pub fn job(&mut self, delay: Duration) -> SearchJob {
        let generation = self.latest.fetch_add(1, Ordering::SeqCst) + 1;
        self.generation = generation;
        SearchJob {
            table: Arc::clone(&self.table),
            params: FilterParams {
                text: self.text.clone(),
                text_mode: if self.regex { TextMode::Regex } else { TextMode::Plain },
                case_sensitive: self.case_sensitive,
                match_full_path: self.full_path,
                categories: self.categories,
                ..FilterParams::default()
            },
            order: SortOrder {
                key: self.sort.key(),
                descending: self.descending,
            },
            delay,
            generation,
            latest: Arc::clone(&self.latest),
        }
    }

    /// Takes the result of a job; `None` when a newer job superseded it or the text is a broken regex (the list then stays as it was).
    pub fn apply(&mut self, result: SearchResult) -> Option<Vec<Row>> {
        if result.generation != self.generation {
            return None;
        }
        self.invalid = result.found.is_none();
        let found = result.found?;
        self.counts = found.counts;
        self.matching = found.matching;
        Some(found.rows)
    }

    /// The first rows of the entries that match the text, made right now.
    pub fn rows(&mut self) -> Option<Vec<Row>> {
        let result = self.job(Duration::ZERO).run()?;
        self.apply(result)
    }

    /// The removal of the selected paths: a selected folder covers its selected descendants, which are not listed again.
    pub fn removal_summary(&self, selected: &HashSet<&str>) -> RemovalSummary {
        let table = self.read();
        let indices: Vec<u32> = table
            .iter()
            .map(|(index, _)| index)
            .filter(|&index| selected.contains(path_to_text(&table.path(index)).as_ref()))
            .collect();
        let plan = table.removal_plan(&indices);
        RemovalSummary {
            top_level: plan
                .top_level
                .iter()
                .map(|&index| path_to_text(&table.path(index)).into_owned())
                .collect(),
            files: plan.files,
            directories: plan.directories,
            bytes: plan.bytes,
        }
    }

    /// Takes removed paths out of the table, with everything below a removed directory.
    pub fn forget(&self, paths: &[String]) {
        let gone: HashSet<&str> = paths.iter().map(String::as_str).collect();
        let doomed: Vec<u32> = {
            let table = self.read();
            table
                .iter()
                .map(|(index, _)| index)
                .filter(|&index| gone.contains(path_to_text(&table.path(index)).as_ref()))
                .collect()
        };
        self.write().remove(&doomed);
    }
}

/// Lists everything below the included directories; the rows are made by the application from the returned table.
pub fn scan(
    request: &ScanRequest,
    stop: &Arc<AtomicBool>,
    progress: &crossbeam_channel::Sender<ProgressData>,
) -> ScanOutput {
    let mut tool = FileSearch::new(FileSearchParameters::new(request.content_detection()));
    request.configure(&mut tool);
    tool.search(stop, Some(progress));
    let info = tool.get_information();
    let stopped = tool.get_stopped_search();
    ScanOutput {
        rows: Vec::new(),
        summary: found_text(info.number_of_files, stopped),
        stopped,
        found: Some(info.number_of_files),
        disk: None,
        search: Some(FileSearchData::new(tool.take_table())),
    }
}

#[cfg(test)]
mod tests {
    use czkawka_core::tools::{
        disk_usage::category::FileCategory,
        file_search::entry::{Entry, EntryKind, NO_PARENT},
    };

    use super::*;

    fn entry(name: &str, size: u64) -> Entry {
        Entry {
            name: name.into(),
            parent: NO_PARENT,
            kind: EntryKind::File,
            category: FileCategory::Other,
            size,
            modified: 0,
            removed: false,
            repeated_hardlink: false,
        }
    }

    fn data() -> FileSearchData {
        FileSearchData::new(EntryTable::new(vec![
            entry("a.txt", 10),
            entry("b.jpg", 30),
            entry("c.txt", 20),
        ]))
    }

    fn titles(data: &mut FileSearchData) -> Vec<String> {
        data.rows()
            .unwrap_or_default()
            .into_iter()
            .map(|row| row.title)
            .collect()
    }

    #[test]
    fn the_text_filters_and_the_size_sorts_biggest_first() {
        let mut data = data();
        assert_eq!(titles(&mut data), ["b.jpg", "c.txt", "a.txt"]);
        data.text = "TXT".to_owned();
        assert_eq!(titles(&mut data), ["c.txt", "a.txt"]);
        assert_eq!(data.matching, 2);
    }

    #[test]
    fn a_broken_regex_is_reported_and_a_category_narrows_the_rows() {
        let mut data = data();
        data.toggle(SearchOption::Regex);
        data.text = "(".to_owned();
        assert!(data.rows().is_none());
        assert!(data.invalid);
        data.text = r"\.txt$".to_owned();
        assert_eq!(titles(&mut data), ["c.txt", "a.txt"]);
        data.text.clear();
        data.toggle_category(FileCategory::Image);
        assert!(titles(&mut data).is_empty());
        assert_eq!(data.counts[FileCategory::Other.index()], 3);
    }

    #[test]
    fn asking_for_the_same_sort_again_reverses_it() {
        let mut data = data();
        data.sort_by(SearchSort::Name);
        assert_eq!(titles(&mut data), ["a.txt", "b.jpg", "c.txt"]);
        data.sort_by(SearchSort::Name);
        assert_eq!(titles(&mut data), ["c.txt", "b.jpg", "a.txt"]);
    }

    #[test]
    fn a_selected_folder_covers_what_is_selected_below_it() {
        let mut data = data();
        let table = EntryTable::new(vec![
            Entry {
                kind: EntryKind::Directory,
                category: FileCategory::Folder,
                ..entry("docs", 0)
            },
            Entry {
                parent: 0,
                ..entry("a.txt", 10)
            },
            entry("b.jpg", 30),
        ]);
        data.table = Arc::new(RwLock::new(table));
        let summary = data.removal_summary(&HashSet::from(["docs", "docs/a.txt", "b.jpg"]));
        assert_eq!(summary.top_level, ["docs", "b.jpg"]);
        assert_eq!((summary.files, summary.directories, summary.bytes), (2, 1, 40));
    }

    #[test]
    fn forgetting_a_path_hides_its_entry() {
        let mut data = data();
        data.forget(&["b.jpg".to_owned()]);
        assert_eq!(titles(&mut data), ["c.txt", "a.txt"]);
    }
}

#[cfg(test)]
mod measure {
    use czkawka_core::tools::{
        disk_usage::category::FileCategory,
        file_search::entry::{Entry, EntryKind, NO_PARENT},
    };

    use super::*;

    #[test]
    #[ignore = "a measurement: cargo test --release --lib measure_rows -- --ignored --nocapture"]
    #[expect(clippy::print_stderr, reason = "the numbers are what the measurement shows")]
    fn measure_rows() {
        let mut entries = vec![Entry {
            name: "root".into(),
            parent: NO_PARENT,
            kind: EntryKind::Directory,
            category: FileCategory::Folder,
            size: 0,
            modified: 0,
            removed: false,
            repeated_hardlink: false,
        }];
        for index in 0..1_000_000_u32 {
            entries.push(Entry {
                name: format!("file_number_{index}.dat").into(),
                parent: 0,
                kind: EntryKind::File,
                category: FileCategory::Other,
                size: u64::from(index),
                modified: 0,
                removed: false,
                repeated_hardlink: false,
            });
        }
        let mut data = FileSearchData::new(EntryTable::new(entries));
        let started = std::time::Instant::now();
        let rows = data.rows().unwrap_or_default();
        eprintln!("MEASURE rows {} in {:?}", rows.len(), started.elapsed());
        let started = std::time::Instant::now();
        drop(rows);
        eprintln!("MEASURE drop in {:?}", started.elapsed());
    }
}
