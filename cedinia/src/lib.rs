//! Cedinia, the touch frontend of Czkawka, on zelazo: a phone-sized application with the tools, the directories and
//! the settings, scanning with `czkawka_core`. It runs on Android (`android_main`) and on a desktop (`--mock` is safe).

pub mod access;
#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
mod android_log;
mod back;
pub mod backend;
mod bundled_font;
mod cache;
pub mod capture;
mod cli;
pub mod compare;
pub mod data;
#[cfg(not(target_os = "android"))]
mod desktop;
pub mod diff;
pub mod dircheck;
mod dirs;
mod disk;
pub mod edit_caret;
mod edit_menu;
pub mod i18n;
pub mod keys;
#[cfg(any(target_os = "android", test))]
mod log_filter;
mod logs;
mod look;
mod media;
mod mock;
mod msg;
mod open;
#[cfg(target_os = "android")]
mod open_android;
mod options;
pub mod removal;
mod rename;
mod scan;
mod search;
pub mod selection;

mod state;
mod store;
mod thumb_cache;
mod thumbs;
mod update;
mod views;
mod volumes;
mod wake_lock;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

#[cfg(target_os = "android")]
use android::{enable_notifications, request_files_access};
pub use cli::{USAGE, harness, run};
#[cfg(not(target_os = "android"))]
use desktop::{enable_notifications, files_access, notifications_enabled, request_files_access};
pub use msg::Msg;
pub use options::{BIG_FILES_COUNTS, BrokenType, Choice, Choices, HASH_SIZES};
pub use search::{SearchOption, SearchSort};
pub use state::{
    Clear, DirsPopup, FilterField, Link, MAX_SIZES, MIN_SIZES, PathList, Phase, Setting, SettingsTab, ToolState,
};
pub use store::Prefs;
pub use volumes::{Volume, VolumeKind};
use zelazo::{
    app::{App, Element, Key, Task, ViewCx, WindowState},
    ir::{Dimension, FlexDirection, LayoutStyle, Size},
};

use crate::{
    data::Tool,
    i18n::{ids, tr},
    scan::Outcome,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
const HIDDEN_PATTERNS: [&str; 2] = ["*/.*", "*/.*/*"];
const NOTIFICATION_TITLE: &str = "Cedinia";
const ANDROID_ROOT: &str = "/sdcard";
const NAME_ALLOWED_PUNCTUATION: [char; 4] = ['_', '-', ' ', '.'];

/// Where the data comes from: the disk, or made-up results that touch nothing (tests, pictures, trying every button).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Real,
    Mock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    Tool(Tool),
    Directories,
    Settings,
}

