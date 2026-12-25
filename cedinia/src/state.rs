//! The state of one tool and the small enums of the application.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{Arc, Mutex, atomic::AtomicBool},
};

use zelazo::widgets::RowHeights;

use crate::{
    backend::Stage,
    data::Row,
    disk::Disk,
    i18n::{ids, tr},
    options::BrokenType,
    search::FileSearchData,
    thumbs,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    /// Running, with the number of the scan so that a late message of an older one is ignored.
    Scanning(u64),
    Done,
}

/// Where the paths of a scan are kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathList {
    Included,
    Excluded,
}

impl PathList {
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Included => "included",
            Self::Excluded => "excluded",
        }
    }

    pub fn title(self) -> String {
        match self {
            Self::Included => tr(ids::DIRECTORIES_INCLUDED),
            Self::Excluded => tr(ids::DIRECTORIES_EXCLUDED_HEADER),
        }
    }

    pub fn hint(self) -> String {
        self.title()
    }

    pub fn empty() -> String {
        tr(ids::NO_PATHS)
    }
}

/// The panels that open above the button bar of the directories screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirsPopup {
    Volumes,
    CustomPaths,
}

/// What a confirmation of the info tab clears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clear {
    Thumbnails,
    Cache,
}

/// The pages the info tab links to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    Repository,
    Translations,
    Donate,
}

impl Link {
    pub const ALL: [Self; 3] = [Self::Repository, Self::Translations, Self::Donate];

