//! Krokiet, the Slint front end of czkawka, rebuilt nearly 1:1 in zelazo as a mock: the same screens, lists, buttons
//! and popups, with made-up results instead of a scan. The first test of whether zelazo can carry an application
//! of this kind in look and quality. See `docs/KROKIET.md`.

mod about;
mod actions;
pub mod backend;
mod bottom;
mod cache_info;
pub mod capture;
mod cli;
mod compare;
mod compare_view;
mod confirm;
mod custom_select;
mod custom_state;
pub mod data;
mod dialogs;
mod disk_detail;
mod disk_tree;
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
mod messages;
mod optimize_dialog;
pub mod options;
pub mod persist;
mod pictures;
mod popups;
mod presets;
mod real_scan;
mod results;
mod samples;
pub mod scan;
pub mod selection;
pub mod settings;
mod settings_sections;
pub mod states;
mod tool_options;
mod tool_settings;
mod video_presets;

use std::collections::HashMap;

pub use cli::{USAGE, harness, run, still};
pub use gallery::PAGES as GALLERY_PAGES;
use krokiet_zelazo_widgets::{navigation::Navigation, table_drag::ResizeStep};
pub use zelazo::shell::cli::CliError;
use zelazo::{
    app::{App, Element, Key, Modifiers, Task, ViewCx},
    ir::{Align, Dimension, Edges, FlexDirection, LayoutStyle, Size},
    theme::Theme,
};

use crate::{
    data::{Row, Tool},
    popups::ContextAction,
    selection::{SelectMode, SortMode},
};

pub const VERSION: &str = "12.0.2";

/// Krokiet's look as it starts: dark.
pub fn theme() -> Theme {
    krokiet_zelazo_widgets::theme(true)
}

/// What the area above the buttons shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Tool(Tool),
    About,
}

/// What the panel under the summary shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bottom {
    Directories,
    Messages,
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathEntry {
    pub path: String,
    pub reference: bool,
    pub selected: bool,
}

impl PathEntry {
    pub(crate) fn new(path: &str) -> Self {
        Self {
            path: path.to_owned(),
            reference: false,
            selected: false,
        }
    }
}

/// The popup that is open; at most one at a time, as in Krokiet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Popup {
    Select,
    Sort,
    Delete,
    Trash,
    /// The tool's own settings.
    ToolSettings,
    Move,
    Save,
    CustomSelect,
    Rename,
    Clean,
    Optimize,
    Hardlink,
    Softlink,
    Help,
    Settings,
    /// Over the settings: the confirmation of cleaning the outdated cache.
    CleanCache,
    OtherApps,
    /// Typing a path to add to the included (true) or excluded (false) list.
    ManualPath(bool),
    /// The context menu of a result row, where the pointer was in the row.
    Context {
        row: usize,
        x: f32,
        y: f32,
    },
}

pub use settings::SettingsState;

