//! Krokiet, the desktop front end of czkawka, built on zelazo. See `docs/ARCHITECTURE.md`.

mod about;
mod actions;
pub mod backend;
pub mod base_config;
mod bottom;
mod bundled_font;
mod cache_info;
pub mod capture;
mod changes;
mod chooser;
mod clean_cache;
mod cli;
mod compare;
mod compare_images;
mod compare_view;
mod confirm;
mod confirm_actions;
mod custom_select;
mod custom_state;
pub mod data;
pub mod diagnostic;
mod dialogs;
mod disk_cache;
mod disk_detail;
mod disk_extensions;
mod disk_hover;
mod disk_menu;
mod disk_raster;
mod disk_realistic;
mod disk_rings;
mod disk_select;
mod disk_toolbar;
pub mod disk_tree;
pub mod disk_usage;
pub mod file_search;
mod file_search_job;
mod gallery;
mod gallery_tables;
mod help;
mod help_content;
mod host;
pub mod krokiet_config;
mod left_panel;
pub mod logging;
mod messages;
mod notifications;
mod optimize_dialog;
pub mod options;
pub mod persist;
mod pictures;
pub mod popups;
mod preset_list;
mod presets;
mod preview;
mod preview_crop;
mod real_scan;
pub mod reaper;
mod references_dialog;
mod rename_file;
mod repair_dialog;
mod results;
mod running;
mod samples;
pub mod scan;
pub mod scope;
mod scope_popup;
mod scope_sync;
pub mod scope_ui;
pub mod selection;
pub mod settings;
mod settings_search;
mod settings_sections;
mod startup;
pub mod states;
mod system_language;
pub mod tile_path;
mod tool_options;
mod tool_settings;
mod types;
mod video_presets;
pub mod widgets;

use std::collections::HashMap;

pub use cli::{USAGE, harness, run, still};
pub use compare::{CompareMsg, View as CompareView};
pub use gallery::PAGES as GALLERY_PAGES;
pub use presets::PresetAction;
pub use types::*;
pub use zelazo::shell::cli::CliError;
use zelazo::{
    app::{App, Element, Modifiers, Task, ViewCx, WindowPlacement, WindowState},
    ir::{Align, Dimension, Edges, FlexDirection, LayoutStyle, Size},
    theme::Theme,
};

use crate::{
    data::{Row, Tool},
    widgets::navigation::Navigation,
};

/// The Wayland app id and X11 class: what `data/io.github.qarmin.krokiet.desktop` (`StartupWMClass`) matches.
pub const APP_ID: &str = "krokiet";
pub const VERSION: &str = "12.0.2";

/// Krokiet's look as it starts: dark.
pub fn theme() -> Theme {
    crate::widgets::theme(true)
}

/// Set by the command line before a window opens: closing it ends the process without dropping the state.
pub static EXIT_AFTER_CLOSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Where the results come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataSource {
    /// Scans of `czkawka_core`, actions on the disk.
    Real,
    /// Made-up results; nothing on disk is ever touched.
    Mock,
}

/// The tool, the number of rows and the change counter a cached count belongs to.
pub(crate) type RowsKey = (u64, Tool, usize);

