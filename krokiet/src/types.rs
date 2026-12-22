//! The values the application passes around: the screen, the popups, the messages of the Elm loop.

use zelazo::app::{Key, Modifiers};

use crate::{
    data::Tool,
    popups::ContextAction,
    selection::{SelectMode, SortMode},
    widgets::table_drag::ResizeStep,
};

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
    pub fn new(path: &str) -> Self {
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
    Repair,
    /// Learning the camera settings of the videos of the chosen folders; only Stop leaves it.
    References,
    Hardlink,
    Softlink,
    Help,
    Settings,
    /// Over the settings: the confirmation of cleaning the outdated cache.
    CleanCache,
    OtherApps,
    Diagnostic,
    /// Typing a path to add to the included (true) or excluded (false) list.
    ManualPath(bool),
    /// The scan scope window of the tool shown.
    Scope,
    /// Asking for the name of a scan scope set.
    FolderSetName(crate::scope_ui::NameAction),
    /// Asking whether to delete the scan scope set shown in the settings.
    DeleteFolderSet,
    /// Asking whether to delete the chosen preset.
    DeletePreset,
    /// Typing the new name of the file of a result row (context menu Rename).
    RenameFile(usize),
    /// The context menu of a result row, where the pointer was in the row.
    Context {
        row: usize,
        x: f32,
        y: f32,
    },
}

pub use crate::settings::SettingsState;

impl Msg {
    pub fn cleared(key: &str, msg: Self) -> Self {
        Self::Cleared(key.to_owned(), Box::new(msg))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    /// The message emptied a text field by its clear button; the focus goes back to the field `key`.
    Cleared(String, Box<Self>),
    /// The window has this size (width, height) in units of layout.
    WindowResized(u32, u32),
    Section(crate::settings::Section),
    /// Opens the config or the cache folder in the file manager.
    OpenFolder(crate::cache_info::Folder),
    /// A checkbox of the settings, by its id `section/label`.
    Switch(crate::options::Switch),
    /// Opens or closes the list of a combo box.
    ToggleCombo(crate::options::Combo),
    /// A value picked from the open list of a combo box, by its index.
    Choose(crate::options::Combo, usize),
    Scale(f32),
    DiskLevels(usize),
    DiskZoom(crate::disk_usage::DiskZoom),
    /// A click on an item of the chart, by its names from the scanned root.
    DiskSelect(Vec<String>),
    DiskExpand(Vec<String>),
    DiskKey(crate::disk_rings::TreeKey),
    /// A double click on an item of the chart, by its names from the scanned root.
    DiskOpen(Vec<String>),
    /// A right click on an item of the chart, with the pointer in the chart's coordinates.
    DiskMenu(Vec<String>, f32, f32),
    /// A right click on a row of the tree list, the pointer in the row's coordinates.
    DiskRowMenu(Vec<String>, f32, f32),
    DiskMenuAction(crate::disk_menu::DiskAction),
    DiskMenuClose,
    /// The wheel over the chart: towards the picked item (`true`) or back out.
    /// The wheel: in (true) or out, towards the item under the pointer when there is one.
    DiskWheel(bool),
    DiskToggle(crate::disk_usage::DiskToggle),
    /// A file type button of the Disk Usage toolbar: shows or hides the files of that type.
    /// A click on a file type of Disk Usage, and whether Ctrl was held.
    DiskType(crate::disk_tree::Category, bool),
    /// A row of the extensions list: fades the files of the other extensions, or clears it when picked again.
    DiskHighlight(String),
    DiskDetail(crate::disk_detail::DetailSlider, u32),
    EditPresetName,
    PresetNameDraft(String),
    SavePresetName,
    Preset(crate::presets::PresetAction),
    Scope(crate::scope_ui::ScopeMsg),
    PresetList(crate::preset_list::PresetListMsg),
    SortColumn(usize),
    ResizeColumn(ResizeStep),
    PreviewSplit(f32, f32),
    Diagnostic(crate::diagnostic::DiagnosticMsg),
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
    ScanProgress(Tool, u64, crate::scan::Stage),
    /// The scan of `czkawka_core` ended.
    ScanFinished(Tool, crate::reaper::Handoff<crate::backend::ScanOutput>),
    /// The worker of Delete or Trash ended.
    ActionDone(crate::backend::files::Removal, crate::backend::files::Outcome),
    ReworkDone(crate::backend::files::Rework, crate::backend::files::Outcome),
    ActionTick,
    /// What a system chooser answered; the message it stands for is handled after the plate is gone.
    ChooserAnswered(Box<Self>),
    CacheCleanTick,
    CacheCleanStop,
    CacheCleaned(crate::clean_cache::Report),
    /// The results were saved (the folder) or could not be (why).
    /// The folder chosen for Save, `Ok(None)` when cancelled.
    SaveChosen(Result<Option<String>, String>),
    /// The results were written into the folder; `None` when the chooser was cancelled.
    Saved(Result<Option<String>, String>),
    Stop,
    DiskMode(crate::disk_usage::Mode),
    /// A button whose work the mock does not do: noted in the messages.
    Note(String),
    /// A link button: opened in the browser in real mode, only said in the mock.
    OpenUrl(String, String),
    /// A row of the current list was pressed: it becomes the only selected one.
    Focus(usize),
    RowClick(usize, Modifiers),
    /// A key for the result list, with how many rows it shows at once.
    ListKey(Key, Modifiers, usize),
    OpenRow(usize),
    Check(usize),
    Bottom(Bottom),
    FocusPath(bool, usize),
    /// A double click on a path of either list opens it (and keeps it selected); a right click (`parent`) opens its folder.
    OpenPathEntry(bool, usize, bool),
    Reference(usize),
    RemovePath(bool, usize),
    AddPath(bool, crate::bottom::PathSource),
    SettingText(crate::options::TextField, String),
    PathsChosen(bool, Result<Vec<String>, String>),
    /// The folder chosen for Move before its confirmation, `Err` when no chooser exists, `Ok(None)` when cancelled.
    MoveTargetChosen(Result<Option<String>, String>),
    /// A field of the Repair dialog gets a path from the chooser.
    ChooseRepairPath(crate::repair_dialog::RepairPath),
    /// Find references: the folders with healthy videos to learn from, chosen or cancelled.
    ChooseReferenceFolders,
    ReferenceFoldersChosen(Result<Vec<String>, String>),
    /// The camera profiles remembered after a search of the folders, `Ok(None)` when it was stopped.
    ReferencesCollected(Result<Option<czkawka_core::tools::file_repair::CollectedReferences>, String>),
    ClearReferences,
    RepairPathChosen(crate::repair_dialog::RepairPath, Result<Option<String>, String>),
    MessagesInput(zelazo::widgets::EditorInput),
    Custom(crate::custom_select::CustomMsg),
    Compare(crate::compare::CompareMsg),
    /// A picture of the compared group is decoded (generation of the request, path).
    CompareLoaded(u64, String, Option<crate::compare_images::Preview>),
    PreviewLoaded(u64, String, Option<crate::compare_images::Preview>),
    /// The difference of the pair is made (left path, right path).
    CompareDiffMade(String, String, Option<crate::compare_images::Preview>),
    FileSearch(crate::file_search::FileSearchMsg),
    /// The background filter of File Search ended.
    FileSearchReady(crate::reaper::Handoff<crate::file_search_job::Computed>),
}