impl Msg {
    pub fn cleared(key: &str, msg: Self) -> Self {
        Self::Cleared(key.to_owned(), Box::new(msg))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    /// The message emptied a text field by its clear button; the focus goes back to the field `key`, as in Slint.
    Cleared(String, Box<Self>),
    /// The window has this size (width, height) in units of layout.
    WindowResized(u32, u32),
    Section(settings::Section),
    /// Opens the config or the cache folder in the file manager.
    OpenFolder(cache_info::Folder),
    /// A checkbox of the settings, by its id `section/label`.
    Switch(options::Switch),
    /// Opens or closes the list of a combo box.
    ToggleCombo(options::Combo),
    /// A value picked from the open list of a combo box, by its index.
    Choose(options::Combo, usize),
    Scale(f32),
    DiskLevels(usize),
    DiskZoom(disk_usage::DiskZoom),
    DiskToggle(disk_usage::DiskToggle),
    DiskDetail(disk_detail::DetailSlider, u32),
    EditPresetName,
    PresetNameDraft(String),
    SavePresetName,
    Preset(presets::PresetAction),
    SortColumn(usize),
    ResizeColumn(ResizeStep),
    LockColumn(usize, Option<f32>),
    HelpSection(usize),
    HelpTab(usize),
    HelpTools,
    Open(Popup),
    ClosePopup,
    ManualDraft(String),
    Select(SelectMode),
    Sort(SortMode),
    /// OK in the confirmation of Delete or Trash.
    Confirm,
    Context(usize, ContextAction),
    Show(Screen),
    ToggleLeftPanel,
    /// Does nothing: the widgets of the gallery have no effect.
    Idle,
    /// The gallery shows this page.
    GalleryPage(usize),
    /// Starts the made-up scan of the tool shown; its stages tick by themselves.
    Scan,
    ScanTick(Tool),
    /// A stage change of the scan of `czkawka_core`.
    ScanProgress(Tool, u64, scan::Stage),
    /// The sliding bar of a scan moves on; ends with the scan.
    ScanSlide(Tool, u64),
    /// The scan of `czkawka_core` ended.
    ScanFinished(Tool, Box<backend::ScanOutput>),
    /// The worker of Delete or Trash ended.
    ActionDone(backend::files::Removal, backend::files::Outcome),
    ReworkDone(backend::files::Rework, backend::files::Outcome),
    /// The results were saved (the folder) or could not be (why).
    Saved(Result<String, String>),
    Stop,
    DiskMode(disk_usage::Mode),
    /// A button whose work the mock does not do: noted in the messages.
    Note(String),
    /// A row of the current list was pressed: it becomes the only selected one.
    Focus(usize),
    RowClick(usize, Modifiers),
    /// A key for the result list, with how many rows it shows at once.
    ListKey(Key, Modifiers, usize),
    OpenRow(usize),
    Check(usize),
    Bottom(Bottom),
    FocusPath(bool, usize),
    Reference(usize),
    RemovePath(bool, usize),
    AddPath(bool, bottom::PathSource),
    SettingText(options::TextField, String),
    PathsChosen(bool, Result<Vec<String>, String>),
    MessagesInput(zelazo::widgets::EditorInput),
    Custom(custom_select::CustomMsg),
    Compare(compare::CompareMsg),
    FileSearch(file_search::FileSearchMsg),
    /// The background filter of File Search ended.
    FileSearchReady(Box<file_search_job::Computed>),
}

/// Where the results come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataSource {
    /// Scans of `czkawka_core`, actions on the disk.
    Real,
    /// Made-up results; nothing on disk is ever touched.
    Mock,
}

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
    /// How many duplicates a scan finds: 0 for the small sample of the screenshots, else generated ones.
    pub mock_results: usize,
    pub nav: Navigation,
    pub help: krokiet_zelazo_widgets::help::HelpState,
    pub columns: results::Columns,
    pub messages_view: messages::MessagesView,
    pub custom: custom_select::CustomSelect,
    pub compare_state: Option<compare::CompareState>,
    checked_count: std::cell::Cell<Option<usize>>,
    /// The size of the window in units of layout, once it is known.
    pub window: Option<(u32, u32)>,
    /// The zoom the window was last asked for.
    applied_zoom: f32,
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

    /// The real application with the settings of the first preset as the last run saved them.
    pub fn real_with_saved_settings() -> Self {
        let mut app = Self::real();
        persist::restore_names(&mut app.settings);
        app.custom.save_restore = krokiet_config::saved_custom_select_restore(0);
        match persist::load(&mut app.settings, 0) {
            Ok(_) => {
                if app
                    .settings
                    .is_on(options::Switch::General(options::General::LoadTabSizes))
                {
                    app.columns.import(&app.settings.tab_widths);
                }
            }
            Err(error) => app.messages.push(error),
        }
        app
    }

    /// Made-up results, the same on every run.
    pub fn mock() -> Self {
        Self::with_source(DataSource::Mock)
    }

    fn with_source(source: DataSource) -> Self {
        Self {
            source,
            screen: Screen::Tool(Tool::DuplicateFiles),
            tool: Tool::DuplicateFiles,
            results: HashMap::new(),
            summary: String::new(),
            bottom: Bottom::Directories,
            left_collapsed: false,
            gallery: None,
            included: vec![PathEntry::new(data::HOME)],
            excluded: ["/dev", "/proc", "/snap", "/sys", "/run"]
                .iter()
                .map(|p| PathEntry::new(p))
                .collect(),
            messages: Vec::new(),
            popup: None,
            settings: SettingsState::default(),
            scans: HashMap::new(),
            unseen: std::collections::HashSet::new(),
            scan_counter: 0,
            parked: HashMap::new(),
            savers: HashMap::new(),
            mock_results: 0,
            disk: disk_usage::DiskState::default(),
            file_search: file_search::FileSearchState::default(),
            manual_draft: String::new(),
            nav: Navigation::default(),
            help: krokiet_zelazo_widgets::help::HelpState::default(),
            columns: results::Columns::default(),
            messages_view: messages::MessagesView::default(),
            custom: custom_select::CustomSelect::default(),
            compare_state: None,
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
        self.results.get_mut(&self.tool)
    }

    /// How many rows are checked; counted once after a change, not for every frame of a million rows.
    pub fn checked(&self) -> usize {
        if let Some(count) = self.checked_count.get() {
            return count;
        }
        let count = self.rows().iter().filter(|row| row.checked).count();
        self.checked_count.set(Some(count));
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
            let table = file_search::sample_table();
            self.summary = file_search::mock_summary(&table);
            self.set_file_search_table_now(&table);
            self.messages = Vec::new();
            return;
        }
        if tool == Tool::DiskUsage {
            self.disk.tree = Some(disk_tree::sample());
            self.disk.zoom.clear();
            self.summary = data::summary(tool, &[]);
            return;
        }
        let rows = if tool == Tool::DuplicateFiles && self.mock_results > 0 {
            data::many_duplicates(self.mock_results)
        } else {
            data::results(tool)
        };
        self.messages = vec![
            "Properly loaded 8 cache entries.".to_owned(),
            "Properly saved to file 8 cache entries.".to_owned(),
        ];
        self.summary = data::summary(tool, &rows);
        self.results.insert(tool, rows);
        self.nav = Navigation::default();
    }
}