pub struct Cedinia {
    pub source: Source,
    pub screen: Screen,
    /// What is kept between runs: the directories and the settings.
    pub prefs: Prefs,
    pub path_input: String,
    pub path_enter_error: bool,
    /// The panel open above the buttons of the directories screen.
    pub dirs_popup: Option<DirsPopup>,
    /// The list a path typed in the edit popup is added to, while that popup is open.
    pub path_edit: Option<PathList>,
    pub settings_tab: SettingsTab,
    /// Whether the pictures of a similar images scan are shown as tiles instead of a list.
    pub gallery: bool,
    /// The compare view of two pictures of a group, when open.
    pub compare: Option<compare::Compare>,
    /// The difference picture of the compare view, once made.
    pub diff: Option<diff::Diff>,
    /// Whether the sheet with the languages is open.
    pub choosing_language: bool,
    /// The storage volumes of the directories screen.
    pub volumes: Vec<Volume>,
    /// A problem to show on the directories screen (no chooser installed).
    pub notice: Option<String>,
    /// Whether the window has the focus, for the notifications that only a background app shows.
    pub focused: bool,
    /// The popup with the licenses of the dependencies is open.
    pub licenses: bool,
    pub confirming: Option<Tool>,
    /// What the open delete question of File search covers: counted once when it opens, not by every view (a walk of
    /// every entry of the table).
    pub(crate) delete_summary: Option<search::RemovalSummary>,
    /// The path and name of the disk usage entry whose deletion waits for a yes.
    pub confirming_disk: Option<(String, String)>,
    /// The failures of the last delete, rename or clean, shown in a dialog until it is dismissed.
    pub failures: Vec<String>,
    /// The delete, rename or clean that runs on a worker, behind the modal progress dialog.
    pub batch: Option<Batch>,
    /// The tool whose fix (rename, clean tags) waits for a yes.
    pub confirming_fix: Option<Tool>,
    /// The tool whose selection sheet is open.
    pub selecting: Option<Tool>,
    /// The tool whose deselection sheet is open.
    pub deselecting: Option<Tool>,
    /// The row (tool and index) whose sheet with the open actions is shown.
    pub menu: Option<(Tool, usize)>,
    /// The key of the text field whose cut, copy and paste sheet is open.
    pub edit_menu: Option<String>,
    /// The field whose toolbar the last press closed and when, so the lift of that same tap does not open it again.
    pub edit_menu_pressed_away: Option<(String, std::time::Instant)>,
    /// The previews of pictures made for the row sheet, by path.
    pub previews: HashMap<String, thumbs::Preview>,
    /// The text of the rename field of the row sheet.
    pub rename_input: String,
    /// The tool of the second place of the bottom bar: the last one opened, none before the first.
    pub last_tool: Option<Tool>,
    /// Whether the app may read all files; `None` where there is nothing to ask (a desktop, the mock).
    pub files_access: Option<bool>,
    /// The file access test of the info tab.
    pub access_test: access::AccessTest,
    access_stop: Arc<AtomicBool>,
    /// The popup that analyzes the chosen folders; `None` while closed.
    pub dir_check: Option<dircheck::DirCheck>,
    /// The tool whose line was the last status message; Home, Directories and Settings keep showing it (as in Cedinia).
    pub status_tool: Option<Tool>,
    dir_check_stop: Arc<AtomicBool>,
    /// The result of the last log export: the folder or the error; shown in a dialog until dismissed.
    pub log_export: Option<Result<String, String>>,
    pub log_exporting: bool,
    /// The cache the open confirmation would clear.
    pub confirm_clear: Option<Clear>,
    /// The startup question about the all-files permission (Android, when it is missing).
    pub permission_popup: bool,
    /// The bytes of the cache of earlier scans, once measured.
    pub cache_bytes: Option<u64>,
    /// The bytes of the thumbnails on disk, once measured.
    pub thumbnail_bytes: Option<u64>,
    /// Whether the system lets the app show notifications; `None` where there is nothing to ask.
    pub notifications_enabled: Option<bool>,
    /// Where the directories and the settings are saved; `None` for the mock and for tests.
    store: Option<PathBuf>,
    scans: HashMap<Tool, ToolState>,
    scan_counter: u64,
    /// How many results a made-up scan finds; 0 for the small sample.
    pub mock_results: usize,
}