pub struct Krokiet {
    pub source: DataSource,
    pub screen: Screen,
    /// The tool shown last, what the buttons act on while settings or about are open.
    pub tool: Tool,
    pub results: HashMap<Tool, Vec<Row>>,
    pub summary: String,
    pub bottom: Bottom,
    pub left_collapsed: bool,
    /// The page of the widget gallery when it replaces the application (`--gallery`).
    pub gallery: Option<usize>,
    pub included: Vec<PathEntry>,
    pub excluded: Vec<PathEntry>,
    pub messages: Vec<String>,
    pub popup: Option<Popup>,
    pub settings: SettingsState,
    /// The scan under way, if one is.
    pub scans: HashMap<Tool, scan::Progress>,
    /// The delete, move, link, rename, optimize or EXIF action under way, if one is.
    pub action: Option<backend::action_run::ActionRun>,
    pub action_tool: Tool,
    pub chooser_open: bool,
    /// How many camera profiles the Find references popup shows as remembered.
    pub reference_profiles: usize,
    /// The result of the last search of the Find references popup.
    pub reference_note: String,
    pub cache_clean: clean_cache::CacheClean,
    pub diagnostic: diagnostic::Diagnostic,
    /// The picture beside the results of Duplicate Files and Similar Images.
    pub preview: preview::ImagePreview,
    /// Tools whose scan ended while another tool was shown: their tab is lit until it is opened.
    pub unseen: std::collections::HashSet<Tool>,
    pub scan_counter: u64,
    /// The summary line and the messages of the tools that are not shown now.
    pub parked: HashMap<Tool, (String, Vec<String>)>,
    /// What writes the results of each tool's last real scan in the files of `czkawka_core`.
    pub savers: HashMap<Tool, backend::Saver>,
    pub disk: disk_usage::DiskState,
    pub file_search: file_search::FileSearchState,
    pub manual_draft: String,
    pub scope_ui: scope_ui::ScopeUi,
    /// The folder the system chooser returned for Move, shown in its confirmation.
    pub move_target: Option<String>,
    /// The command line asked for a scan at start (`--scan`) and to close when it ends (`--exit`).
    pub start_scan: bool,
    pub exit_after_scan: bool,
    /// How many duplicates a scan finds: 0 for the small sample of the screenshots, else generated ones.
    pub mock_results: usize,
    /// The mock measures a big made-up home (tens of thousands of files, terabytes) instead of the small sample.
    pub mock_realistic: bool,
    pub nav: Navigation,
    pub help: crate::widgets::help::HelpState,
    pub columns: results::Columns,
    pub messages_view: messages::MessagesView,
    pub custom: custom_select::CustomSelect,
    pub(crate) custom_focus_frame: Option<custom_select::FocusFrame>,
    pub compare_state: Option<compare::CompareState>,
    pub(crate) compare_images: compare_images::CompareImages,
    /// Bumped whenever the rows may change, so the counts below are made once per change and not for every message.
    rows_epoch: u64,
    checked_count: std::cell::Cell<Option<(RowsKey, usize)>>,
    /// The size of the window in units of layout, once it is known.
    pub window: Option<(u32, u32)>,
    /// The zoom the window was last asked for.
    applied_zoom: f32,
}

#[cfg(unix)]
const FILE_SYSTEM_ROOT: &str = "/";
#[cfg(not(unix))]
const FILE_SYSTEM_ROOT: &str = "C:\\";

fn default_included(source: DataSource) -> Vec<PathEntry> {
    if source != DataSource::Real {
        return vec![PathEntry::new(data::HOME)];
    }
    let start = std::env::current_dir().ok().or_else(std::env::home_dir).map_or_else(
        || FILE_SYSTEM_ROOT.to_owned(),
        |path| path.to_string_lossy().into_owned(),
    );
    vec![PathEntry::new(&start)]
}

fn default_excluded(source: DataSource) -> Vec<PathEntry> {
    const MOCK: [&str; 5] = ["/dev", "/proc", "/snap", "/sys", "/run"];
    let paths: &[&str] = if source == DataSource::Real {
        czkawka_core::common::items::DEFAULT_EXCLUDED_DIRECTORIES
    } else {
        &MOCK
    };
    let mut entries: Vec<PathEntry> = paths.iter().map(|path| PathEntry::new(path)).collect();
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    entries
}

impl Krokiet {
    /// Scans the disk with `czkawka_core`, starting with the user's home directory.
    pub fn real() -> Self {
        let mut app = Self::with_source(DataSource::Real);
        app.included = std::env::home_dir()
            .map(|home| PathEntry::new(&home.to_string_lossy()))
            .into_iter()
            .collect();
        app
    }