    pub const fn url(self) -> &'static str {
        match self {
            Self::Repository => "https://github.com/qarmin/czkawka",
            Self::Translations => "https://crowdin.com/project/czkawka",
            Self::Donate => "https://github.com/sponsors/qarmin",
        }
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Repository => "repository",
            Self::Translations => "translations",
            Self::Donate => "donate",
        }
    }

    pub fn label(self) -> String {
        tr(match self {
            Self::Repository => ids::ABOUT_REPO,
            Self::Translations => ids::ABOUT_TRANSLATE,
            Self::Donate => ids::ABOUT_DONATE,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    General,
    Tools,
    Info,
}

impl SettingsTab {
    pub const ALL: [Self; 3] = [Self::General, Self::Tools, Self::Info];

    pub fn label(self) -> String {
        match self {
            Self::General => tr(ids::SETTINGS_TAB_GENERAL),
            Self::Tools => tr(ids::SETTINGS_TAB_TOOLS),
            Self::Info => tr(ids::SETTINGS_TAB_DIAGNOSTICS),
        }
    }
}

/// The choices of a file size limit: what the button says and the bytes (0 and `u64::MAX` mean no limit).
pub const MIN_SIZES: [(&str, u64); 5] = [
    ("None", 0),
    ("1 KB", 1 << 10),
    ("8 KB", 8 << 10),
    ("64 KB", 64 << 10),
    ("1 MB", 1 << 20),
];
pub const MAX_SIZES: [(&str, u64); 5] = [
    ("16 KB", 16 << 10),
    ("1 MB", 1 << 20),
    ("10 MB", 10 << 20),
    ("100 MB", 100 << 20),
    ("Unlimited", u64::MAX),
];

/// The labels of the buttons that choose a minimal file size.
pub fn min_size_labels() -> Vec<String> {
    let mut labels: Vec<String> = MIN_SIZES.iter().map(|size| size.0.to_owned()).collect();
    if let Some(first) = labels.first_mut() {
        *first = tr(ids::OPTION_MIN_SIZE_NONE);
    }
    labels
}

/// The labels of the buttons that choose a maximal file size.
pub fn max_size_labels() -> Vec<String> {
    let mut labels: Vec<String> = MAX_SIZES.iter().map(|size| size.0.to_owned()).collect();
    if let Some(last) = labels.last_mut() {
        *last = tr(ids::OPTION_MAX_SIZE_UNLIMITED);
    }
    labels
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    UseCache,
    Recursive,
    DarkTheme,
    IgnoreHidden,
    Notify,
    NotifyOnlyBackground,
    IgnoreSameSize,
    IgnoreSameResolution,
    NameUppercaseExt,
    NameEmoji,
    NameSpaces,
    NameNonAscii,
    NameDuplicated,
    MusicTitle,
    MusicArtist,
    MusicYear,
    MusicLength,
    MusicGenre,
    MusicBitrate,
    MusicApproximate,
    AccurateCategories,
    IgnoreExcludedItems,
    GalleryCover,
    Broken(BrokenType),
}

impl Setting {
    pub const ALL: [Self; 29] = [
        Self::UseCache,
        Self::Recursive,
        Self::IgnoreHidden,
        Self::Notify,
        Self::NotifyOnlyBackground,
        Self::DarkTheme,
        Self::IgnoreSameSize,
        Self::IgnoreSameResolution,
        Self::NameUppercaseExt,
        Self::NameEmoji,
        Self::NameSpaces,
        Self::NameNonAscii,
        Self::NameDuplicated,
        Self::MusicTitle,
        Self::MusicArtist,
        Self::MusicYear,
        Self::MusicLength,
        Self::MusicGenre,
        Self::MusicBitrate,
        Self::MusicApproximate,
        Self::AccurateCategories,
        Self::IgnoreExcludedItems,
        Self::GalleryCover,
        Self::Broken(BrokenType::Audio),
        Self::Broken(BrokenType::Pdf),
        Self::Broken(BrokenType::Archive),
        Self::Broken(BrokenType::Image),
        Self::Broken(BrokenType::Font),
        Self::Broken(BrokenType::Markup),
    ];

    pub fn detail(self) -> String {
        match self {
            Self::UseCache => tr(ids::SETTINGS_USE_CACHE_DESC),
            Self::Recursive => tr(ids::SETTINGS_RECURSIVE_DESC),
            Self::DarkTheme => tr(ids::SETTINGS_DARK_THEME_DESC),
            Self::IgnoreHidden => tr(ids::SETTINGS_IGNORE_HIDDEN_DESC),
            Self::Notify => tr(ids::SETTINGS_SHOW_NOTIFICATION_DESC),
            Self::NotifyOnlyBackground => tr(ids::SETTINGS_NOTIFY_ONLY_BACKGROUND_DESC),
            Self::GalleryCover => tr(ids::SETTINGS_GALLERY_IMAGE_FIT_COVER_DESC),
            Self::IgnoreSameSize
            | Self::IgnoreSameResolution
            | Self::NameUppercaseExt
            | Self::NameEmoji
            | Self::NameSpaces
            | Self::NameNonAscii
            | Self::NameDuplicated
            | Self::MusicTitle
            | Self::MusicArtist
            | Self::MusicYear
            | Self::MusicLength
            | Self::MusicGenre
            | Self::MusicBitrate
            | Self::MusicApproximate
            | Self::AccurateCategories
            | Self::IgnoreExcludedItems
            | Self::Broken(_) => String::new(),
        }
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::UseCache => "use-cache",
            Self::Recursive => "recursive",
            Self::DarkTheme => "dark-theme",
            Self::IgnoreHidden => "ignore-hidden",
            Self::Notify => "notify",
            Self::IgnoreSameSize => "ignore-same-size",
            Self::IgnoreSameResolution => "ignore-same-resolution",
            Self::NotifyOnlyBackground => "notify-only-background",
            Self::NameUppercaseExt => "name-uppercase-ext",
            Self::NameEmoji => "name-emoji",
            Self::NameSpaces => "name-spaces",
            Self::NameNonAscii => "name-non-ascii",
            Self::NameDuplicated => "name-duplicated",
            Self::MusicTitle => "music-title",
            Self::MusicArtist => "music-artist",
            Self::MusicYear => "music-year",
            Self::MusicLength => "music-length",
            Self::MusicGenre => "music-genre",
            Self::MusicBitrate => "music-bitrate",
            Self::MusicApproximate => "music-approximate",
            Self::AccurateCategories => "accurate-categories",
            Self::IgnoreExcludedItems => "ignore-excluded-items",
            Self::GalleryCover => "gallery-cover",
            Self::Broken(kind) => kind.slug(),
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::UseCache => tr(ids::SETTINGS_USE_CACHE),
            Self::Recursive => tr(ids::SETTINGS_RECURSIVE),
            Self::DarkTheme => tr(ids::SETTINGS_DARK_THEME),
            Self::IgnoreHidden => tr(ids::SETTINGS_IGNORE_HIDDEN),
            Self::Notify => tr(ids::SETTINGS_SHOW_NOTIFICATION),
            Self::IgnoreSameSize => tr(ids::SETTINGS_IGNORE_SAME_SIZE),
            Self::IgnoreSameResolution => tr(ids::SETTINGS_IGNORE_SAME_RESOLUTION),
            Self::NotifyOnlyBackground => tr(ids::SETTINGS_NOTIFY_ONLY_BACKGROUND),
            Self::NameUppercaseExt => tr(ids::SETTINGS_BAD_NAMES_UPPERCASE_EXT),
            Self::NameEmoji => tr(ids::SETTINGS_BAD_NAMES_EMOJI),
            Self::NameSpaces => tr(ids::SETTINGS_BAD_NAMES_SPACE),
            Self::NameNonAscii => tr(ids::SETTINGS_BAD_NAMES_NON_ASCII),
            Self::NameDuplicated => tr(ids::SETTINGS_BAD_NAMES_DUPLICATED),
            Self::MusicTitle => tr(ids::SETTINGS_MUSIC_TITLE),
            Self::MusicArtist => tr(ids::SETTINGS_MUSIC_ARTIST),
            Self::MusicYear => tr(ids::SETTINGS_MUSIC_YEAR),
            Self::MusicLength => tr(ids::SETTINGS_MUSIC_LENGTH),
            Self::MusicGenre => tr(ids::SETTINGS_MUSIC_GENRE),
            Self::MusicBitrate => tr(ids::SETTINGS_MUSIC_BITRATE),
            Self::MusicApproximate => tr(ids::SETTINGS_MUSIC_APPROX),
            Self::AccurateCategories => tr(ids::SETTINGS_DISK_USAGE_ACCURATE_CATEGORIES),
            Self::IgnoreExcludedItems => tr(ids::SETTINGS_DISK_USAGE_IGNORE_EXCLUDED_ITEMS),
            Self::GalleryCover => tr(ids::SETTINGS_GALLERY_IMAGE_FIT_COVER),
            Self::Broken(kind) => kind.label(),
        }
    }
}

/// The text fields of the common filters, all comma separated lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterField {
    ExcludedItems,
    AllowedExtensions,
    ExcludedExtensions,
    TemporaryExtensions,
}