fn split_list(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

/// A removal or fix in flight: the items done, the total and the flag that stops it.
#[derive(Clone, Debug)]
pub struct Batch {
    pub done: usize,
    pub total: usize,
    pub stop: Arc<AtomicBool>,
}

pub(crate) fn default_root() -> String {
    if cfg!(target_os = "android") {
        ANDROID_ROOT.to_owned()
    } else {
        std::env::var("HOME").unwrap_or_else(|_| "/".to_owned())
    }
}

impl Cedinia {
    pub fn new(source: Source) -> Self {
        Self {
            source,
            screen: Screen::Home,
            prefs: Prefs::default(),
            path_input: String::new(),
            path_enter_error: false,
            dirs_popup: None,
            path_edit: None,
            settings_tab: SettingsTab::General,
            choosing_language: false,
            gallery: true,
            compare: None,
            diff: None,
            volumes: Vec::new(),
            notice: None,
            focused: true,
            licenses: false,
            confirming: None,
            delete_summary: None,
            confirming_disk: None,
            confirming_fix: None,
            failures: Vec::new(),
            batch: None,
            selecting: None,
            deselecting: None,
            menu: None,
            edit_menu: None,
            edit_menu_pressed_away: None,
            rename_input: String::new(),
            previews: HashMap::new(),
            last_tool: None,
            files_access: None,
            notifications_enabled: None,
            cache_bytes: None,
            thumbnail_bytes: None,
            log_export: None,
            log_exporting: false,
            confirm_clear: None,
            permission_popup: false,
            access_test: access::AccessTest::default(),
            access_stop: Arc::new(AtomicBool::new(false)),
            dir_check: None,
            status_tool: None,
            dir_check_stop: Arc::new(AtomicBool::new(false)),
            store: None,
            scans: HashMap::new(),
            scan_counter: 0,
            mock_results: 0,
        }
    }

    pub fn real() -> Self {
        Self::new(Source::Real)
    }

    /// The real source with the directories and the settings of the last run, saved after every change.
    pub fn persistent() -> Self {
        let mut app = Self::real().with_store(store::default_path());
        app.files_access = app.query_files_access();
        app.permission_popup = app.files_access == Some(false);
        std::thread::spawn(thumb_cache::remove_old);
        app
    }

    /// Loads the saved state from `path` (when there is one) and keeps saving there.
    pub fn with_store(mut self, path: Option<PathBuf>) -> Self {
        if let Some(path) = &path {
            self.prefs = store::load(path);
        }
        let first_start = self.prefs.language.is_empty();
        if first_start && path.is_some() {
            self.prefs.language = i18n::system_language().to_owned();
        }
        if path.is_some() {
            self.apply_language();
        }
        self.store = path;
        if first_start {
            self.save();
        }
        self
    }

    /// The language of the texts: the saved choice, or the one of the system.
    pub fn language_tag(&self) -> &str {
        if self.prefs.language.is_empty() {
            i18n::system_language()
        } else {
            &self.prefs.language
        }
    }

    fn apply_language(&self) {
        i18n::set_language(self.language_tag());
    }

    pub fn store_path(&self) -> Option<&Path> {
        self.store.as_deref()
    }

    fn save(&self) {
        let Some(path) = &self.store else {
            return;
        };
        if let Err(error) = store::save(path, &self.prefs) {
            log::warn!("cannot save the settings to {path:?}: {error}");
        }
    }

    pub fn mock() -> Self {
        Self::new(Source::Mock)
    }

    pub fn scan_state(&self, tool: Tool) -> Option<&ToolState> {
        self.scans.get(&tool)
    }

    pub fn paths(&self, which: PathList) -> &[String] {
        match which {
            PathList::Included => &self.prefs.included,
            PathList::Excluded => &self.prefs.excluded,
        }
    }

    pub fn setting(&self, setting: Setting) -> bool {
        match setting {
            Setting::UseCache => self.prefs.use_cache,
            Setting::Recursive => self.prefs.recursive,
            Setting::DarkTheme => self.prefs.dark,
            Setting::IgnoreHidden => self.prefs.ignore_hidden,
            Setting::Notify => self.prefs.notify,
            Setting::NotifyOnlyBackground => self.prefs.notify_only_background,
            Setting::IgnoreSameSize => self.prefs.ignore_same_size,
            Setting::IgnoreSameResolution => self.prefs.ignore_same_resolution,
            Setting::NameUppercaseExt => self.prefs.name_uppercase_ext,
            Setting::NameEmoji => self.prefs.name_emoji,
            Setting::NameSpaces => self.prefs.name_spaces,
            Setting::NameNonAscii => self.prefs.name_non_ascii,
            Setting::NameDuplicated => self.prefs.name_duplicated,
            Setting::MusicTitle => self.prefs.music_title,
            Setting::MusicArtist => self.prefs.music_artist,
            Setting::MusicYear => self.prefs.music_year,
            Setting::MusicLength => self.prefs.music_length,
            Setting::MusicGenre => self.prefs.music_genre,
            Setting::MusicBitrate => self.prefs.music_bitrate,
            Setting::MusicApproximate => self.prefs.music_approximate,
            Setting::AccurateCategories => self.prefs.accurate_categories,
            Setting::IgnoreExcludedItems => self.prefs.ignore_excluded_items,
            Setting::GalleryCover => self.prefs.gallery_cover,
            Setting::Broken(kind) => self.prefs.broken.get(kind),
        }
    }

    /// A finished scan of the made-up results, at once: what a picture or a test starts from.
    pub fn finish_mock_scan(&mut self, tool: Tool) {
        self.finish_scan(tool, mock::scan(tool, self.mock_results), Source::Mock);
    }

    /// A finished scan with the `output` given, at once: what the profile of a very long list starts from.
    pub fn finish_scan_with(&mut self, tool: Tool, output: backend::ScanOutput) {
        self.finish_scan(tool, output, Source::Mock);
    }

    /// A finished scan of the real backend over the included folders, at once: pictures of a real run.
    pub fn finish_real_scan(&mut self, tool: Tool) {
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let output = backend::scan(&self.request(tool), &stop, &|_| {});
        self.source = Source::Real;
        self.finish_scan(tool, output, Source::Real);
    }

    fn finish_scan(&mut self, tool: Tool, output: backend::ScanOutput, source: Source) {
        let mut state = ToolState {
            phase: Phase::Done,
            rows: output.rows,
            summary: output.summary,
            disk: output.disk,
            search: output.search,
            ..ToolState::default()
        };
        state.show_directory();
        if tool.compares_resolutions() {
            state.thumbs = thumbs::wanted(&state.rows, 0..state.rows.len())
                .into_iter()
                .take(thumbs::INITIAL)
                .filter_map(|path| thumbs::make(source, &path, self.prefs.gallery_cover).map(|source| (path, source)))
                .collect();
        }
        self.scans.insert(tool, state);
    }
}

impl App for Cedinia {
    type Msg = Msg;

    fn window_changed(&self, window: &WindowState) -> Option<Msg> {
        Some(Msg::Window(*window))
    }

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        let _handled = capture::handling(&msg, matches!(msg, Msg::Progress(..)));
        if matches!(msg, Msg::Filter(..) | Msg::PathInput(_) | Msg::SearchText(_)) {
            self.edit_menu = None;
        }
        let persisted = matches!(
            msg,
            Msg::AddPath(_)
                | Msg::RemovePath(..)
                | Msg::ToggleReferenced(_)
                | Msg::ToggleVolume(..)
                | Msg::Picked(..)
                | Msg::Flip(_)
                | Msg::Language(_)
                | Msg::MinSize(_)
                | Msg::MaxSize(_)
                | Msg::FilterCommit(..)
                | Msg::Pick(..)
                | Msg::Resized(..)
                // A field still being edited is saved when the app leaves the screen: the system may kill it there.
                | Msg::Focus(false)
        );
        let task = self.apply(msg);
        if persisted {
            self.save();
        }
        task
    }

    fn view(&self, cx: &ViewCx) -> Element<Msg> {
        self.render(cx)
    }
}