    /// The real application with the settings of the startup preset (Krokiet's `default_preset`, else the first) as the last run saved them.
    pub fn real_with_saved_settings() -> Self {
        let mut app = Self::real();
        persist::restore_names(&mut app.settings);
        base_config::load_preset_list(&mut app.settings);
        let preset = app.settings.presets.default;
        app.settings.choices.insert(options::Combo::Preset, preset);
        app.custom.save_restore = krokiet_config::saved_custom_select_restore(preset);
        let loaded_preset = persist::load(&mut app.settings, preset);
        if matches!(loaded_preset, Ok(false)) {
            app.settings
                .choices
                .insert(options::Combo::Language, system_language::index());
        }
        let had_sets = base_config::has_folder_sets();
        base_config::load(&mut app.settings);
        match loaded_preset {
            Ok(_) => {
                app.scope_after_load((!had_sets).then_some(preset));
                if app
                    .settings
                    .is_on(options::Switch::General(options::General::LoadTabSizes))
                {
                    app.columns.import(&app.settings.tab_widths);
                    app.columns.import_locks(&app.settings.tab_locks);
                }
            }
            Err(error) => app.messages.push(error),
        }
        app.settings.mark_clean();
        if app
            .settings
            .is_on(options::Switch::Tools(options::ToolOption::ClearUnusedThumbnails))
        {
            cache_info::clear_unused_thumbnails_in_background();
        }
        app
    }

    /// Made-up results, the same on every run.
    pub fn mock() -> Self {
        Self::with_source(DataSource::Mock)
    }

    fn with_source(source: DataSource) -> Self {
        let mut app = Self::bare(source);
        app.scope_seed_default();
        app.settings.mark_clean();
        app
    }

    fn bare(source: DataSource) -> Self {
        Self {
            source,
            screen: Screen::Tool(Tool::DuplicateFiles),
            tool: Tool::DuplicateFiles,
            results: HashMap::new(),
            summary: String::new(),
            bottom: Bottom::Directories,
            left_collapsed: false,
            gallery: None,
            included: default_included(source),
            excluded: default_excluded(source),
            messages: Vec::new(),
            popup: None,
            settings: SettingsState::default(),
            scans: HashMap::new(),
            action: None,
            action_tool: Tool::DuplicateFiles,
            chooser_open: false,
            reference_profiles: 0,
            reference_note: String::new(),
            cache_clean: clean_cache::CacheClean::default(),
            diagnostic: diagnostic::Diagnostic::default(),
            preview: preview::ImagePreview::default(),
            unseen: std::collections::HashSet::new(),
            scan_counter: 0,
            parked: HashMap::new(),
            savers: HashMap::new(),
            mock_results: 0,
            mock_realistic: false,
            disk: disk_usage::DiskState::default(),
            file_search: file_search::FileSearchState::default(),
            manual_draft: String::new(),
            scope_ui: scope_ui::ScopeUi::default(),
            move_target: None,
            start_scan: false,
            exit_after_scan: false,
            nav: Navigation::default(),
            help: crate::widgets::help::HelpState::default(),
            columns: results::Columns::default(),
            messages_view: messages::MessagesView::default(),
            custom: custom_select::CustomSelect::default(),
            custom_focus_frame: None,
            compare_state: None,
            compare_images: compare_images::CompareImages::default(),
            rows_epoch: 0,
            checked_count: std::cell::Cell::new(None),
            window: None,
            applied_zoom: 1.0,
        }
    }

    /// The rows of the tool shown, empty before its first scan.
    /// The scan of the tool shown, if one runs.
    pub fn scanning(&self) -> Option<&scan::Progress> {
        self.scans.get(&self.tool)
    }

    pub fn rows(&self) -> &[Row] {
        self.results.get(&self.tool).map_or(&[], Vec::as_slice)
    }

    fn rows_mut(&mut self) -> Option<&mut Vec<Row>> {
        self.rows_epoch += 1;
        self.results.get_mut(&self.tool)
    }

    /// Replaces the rows of `tool`, giving back the old ones.
    pub(crate) fn put_rows(&mut self, tool: Tool, rows: Vec<Row>) -> Option<Vec<Row>> {
        self.rows_epoch += 1;
        self.results.insert(tool, rows)
    }

    /// What the cached counts of the rows were made for.
    pub(crate) fn rows_key(&self) -> RowsKey {
        (self.rows_epoch, self.tool, self.rows().len())
    }