impl App for Krokiet {
    type Msg = Msg;

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        let described = capture::describe(&msg, matches!(msg, Msg::ScanSlide(..) | Msg::ScanProgress(..)));
        let started = std::time::Instant::now();
        let task = self.handle(msg);
        if let Some(text) = described {
            capture::message(&text, started.elapsed());
        }
        self.checked_count.set(None);
        self.messages_view.sync(&self.messages);
        task
    }

    fn window_resized(&self, width: f32, height: f32) -> Option<Msg> {
        Some(Msg::WindowResized(width.round() as u32, height.round() as u32))
    }

    fn on_close(&mut self) {
        self.save_window_size();
    }

    fn view(&self, cx: &ViewCx) -> Element<Msg> {
        krokiet_zelazo_widgets::i18n::set_language(self.settings.chosen_index(options::Combo::Language));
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
                    self.tool = tool;
                    self.nav = Navigation::default();
                }
                if let Screen::Tool(tool) = screen {
                    self.unseen.remove(&tool);
                }
            }
            Msg::ToggleLeftPanel => self.left_collapsed = !self.left_collapsed,
            Msg::Idle => {}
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
            Msg::LockColumn(index, width) => self.lock_column(index, width),
            Msg::Switch(_)
            | Msg::SettingText(..)
            | Msg::ToggleCombo(_)
            | Msg::Choose(..)
            | Msg::Scale(_)
            | Msg::DiskLevels(_)
            | Msg::DiskZoom(_)
            | Msg::DiskToggle(_)
            | Msg::DiskDetail(..)
            | Msg::EditPresetName
            | Msg::PresetNameDraft(_)
            | Msg::SavePresetName
            | Msg::Preset(_) => {
                let task = self.update_settings(&msg);
                return Task::batch([task, self.zoom_task()]);
            }
            Msg::Open(Popup::CustomSelect) => return self.update(Msg::Custom(custom_select::CustomMsg::Open)),
            Msg::Open(popup) => {
                if let Popup::Context { row, .. } = popup
                    && let Some(rows) = self.rows_mut()
                {
                    for (at, line) in rows.iter_mut().enumerate() {
                        line.selected = at == row && !line.header;
                    }
                }
                if popup == Popup::Help {
                    self.help = help::opened_for(self.screen);
                }
                self.popup = Some(popup);
            }
            Msg::ClosePopup => {
                self.popup = (self.popup == Some(Popup::CleanCache)).then_some(Popup::Settings);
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
            Msg::ActionDone(removal, outcome) => self.finish_removal(removal, outcome),
            Msg::ReworkDone(rework, outcome) => self.finish_rework(&rework, outcome),
            Msg::Saved(result) => {
                self.messages.push(match result {
                    Ok(folder) => format!("Saved results to {folder}"),
                    Err(error) => error,
                });
            }
            Msg::Context(row, action) => {
                self.popup = None;
                return self.context(row, action);
            }
            Msg::DiskMode(mode) => self.disk.mode = mode,
            Msg::Scan => {
                let tool = self.tool;
                if !self.scans.contains_key(&tool) {
                    self.summary = "Searching...".to_owned();
                    if self.source == DataSource::Real {
                        return self.start_scan();
                    }
                    self.scan_counter += 1;
                    let id = self.scan_counter;
                    self.scans.insert(tool, scan::Progress::new(tool, id));
                    return Task::batch([
                        Task::after(scan::TICK, Msg::ScanTick(tool)),
                        Task::after(scan::SLIDE_TICK, Msg::ScanSlide(tool, id)),
                    ]);
                }
            }
            Msg::ScanProgress(tool, id, stage) => {
                if let Some(progress) = self.scans.get_mut(&tool).filter(|progress| progress.id == id) {
                    progress.stage.replaced_by(stage);
                }
            }
            Msg::ScanSlide(tool, id) => {
                let Some(progress) = self.scans.get_mut(&tool).filter(|progress| progress.id == id) else {
                    return Task::none();
                };
                progress.slide_tick();
                return Task::after(scan::SLIDE_TICK, Msg::ScanSlide(tool, id));
            }
            Msg::ScanFinished(tool, output) => return self.finish_real_scan(tool, *output),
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
                let tool = self.tool;
                if let Some(progress) = self.scans.get_mut(&tool) {
                    progress.request_stop();
                    self.summary = "Stopping scan, please wait...".to_owned();
                }
            }
            Msg::Note(note) => self.messages.push(note),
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
            Msg::FocusPath(..) | Msg::Reference(_) | Msg::RemovePath(..) => self.path_msg(&msg),
            Msg::AddPath(included, source) => return self.add_path(included, source),
            Msg::PathsChosen(included, paths) => self.paths_chosen(included, paths),
            Msg::MessagesInput(input) => return self.messages_input(input),
            Msg::Custom(custom) => self.custom_select(custom),
            Msg::Compare(compare) => self.compare(compare),
            Msg::FileSearch(msg) => return self.file_search_msg(msg),
            Msg::FileSearchReady(done) => return self.file_search_ready(*done),
        }
        Task::none()
    }

    fn page(&self, cx: &ViewCx) -> Element<Msg> {
        if let Some(page) = self.gallery {
            return gallery::view(cx, page);
        }
        let main = match self.screen {
            Screen::Tool(Tool::DiskUsage) => disk_usage::view(cx, &self.disk, &self.settings.disk_view),
            Screen::Tool(Tool::FileSearch) => file_search::view(self, cx),
            Screen::Tool(_) if let Some(state) = self.compare_state.filter(|_| self.compare_open()) => {
                compare_view::view(self, cx, state)
            }
            Screen::Tool(tool) => results::view(self, cx, tool),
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
            .child(left_panel::view(self))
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
                    .with_children(self.scanning().map(scan::view)),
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
            Some(Popup::Help) => page.push(help::view(self.help)),
            Some(Popup::Settings) => page.push(settings::popup(cx, &self.settings)),
            Some(Popup::CleanCache) => {
                page.push(settings::popup(cx, &self.settings));
                page.push(dialogs::clean_cache());
            }
            Some(Popup::OtherApps) => page.push(dialogs::other_apps()),
            Some(Popup::CustomSelect) => page.push(custom_select::view(self, cx, self.tool)),
            _ => {}
        }
        if let Some(dialog) = confirm::view(self, cx) {
            page.push(dialog);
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