impl FilterField {
    /// The filters of every tool, in the general settings.
    pub const COMMON: [Self; 3] = [Self::ExcludedItems, Self::AllowedExtensions, Self::ExcludedExtensions];

    pub const fn slug(self) -> &'static str {
        match self {
            Self::ExcludedItems => "excluded-items",
            Self::AllowedExtensions => "allowed-extensions",
            Self::ExcludedExtensions => "excluded-extensions",
            Self::TemporaryExtensions => "temporary-extensions",
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::ExcludedItems => tr(ids::SETTINGS_EXCLUDED_ITEMS),
            Self::AllowedExtensions => tr(ids::SETTINGS_ALLOWED_EXTENSIONS),
            Self::ExcludedExtensions => tr(ids::SETTINGS_EXCLUDED_EXTENSIONS),
            Self::TemporaryExtensions => tr(ids::SETTINGS_TEMPORARY_FILES_EXTENSIONS_LABEL),
        }
    }

    pub fn placeholder(self) -> String {
        match self {
            Self::ExcludedItems => tr(ids::SETTINGS_EXCLUDED_ITEMS_PLACEHOLDER),
            Self::AllowedExtensions => tr(ids::SETTINGS_ALLOWED_EXTENSIONS_PLACEHOLDER),
            Self::ExcludedExtensions => tr(ids::SETTINGS_EXCLUDED_EXTENSIONS_PLACEHOLDER),
            Self::TemporaryExtensions => tr(ids::SETTINGS_TEMPORARY_FILES_EXTENSIONS_PLACEHOLDER),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ToolState {
    pub phase: Phase,
    pub rows: Vec<Row>,
    pub checked: HashSet<String>,
    pub summary: String,
    pub stage: Stage,
    pub stop: Arc<AtomicBool>,
    /// The stop button was pressed and the scan has not ended yet.
    pub stopping: bool,
    /// The last scan ended on Stop, so an empty list offers a new start instead of "no results".
    pub stopped: bool,
    /// The tree behind the rows of the disk usage tool.
    pub disk: Option<Disk>,
    /// The table behind the rows of the file search tool.
    pub search: Option<FileSearchData>,
    /// The thumbnail source of a row's path, for the image rows that have one yet.
    pub thumbs: HashMap<String, String>,
    /// Paths whose thumbnail was asked for (made, being made or failed), so that scrolling never asks twice.
    pub thumbs_requested: HashSet<String>,
    /// The paths of `thumbs`, oldest first.
    pub thumbs_order: VecDeque<String>,
    /// The rows that were in view at the last report of the list.
    pub visible_rows: Vec<usize>,
    pub(crate) heights: HeightsMemo,
}

/// Rows from this many up take their time to free (three strings each): that is done on another thread, not the one
/// of the window.
const BIG_LIST: usize = 50_000;

pub(crate) fn discard_rows(rows: Vec<Row>) {
    if rows.len() >= BIG_LIST {
        std::thread::spawn(move || drop(rows));
    }
}

/// The row offsets of the list, made once per list of rows: a million rows must not be walked again by every view.
/// A clone starts empty and two memos never differ, so the memo neither copies nor compares.
#[derive(Debug, Default)]
pub(crate) struct HeightsMemo(Mutex<Option<RowHeights>>);

impl Clone for HeightsMemo {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl ToolState {
    /// The status line of the top bar: the progress itself is in the strip below.
    pub fn note(&self) -> String {
        match self.phase {
            Phase::Idle => String::new(),
            Phase::Scanning(_) => tr(ids::SCANNING_FALLBACK),
            Phase::Done => self.summary.clone(),
        }
    }

    /// Replaces the rows of the list.
    pub fn set_rows(&mut self, rows: Vec<Row>) {
        discard_rows(std::mem::replace(&mut self.rows, rows));
        self.forget_heights();
    }

    fn forget_heights(&mut self) {
        *self
            .heights
            .0
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }

    /// The offsets of the rows for `height_of`; the same list of rows always gets the one made first (a tool shows its
    /// rows with one height rule).
    pub fn row_heights(&self, height_of: impl Fn(&Row) -> f32) -> RowHeights {
        let mut memo = self.heights.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        memo.get_or_insert_with(|| RowHeights::new(self.rows.iter().map(height_of)))
            .clone()
    }

    /// How many of the rows shown are checked and their size together, in one walk; nothing is walked when nothing is
    /// checked.
    pub fn visible_checked_summary(&self) -> (usize, u64) {
        if self.checked.is_empty() {
            return (0, 0);
        }
        self.visible_checked()
            .fold((0, 0), |(count, bytes), row| (count + 1, bytes + row.size))
    }

    pub fn files(&self) -> usize {
        self.rows.iter().filter(|row| row.selectable()).count()
    }

    /// Checks everything, or in groups everything but the first file of each that is not a reference: the one to keep.
    pub fn select(&mut self, grouped: bool) {
        if self.search.is_none() {
            self.checked.clear();
        }
        let mut first_of_group = false;
        for row in &self.rows {
            if row.header {
                first_of_group = true;
            } else if !row.reference {
                if grouped && first_of_group {
                    first_of_group = false;
                } else {
                    self.checked.insert(row.path.clone());
                }
            }
        }
    }

    /// Makes the rows of the shown directory of the disk usage tool; nothing is checked there yet.
    pub fn show_directory(&mut self) {
        if let Some(disk) = &mut self.disk {
            let rows = disk.rows();
            self.set_rows(rows);
            self.checked.clear();
        } else {
            self.show_matches();
        }
    }

    /// Makes the rows of the file search tool from its text and sort order; the checked paths stay.
    pub fn show_matches(&mut self) {
        if let Some(search) = &mut self.search
            && let Some(rows) = search.rows()
        {
            self.set_rows(rows);
        }
    }

    /// The checked rows that the list shows now; a filter hides the rest without unchecking them.
    pub fn visible_checked(&self) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(|row| self.checked.contains(&row.path))
    }

    /// What a deletion of the checked rows removes: file search takes a checked folder with its checked descendants once.
    pub fn removal_summary(&self) -> Option<crate::search::RemovalSummary> {
        let search = self.search.as_ref()?;
        let selected = self.visible_checked().map(|row| row.path.as_str()).collect();
        Some(search.removal_summary(&selected))
    }

    /// Drops the rows of removed paths, and the groups that no longer hold two files.
    pub fn forget(&mut self, done: &[String]) {
        if let Some(search) = &mut self.search {
            search.forget(done);
            self.checked.retain(|path| {
                !done.iter().any(|gone| {
                    path == gone
                        || path
                            .strip_prefix(gone.as_str())
                            .is_some_and(|rest| rest.starts_with(std::path::MAIN_SEPARATOR))
                })
            });
            self.show_matches();
            return;
        }
        if let Some(disk) = &mut self.disk {
            disk.forget(done);
            let checked = std::mem::take(&mut self.checked);
            self.show_directory();
            self.checked = checked.into_iter().filter(|path| !done.contains(path)).collect();
            return;
        }
        let gone: HashSet<&String> = done.iter().collect();
        self.rows.retain(|row| row.header || !gone.contains(&row.path));
        self.forget_heights();
        self.checked.retain(|path| !gone.contains(path));
        if !self.rows.first().is_some_and(|row| row.header) {
            return;
        }
        let mut kept: Vec<Row> = Vec::with_capacity(self.rows.len());
        let mut group: Vec<Row> = Vec::new();
        for row in std::mem::take(&mut self.rows) {
            if row.header {
                flush(&mut kept, &mut group);
            }
            group.push(row);
        }
        flush(&mut kept, &mut group);
        self.set_rows(kept);
    }
}

fn flush(kept: &mut Vec<Row>, group: &mut Vec<Row>) {
    if group.len() > 2 {
        kept.append(group);
    }
    group.clear();
}

impl ToolState {
    /// Keeps a made thumbnail and drops the oldest ones out of view when more than [`thumbs::CACHE_LIMIT`] are held.
    pub fn store_thumbnail(&mut self, path: String, source: String, cover: bool) {
        if self.thumbs.insert(path.clone(), source).is_none() {
            self.thumbs_order.push_back(path);
        }
        let in_view: HashSet<&str> = self
            .visible_rows
            .iter()
            .filter_map(|&index| self.rows.get(index))
            .map(|row| row.path.as_str())
            .collect();
        let mut kept = VecDeque::new();
        let mut surplus = self.thumbs.len().saturating_sub(thumbs::CACHE_LIMIT);
        let mut evicted = Vec::new();
        while surplus > 0 {
            let Some(old) = self.thumbs_order.pop_front() else {
                break;
            };
            if in_view.contains(old.as_str()) {
                kept.push_back(old);
            } else {
                evicted.push(old);
                surplus -= 1;
            }
        }
        for old in evicted {
            self.thumbs.remove(&old);
            self.thumbs_requested.remove(&old);
            thumbs::forget(&old, cover);
        }
        kept.append(&mut self.thumbs_order);
        self.thumbs_order = kept;
    }

    /// Throws every thumbnail away, in the shape `cover` names.
    pub fn clear_thumbnails(&mut self, cover: bool) {
        for path in self.thumbs.keys() {
            thumbs::forget(path, cover);
        }
        self.thumbs.clear();
        self.thumbs_requested.clear();
        self.thumbs_order.clear();
    }
}

#[cfg(test)]
mod thumbnail_tests {
    use super::*;

    fn state_with_rows(count: usize) -> ToolState {
        ToolState {
            rows: (0..count)
                .map(|index| Row::file(format!("/p/{index}.png"), format!("{index}.png"), "/p".to_owned()))
                .collect(),
            ..ToolState::default()
        }
    }

    #[test]
    fn the_oldest_thumbnails_out_of_view_are_dropped_over_the_limit() {
        let count = thumbs::CACHE_LIMIT + 10;
        let mut state = state_with_rows(count);
        state.visible_rows = vec![0];
        for index in 0..count {
            state.store_thumbnail(format!("/p/{index}.png"), format!("s{index}"), true);
        }
        assert_eq!(state.thumbs.len(), thumbs::CACHE_LIMIT);
        assert!(state.thumbs.contains_key("/p/0.png"), "a row in view is kept");
        assert!(!state.thumbs.contains_key("/p/1.png"));
        assert!(state.thumbs.contains_key(&format!("/p/{}.png", count - 1)));
        assert_eq!(state.thumbs_order.len(), state.thumbs.len());
    }

    #[test]
    fn clearing_forgets_what_was_asked_for() {
        let mut state = state_with_rows(2);
        state.thumbs_requested.insert("/p/0.png".to_owned());
        state.store_thumbnail("/p/0.png".to_owned(), "s".to_owned(), false);
        state.clear_thumbnails(false);
        assert!(state.thumbs.is_empty() && state.thumbs_requested.is_empty() && state.thumbs_order.is_empty());
    }
}