    /// How many rows are checked; counted once after a change, not for every frame of a million rows.
    pub fn checked(&self) -> usize {
        let key = self.rows_key();
        if let Some((made_for, count)) = self.checked_count.get()
            && made_for == key
        {
            return count;
        }
        let count = self.rows().iter().filter(|row| row.checked).count();
        self.checked_count.set(Some((key, count)));
        count
    }

    /// Runs the whole made-up scan at once: what pictures and tests start from.
    pub fn scan_now(&mut self) {
        self.checked_count.set(None);
        self.scans.clear();
        self.finish_scan(self.tool);
    }

    fn finish_scan(&mut self, tool: Tool) {
        if tool == Tool::FileSearch {
            let table = if self.mock_realistic {
                disk_realistic::table(&disk_realistic::home())
            } else if self.mock_results > 0 {
                file_search::many_table(self.mock_results)
            } else {
                file_search::sample_table()
            };
            self.summary = file_search::mock_summary(&table);
            self.set_file_search_table_now(&table);
            self.messages = Vec::new();
            return;
        }
        if tool == Tool::DiskUsage {
            let tree = if self.mock_realistic {
                disk_realistic::home()
            } else if self.mock_results > 0 {
                disk_tree::many(self.mock_results)
            } else {
                disk_tree::sample()
            };
            self.summary = if self.mock_realistic {
                disk_realistic::summary(&tree)
            } else if self.mock_results > 0 {
                format!(
                    "Measured {} files in 20ms, {} in total",
                    tree.file_count(),
                    backend::cells::size(tree.size)
                )
            } else {
                data::summary(tool, &[])
            };
            self.disk.tree = Some(tree);
            self.disk.zoom.clear();
            self.disk.selected = None;
            self.disk.menu = None;
            return;
        }
        let rows = if self.mock_results > 0 {
            data::many_rows(tool, self.mock_results)
        } else {
            data::results(tool)
        };
        self.messages = vec![
            "Properly loaded 8 cache entries.".to_owned(),
            "Properly saved to file 8 cache entries.".to_owned(),
        ];
        self.summary = data::summary(tool, &rows);
        self.put_rows(tool, rows);
        self.nav = Navigation::default();
    }
}

impl App for Krokiet {
    type Msg = Msg;

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        let described = capture::describe(&msg, matches!(msg, Msg::ScanProgress(..)));
        let started = std::time::Instant::now();
        let window_ready = matches!(msg, Msg::WindowResized(..));
        let task = self.handle(msg);
        let task = Task::batch([task, self.preview_sync()]);
        if let Some(text) = described {
            capture::message(&text, started.elapsed());
        }
        self.messages_view.sync(&self.messages);
        if window_ready && self.start_scan {
            return Task::batch([task, self.startup_task()]);
        }
        task
    }

    fn window_changed(&self, window: &WindowState) -> Option<Msg> {
        (window.width > 0.0).then(|| Msg::WindowResized(window.width.round() as u32, window.height.round() as u32))
    }

    fn on_close(&mut self, _window: Option<WindowPlacement>) {
        self.save_on_close();
        // Everything is saved: the system frees the memory of millions of results at once, dropping them one by one
        // keeps the closed window's process around for seconds.
        if EXIT_AFTER_CLOSE.load(std::sync::atomic::Ordering::Relaxed) {
            notifications::wait_for_pending();
            std::process::exit(0);
        }
    }

    fn view(&self, cx: &ViewCx) -> Element<Msg> {
        crate::widgets::i18n::set_language(self.settings.chosen_index(options::Combo::Language));
        self.page(cx)
    }
}