impl Cedinia {
    fn window_changed_update(&mut self, window: &WindowState) -> Task<Msg> {
        let size = (window.width.round() as u32, window.height.round() as u32);
        let resized = self.store.is_some() && size.0 > 0 && self.prefs.window != Some(size);
        let resize = if resized {
            self.update(Msg::Resized(size.0, size.1))
        } else {
            Task::none()
        };
        let focus = if window.focused == self.focused {
            Task::none()
        } else {
            self.update(Msg::Focus(window.focused))
        };
        Task::batch([resize, focus])
    }

    fn tool_nav_item(&self) -> look::NavItem<Msg> {
        let tool = self.last_tool.unwrap_or(Tool::DuplicateFiles);
        let (icon, ..) = views::tool_style(tool);
        let (label, screen) = (tool.name(), Screen::Tool(tool));
        look::NavItem {
            key: keys::NAV_TOOL.to_owned(),
            label,
            icon,
            active: matches!(self.screen, Screen::Tool(_)),
            msg: Msg::Show(screen),
        }
    }

    /// Everything under the compare view; while that is open none of it is built, laid out or painted.
    fn underlay(&self, cx: &ViewCx, mut root: Element<Msg>) -> Element<Msg> {
        let (title, status) = self.heading();
        let body = match self.screen {
            Screen::Home => views::home(cx),
            Screen::Tool(tool) => views::tool(self, cx, tool),
            Screen::Directories => views::directories(self, cx),
            Screen::Settings => views::settings(self, cx),
        };
        let item = |key: &str, label: &str, icon: look::Icon, screen: Screen, active: bool| look::NavItem {
            key: key.to_owned(),
            label: label.to_owned(),
            icon,
            active,
            msg: Msg::Show(screen),
        };
        let nav = look::nav_bar(
            cx,
            vec![
                item(
                    keys::NAV_TOOLS,
                    &tr(ids::SETTINGS_TAB_TOOLS),
                    look::Icon::NavHome,
                    Screen::Home,
                    self.screen == Screen::Home,
                ),
                self.tool_nav_item(),
                item(
                    keys::NAV_DIRECTORIES,
                    &tr(ids::NAV_DIRS),
                    look::Icon::NavFolder,
                    Screen::Directories,
                    self.screen == Screen::Directories,
                ),
                item(
                    keys::NAV_SETTINGS,
                    &tr(ids::NAV_SETTINGS),
                    look::Icon::NavMore,
                    Screen::Settings,
                    self.screen == Screen::Settings,
                ),
            ],
        );
        root = root.child(look::top_bar(cx, &title, &status));
        if let Some((tool, state)) = self.scanning_state() {
            root = root.child(views::scan_strip(tool, state));
        }
        root = root.child(body);
        if let Some(check) = self.dir_check {
            root = root.child(views::dir_check_dialog(check));
        }
        root = root.child(nav);
        if let Some(tool) = self.selecting {
            root = root.child(views::selection_sheet(tool));
        }
        if let Some(tool) = self.deselecting {
            root = root.child(views::deselection_sheet(tool));
        }
        if let Some((tool, index)) = self.menu {
            root = root.child(views::row_menu(self, tool, index));
        }
        root
    }

    fn render(&self, cx: &ViewCx) -> Element<Msg> {
        let mut root = Element::container("root").layout(LayoutStyle {
            direction: FlexDirection::Column,
            size: Size {
                width: Dimension::Percent(100.0),
                height: Dimension::Percent(100.0),
            },
            ..LayoutStyle::default()
        });
        if self.compare.is_none() {
            root = self.underlay(cx, root);
        }
        if let Some(compare) = self.compare {
            root = root.child(views::compare(self, cx, compare));
        }
        if let Some(tool) = self.confirming {
            root = root.child(views::delete_dialog(self, tool));
        }
        if let Some((_, name)) = &self.confirming_disk {
            root = root.child(views::disk_delete_dialog(name));
        }
        if let Some(tool) = self.confirming_fix {
            root = root.child(views::fix_dialog(self, tool));
        }
        if let Some(batch) = &self.batch {
            root = root.child(views::batch_dialog(batch));
        }
        if self.scan_stopping() {
            root = root.child(views::stopping_dialog());
        }
        if !self.failures.is_empty() {
            root = root.child(views::failures_dialog(&self.failures));
        }
        if self.permission_popup {
            root = root.child(views::permission_dialog());
        }
        if let Some(what) = self.confirm_clear {
            root = root.child(views::clear_dialog(what));
        }
        if let access::AccessTest::Done(report) = self.access_test {
            root = root.child(views::access_dialog(report));
        }
        if let Some(result) = &self.log_export {
            root = root.child(views::logs_dialog(result));
        }
        if self.licenses {
            root = root.child(views::licenses_popup());
        }
        // Last in the tree, so that an open modal layer does not hide it.
        root.child(
            Element::container(keys::BACK_SHORTCUT).on_shortcut(|key, _| (key == Key::Escape).then_some(Msg::Back)),
        )
    }
}

impl Cedinia {
    /// Hands the path of a row to the system; a failure stays in the sheet, a success closes it.
    fn open_row(&mut self, tool: Tool, index: usize, open: fn(&str) -> Result<(), String>) {
        let Some(row) = self.scan_state(tool).and_then(|state| state.rows.get(index)) else {
            return;
        };
        match open(&row.path) {
            Ok(()) => self.menu = None,
            Err(error) => self.notice = Some(error),
        }
    }

    fn status_line(&self) -> String {
        self.status_tool
            .and_then(|tool| self.scan_state(tool))
            .map(state::ToolState::note)
            .filter(|note| !note.is_empty())
            .unwrap_or_else(|| tr(ids::STATUS_READY))
    }

    /// The title and the status line of the top bar.
    pub fn heading(&self) -> (String, String) {
        match self.screen {
            Screen::Home => ("Cedinia".to_owned(), self.status_line()),
            Screen::Tool(tool) => (
                tool.name(),
                self.scan_state(tool).map_or_else(String::new, state::ToolState::note),
            ),
            Screen::Directories => (tr(ids::TOOL_DIRECTORIES), self.status_line()),
            Screen::Settings => (tr(ids::TOOL_SETTINGS), self.status_line()),
        }
    }
}