impl Krokiet {
    fn handle(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Show(screen) => {
                self.screen = screen;
                if let Screen::Tool(tool) = screen
                    && tool != self.tool
                {
                    let leaving = (std::mem::take(&mut self.summary), std::mem::take(&mut self.messages));
                    self.parked.insert(self.tool, leaving);
                    let (summary, messages) = self.parked.remove(&tool).unwrap_or_default();
                    (self.summary, self.messages) = (summary, messages);
                    self.scope_switch_tool(tool);
                    self.nav = Navigation::default();
                }
                if let Screen::Tool(tool) = screen {
                    self.unseen.remove(&tool);
                }
            }
            Msg::ToggleLeftPanel => self.left_collapsed = !self.left_collapsed,
            Msg::Idle => {}
            Msg::ChooserAnswered(answer) => return self.chooser_answered(*answer),
            Msg::Scope(msg) => return self.scope_msg(msg),
            Msg::PresetList(msg) => return self.preset_list_msg(msg),
            Msg::GalleryPage(page) => self.gallery = Some(page.min(gallery::PAGES.len() - 1)),
            Msg::WindowResized(width, height) => return self.window_resized((width, height)),
            Msg::Section(section) => {
                self.settings.section = section;
                self.refresh_cache_info();
            }
            Msg::OpenFolder(which) => self.open_settings_folder(which),
            Msg::HelpSection(_) | Msg::HelpTab(_) | Msg::HelpTools => help::update(&mut self.help, &msg),
            Msg::SortColumn(index) => self.sort_column(index),
            Msg::Cleared(key, inner) => {
                let task = self.update(*inner);
                return Task::batch([task, Task::focus(key)]);
            }
            Msg::ResizeColumn(step) => self.resize_column(step),
            Msg::Diagnostic(msg) => return self.diagnostic_update(msg),
            Msg::PreviewSplit(dx, width) => self.preview.drag_splitter(dx, width),
            Msg::LockColumn(index, width) => self.lock_column(index, width),
            Msg::Switch(_)
            | Msg::SettingText(..)
            | Msg::ToggleCombo(_)
            | Msg::Choose(..)
            | Msg::Scale(_)
            | Msg::DiskLevels(_)
            | Msg::DiskZoom(_)
            | Msg::DiskToggle(_)
            | Msg::DiskType(..)
            | Msg::DiskHighlight(_)
            | Msg::DiskDetail(..)
            | Msg::EditPresetName
            | Msg::PresetNameDraft(_)
            | Msg::SavePresetName
            | Msg::Preset(_) => {
                let task = self.update_settings(&msg);
                return Task::batch([task, self.zoom_task()]);
            }
            Msg::Open(Popup::CustomSelect) => return self.update(Msg::Custom(custom_select::CustomMsg::Open)),
            Msg::Open(Popup::Move) if self.source == DataSource::Real && self.checked() > 0 => {
                return self.choose_task(|| {
                    Msg::MoveTargetChosen(
                        backend::files::choose("Choose the destination folder", true, false)
                            .map(|mut chosen| chosen.pop()),
                    )
                });
            }
            Msg::ChooseReferenceFolders | Msg::ChooseRepairPath(_) if self.source == DataSource::Mock => {
                self.messages
                    .push("The file chooser is not available in the mock".to_owned());
            }
            Msg::ChooseReferenceFolders => {
                return self.choose_task(|| {
                    Msg::ReferenceFoldersChosen(backend::files::choose(
                        "Choose folders with videos that play fine",
                        true,
                        true,
                    ))
                });
            }
            Msg::ReferenceFoldersChosen(chosen) => match chosen {
                Ok(folders) if !folders.is_empty() => return self.collect_references(folders),
                Ok(_) => {}
                Err(error) => self.messages.push(error),
            },
            Msg::ReferencesCollected(result) => self.finish_references(result),
            Msg::ClearReferences => self.clear_references(),
            Msg::ChooseRepairPath(which) => {
                return self.choose_task(move || {
                    Msg::RepairPathChosen(
                        which,
                        backend::files::choose(which.chooser_title(), which.directory(), false)
                            .map(|mut chosen| chosen.pop()),
                    )
                });
            }
            Msg::RepairPathChosen(which, chosen) => match chosen {
                Ok(Some(path)) => {
                    return self.update(Msg::SettingText(which.field(), path));
                }
                Ok(None) => {}
                Err(error) => self.messages.push(error),
            },
            Msg::MoveTargetChosen(chosen) => match chosen {
                Ok(Some(folder)) => {
                    self.move_target = Some(folder);
                    self.popup = Some(Popup::Move);
                }
                Ok(None) => {}
                Err(error) => self.messages.push(error),
            },
            Msg::Open(popup) => {
                if let Popup::Context { row, .. } = popup
                    && let Some(rows) = self.rows_mut()
                {
                    for (at, line) in rows.iter_mut().enumerate() {
                        line.selected = at == row && !line.header;
                    }
                }
                if popup == Popup::References && self.source == DataSource::Real {
                    czkawka_core::tools::file_repair::ProfileStore::ensure_loaded();
                    self.reference_profiles = czkawka_core::tools::file_repair::ProfileStore::stored_count();
                    self.reference_note.clear();
                }
                if popup == Popup::Help {
                    self.help = help::opened_for(self.screen);
                }
                if popup == Popup::Settings {
                    self.scope_flush();
                    self.scope_refresh_drafts();
                }
                self.popup = Some(popup);
            }
            Msg::ClosePopup => {
                if self.popup == Some(Popup::References) && self.action.is_some() {
                    self.stop_action();
                    return Task::none();
                }
                if matches!(self.cache_clean, clean_cache::CacheClean::Running(_)) {
                    return Task::none();
                }
                self.cache_clean = clean_cache::CacheClean::Asking;
                self.popup = match self.popup {
                    Some(Popup::CleanCache | Popup::DeletePreset) => Some(Popup::Settings),
                    Some(Popup::FolderSetName(_) | Popup::DeleteFolderSet) => self.scope_ui.return_to.take(),
                    _ => None,
                };
                if self.popup.is_none() {
                    self.scope_flush();
                }
            }
            Msg::ManualDraft(text) => self.manual_draft = text,
            Msg::Select(mode) => {
                let tool = self.tool;
                if let Some(rows) = self.rows_mut() {
                    selection::select(tool, rows, mode);
                }
                self.popup = None;
            }
            Msg::Sort(mode) => {
                let tool = self.tool;
                if let Some(rows) = self.rows_mut() {
                    selection::sort(tool, rows, mode);
                }
                self.popup = None;
            }
            Msg::Confirm => return self.confirm(),
            Msg::ActionTick => return self.action_tick(),
            Msg::CacheCleanTick => return self.clean_cache_tick(),
            Msg::CacheCleanStop => self.clean_cache_stop(),
            Msg::CacheCleaned(report) => self.clean_cache_done(report),
            Msg::ActionDone(removal, outcome) => return self.finish_removal(removal, outcome),
            Msg::ReworkDone(rework, outcome) => self.finish_rework(&rework, outcome),
            Msg::SaveChosen(chosen) => return self.save_into(chosen),
            Msg::Saved(result) => match result {
                Ok(Some(folder)) => self.messages.push(format!("Saved results to {folder}")),
                Ok(None) => {}
                Err(error) => self.messages.push(error),
            },
            Msg::Context(row, action) => {
                self.popup = None;
                return self.context(row, action);
            }
            Msg::DiskMode(mode) => self.disk.mode = mode,
            Msg::DiskSelect(path) => self.disk.select(path),
            Msg::DiskExpand(path) => self.disk.toggle_expanded(path),
            Msg::DiskKey(key) => self.disk.navigate(key),
            Msg::DiskOpen(path) => {
                self.disk.select(path.clone());
                if let Some(target) = self.disk.disk_path(&path) {
                    self.open_path(&target.to_string_lossy());
                }
            }
            Msg::DiskMenu(path, x, y) => self.disk.open_menu(path, x, y),
            Msg::DiskRowMenu(path, x, y) => self.disk.open_menu_at(path, x, y, true),
            Msg::DiskMenuAction(action) => return self.disk_menu_action(action),
            Msg::DiskMenuClose => self.disk.menu = None,
            Msg::DiskWheel(towards) => {
                if towards {
                    let selected = self.disk.selected.clone();
                    self.disk.zoom_towards(selected.as_deref());
                } else {
                    self.disk.zoom_to(disk_usage::DiskZoom::Up);
                }
            }
            Msg::Scan => {
                let tool = self.tool;
                if !self.scans.contains_key(&tool) {
                    self.summary = crate::widgets::i18n::tr("Searching...").into_owned();
                    self.messages.clear();
                    if self.source == DataSource::Real {
                        return self.start_scan();
                    }
                    self.scan_counter += 1;
                    let id = self.scan_counter;
                    self.scans.insert(tool, scan::Progress::new(tool, id));
                    return Task::after(scan::TICK, Msg::ScanTick(tool));
                }
            }
            Msg::ScanProgress(tool, id, stage) => {
                let shown = tool == self.tool;
                if let Some(progress) = self.scans.get_mut(&tool).filter(|progress| progress.id == id) {
                    let unchanged = if shown {
                        progress.stage == stage
                    } else {
                        progress.stage.same_on_tab(&stage)
                    };
                    progress.stage.replaced_by(stage);
                    if unchanged {
                        return Task::keep_view();
                    }
                }
            }
            Msg::ScanFinished(tool, output) => {
                let Some(output) = output.take() else {
                    return Task::none();
                };
                let task = self.finish_real_scan(tool, output);
                if self.exit_after_scan {
                    self.on_close(None);
                    notifications::wait_for_pending();
                    std::process::exit(0);
                }
                return task;
            }
            Msg::ScanTick(tool) => {
                let Some(progress) = self.scans.get_mut(&tool) else {
                    return Task::none();
                };
                progress.mock_tick();
                if progress.stop_requested {
                    self.scans.remove(&tool);
                    self.summary = "Scan was stopped".to_owned();
                } else if progress.done() {
                    self.scans.remove(&tool);
                    self.finish_scan(tool);
                } else {
                    return Task::after(scan::TICK, Msg::ScanTick(tool));
                }
            }
            Msg::Stop => {
                self.stop_action();
                let tool = self.tool;
                if let Some(progress) = self.scans.get_mut(&tool) {
                    log::info!("Stopping the scan of {} on request", tool.name());
                    progress.request_stop();
                    self.summary = crate::widgets::i18n::tr("Stopping scan, please wait...").into_owned();
                }
            }
            Msg::Note(note) => self.messages.push(note),
            Msg::OpenUrl(name, url) => {
                if self.source == DataSource::Real {
                    if let Err(error) = backend::files::open(std::path::Path::new(&url)) {
                        self.messages.push(error);
                    }
                } else {
                    self.messages
                        .push(format!("{name}: would open {url} (mock: nothing is opened)"));
                }
            }
            Msg::Focus(index) => self.row_click(index, Modifiers::NONE),
            Msg::RowClick(index, modifiers) => self.row_click(index, modifiers),
            Msg::ListKey(key, modifiers, page) => self.list_key(key, modifiers, page),
            Msg::OpenRow(index) => self.open_row(index),
            Msg::Check(index) => {
                if let Some(row) = self.rows_mut().and_then(|rows| rows.get_mut(index)) {
                    row.checked = !row.checked && !row.header;
                }
            }
            Msg::Bottom(bottom) => self.bottom = if self.bottom == bottom { Bottom::Hidden } else { bottom },
            Msg::FocusPath(..) | Msg::OpenPathEntry(..) | Msg::Reference(_) | Msg::RemovePath(..) => {
                self.path_msg(&msg);
            }
            Msg::AddPath(included, source) => return self.add_path(included, source),
            Msg::PathsChosen(included, paths) => self.paths_chosen(included, paths),
            Msg::MessagesInput(input) => return self.messages_input(input),
            Msg::Custom(custom) => self.custom_select(custom),
            Msg::Compare(compare) => return self.compare(compare),
            Msg::CompareLoaded(generation, path, preview) => return self.compare_loaded(generation, path, preview),
            Msg::PreviewLoaded(generation, path, picture) => self.preview_loaded(generation, &path, picture),
            Msg::CompareDiffMade(left, right, preview) => self.compare_diff_made(&left, &right, preview),
            Msg::FileSearch(msg) => return self.file_search_msg(msg),
            Msg::FileSearchReady(done) => {
                return done.take().map_or_else(Task::none, |done| self.file_search_ready(done));
            }
        }
        Task::none()
    }

    fn page(&self, cx: &ViewCx) -> Element<Msg> {
        if let Some(page) = self.gallery {
            return gallery::view(cx, page);
        }
        if let (Screen::Tool(tool), Some(state)) = (self.screen, self.compare_state)
            && !matches!(tool, Tool::DiskUsage | Tool::FileSearch)
            && self.compare_open()
        {
            return compare_view::view(self, cx, state);
        }
        let main = match self.screen {
            Screen::Tool(Tool::DiskUsage) => disk_usage::view(cx, &self.disk, &self.settings.disk_view),
            Screen::Tool(Tool::FileSearch) => file_search::view(self, cx),
            Screen::Tool(tool) => self.with_preview(cx, results::view(self, cx, tool)),
            Screen::About => about::view(cx),
        };
        let top = Element::container("top")
            .layout(LayoutStyle {
                grow: 1.0,
                gap: 8.0,
                padding: Edges::all(0.0),
                size: Size {
                    width: Dimension::Auto,
                    height: Dimension::Px(0.0),
                },
                ..LayoutStyle::default()
            })
            .child(left_panel::view(self, cx))
            .child(
                Element::container("main")
                    .layout(LayoutStyle {
                        grow: 1.0,
                        basis: Dimension::Px(0.0),
                        direction: FlexDirection::Column,
                        overflow_x: zelazo::ir::Overflow::Clip,
                        ..LayoutStyle::default()
                    })
                    .child(main)
                    .with_children(self.scanning().map(scan::view))
                    .with_children(
                        self.action
                            .as_ref()
                            .filter(|_| self.popup != Some(Popup::References) && self.action_tool == self.tool)
                            .and_then(scan::action_view),
                    ),
            );
        let mut page = vec![top];
        if self.screen == Screen::About {
            page.push(actions::visibility(self));
        } else {
            page.push(actions::view(self, cx));
        }
        page.push(bottom::summary(self, cx));
        if self.bottom != Bottom::Hidden {
            page.push(bottom::view(self, cx));
        }
        match self.popup {
            Some(Popup::ToolSettings) => page.push(tool_settings::view(cx, &self.settings, (self.tool, self.source))),
            Some(Popup::References) => page.push(references_dialog::view(self, cx)),
            Some(Popup::Help) => page.push(help::view(self.help)),
            Some(Popup::Settings) => page.push(settings::popup(self, cx)),
            Some(Popup::CleanCache) => {
                page.push(settings::popup(self, cx));
                page.push(self.clean_cache_dialog());
            }
            Some(Popup::OtherApps) => page.push(dialogs::other_apps()),
            Some(Popup::Diagnostic) => page.push(diagnostic::view(&self.diagnostic)),
            Some(Popup::CustomSelect) => page.push(custom_select::view(self, cx, self.tool)),
            Some(Popup::DeletePreset) => {
                page.push(settings::popup(self, cx));
                page.push(preset_list::delete_view());
            }
            Some(Popup::Scope | Popup::FolderSetName(_) | Popup::DeleteFolderSet) => {
                if self.scope_ui.return_to == Some(Popup::Settings) && self.popup != Some(Popup::Scope) {
                    page.push(settings::popup(self, cx));
                }
                page.extend(scope_popup::view(self, cx));
            }
            _ => {}
        }
        if let Some(dialog) = confirm::view(self, cx) {
            page.push(dialog);
        }
        if self.chooser_open {
            page.push(chooser::plate());
        }
        Element::container("window")
            .layout(LayoutStyle {
                direction: FlexDirection::Column,
                gap: 8.0,
                padding: Edges {
                    top: 8.0,
                    right: 8.0,
                    bottom: 8.0,
                    left: 8.0,
                },
                align_items: Align::Stretch,
                size: Size {
                    width: Dimension::Percent(100.0),
                    height: Dimension::Percent(100.0),
                },
                ..LayoutStyle::default()
            })
            .with_children(page)
    }
}
