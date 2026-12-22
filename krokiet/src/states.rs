//! The states the screenshots of the original show (`tmp/krokiet/shots`), each reached by the same steps a user takes:
//! what `--state` renders and what the comparisons with the original pair up.

use zelazo::app::App;

use crate::{
    Bottom, Krokiet, Msg, Popup, Screen,
    data::Tool,
    disk_usage::{DiskToggle, DiskZoom, Mode},
    settings::Section,
};

zelazo::ir::named_enum! {
    pub enum State: "state" {
        Start => "start",
        Duplicates => "duplicates",
        RowSelected => "row_selected",
        Checked => "checked",
        SelectPopup => "select_popup",
        ContextMenu => "context_menu",
        DeletePopup => "delete_popup",
        MovePopup => "move_popup",
        SortPopup => "sort_popup",
        InfoPanel => "info_panel",
        EmptyFolders => "empty_folders",
        BigFiles => "big_files",
        EmptyFiles => "empty_files",
        Settings => "settings",
        SettingsSearch => "settings_search",
        SettingsTools => "settings_tools",
        SettingsCache => "settings_cache",
        SettingsThumbnails => "settings_thumbnails",
        ToolSettings => "tool_settings",
        Scanning => "scanning",
        Acting => "acting",
        DiskUsage => "disk_usage",
        DiskUsageScanned => "disk_usage_scanned",
        DiskRings => "disk_rings",
        DiskRealistic => "disk_realistic",
        DiskRealisticRings => "disk_realistic_rings",
        FileSearchRealistic => "file_search_realistic",
        DiskZoomed => "disk_zoomed",
        DiskMenu => "disk_menu",
        DiskExtensions => "disk_extensions",
        About => "about",
        Diagnostic => "diagnostic",
        CleanCacheRunning => "clean_cache_running",
        CleanCacheDone => "clean_cache_done",
        Compare => "compare",
        Preview => "preview",
        Scope => "scope",
        ScopeOverridden => "scope_overridden",
        SettingsChanged => "settings_changed",
        FolderSetName => "folder_set_name",
        RepairDialog => "repair_dialog",
    }
}

/// Sends messages as a user's clicks would, except that a scan runs to its end at once: `Scan` itself only starts the
/// made-up stages.
struct Steps(Krokiet);

impl Steps {
    fn send(&mut self, msg: Msg) -> &mut Self {
        if msg == Msg::Scan {
            self.0.scan_now();
        } else {
            drop(self.0.update(msg));
        }
        self
    }

    /// Duplicates scanned, two files checked, the second one focused: where most screenshots start.
    fn checked(&mut self) -> &mut Self {
        self.send(Msg::Scan)
            .send(Msg::Check(2))
            .send(Msg::Focus(2))
            .send(Msg::Check(6))
    }
}

impl State {
    pub fn build(self) -> Krokiet {
        let mut steps = Steps(Krokiet::mock());
        match self {
            Self::Start => {}
            Self::Duplicates => {
                steps.send(Msg::Scan);
            }
            Self::RowSelected => {
                steps.send(Msg::Scan).send(Msg::Focus(2));
            }
            Self::Checked => {
                steps.checked();
            }
            Self::SelectPopup => {
                steps.checked().send(Msg::Open(Popup::Select));
            }
            Self::ContextMenu => {
                steps.checked().send(Msg::Open(Popup::Context {
                    row: 6,
                    x: 258.0,
                    y: 9.0,
                }));
            }
            Self::DeletePopup => {
                steps.checked().send(Msg::Open(Popup::Delete));
            }
            Self::MovePopup => {
                steps.checked().0.move_target = Some(crate::confirm::MOVE_TARGET.to_owned());
                steps.send(Msg::Open(Popup::Move));
            }
            Self::SortPopup => {
                steps.checked().send(Msg::Open(Popup::Sort));
            }
            Self::InfoPanel => {
                steps.checked().send(Msg::Bottom(Bottom::Messages));
            }
            Self::EmptyFolders | Self::BigFiles | Self::EmptyFiles => {
                let tool = match self {
                    Self::EmptyFolders => Tool::EmptyFolders,
                    Self::BigFiles => Tool::BigFiles,
                    _ => Tool::EmptyFiles,
                };
                steps.send(Msg::Show(Screen::Tool(tool))).send(Msg::Scan);
            }
            Self::RepairDialog => {
                steps
                    .send(Msg::Show(Screen::Tool(Tool::BrokenFiles)))
                    .send(Msg::Scan)
                    .send(Msg::Open(Popup::Repair));
            }
            Self::ToolSettings => {
                steps
                    .checked()
                    .send(Msg::Bottom(Bottom::Hidden))
                    .send(Msg::Open(Popup::ToolSettings));
            }
            Self::Scanning => {
                drop(steps.0.update(Msg::Scan));
                let tool = steps.0.tool;
                for _ in 0..9 {
                    drop(steps.0.update(Msg::ScanTick(tool)));
                }
            }
            Self::Acting => {
                let run = crate::backend::action_run::ActionRun::with_stage(
                    10,
                    czkawka_core::common::progress_data::ToolStage::DeletingFiles,
                );
                for _ in 0..4 {
                    run.begin();
                }
                steps.checked().0.action = Some(run);
            }
            Self::DiskUsage
            | Self::DiskUsageScanned
            | Self::DiskRings
            | Self::DiskRealistic
            | Self::DiskRealisticRings
            | Self::DiskZoomed
            | Self::DiskMenu
            | Self::DiskExtensions => {
                steps.0.mock_realistic = matches!(self, Self::DiskRealistic | Self::DiskRealisticRings);
                steps
                    .send(Msg::Bottom(Bottom::Hidden))
                    .send(Msg::Show(Screen::Tool(Tool::DiskUsage)));
                if self != Self::DiskUsage {
                    steps.send(Msg::Scan);
                }
                if matches!(self, Self::DiskRings | Self::DiskRealisticRings) {
                    steps.send(Msg::DiskMode(Mode::Rings));
                }
                if self == Self::DiskMenu {
                    steps.send(Msg::DiskMenu(vec!["Projects".to_owned()], 300.0, 200.0));
                }
                if self == Self::DiskExtensions {
                    steps
                        .send(Msg::DiskToggle(DiskToggle::Extensions))
                        .send(Msg::DiskHighlight("jpg".to_owned()));
                }
                if self == Self::DiskZoomed {
                    steps.send(Msg::DiskZoom(DiskZoom::Into(vec!["Projects".to_owned()])));
                }
            }
            Self::FileSearchRealistic => {
                steps.0.mock_realistic = true;
                steps
                    .send(Msg::Bottom(Bottom::Hidden))
                    .send(Msg::Show(Screen::Tool(Tool::FileSearch)))
                    .send(Msg::Scan);
            }
            Self::Settings => {
                steps.send(Msg::Open(Popup::Settings));
            }
            Self::SettingsSearch | Self::SettingsTools | Self::SettingsCache | Self::SettingsThumbnails => {
                let section = match self {
                    Self::SettingsSearch => Section::Search,
                    Self::SettingsTools => Section::Tools,
                    Self::SettingsThumbnails => Section::Thumbnails,
                    _ => Section::Cache,
                };
                // The original's screenshots of these sections were taken with the bottom panel hidden.
                steps
                    .send(Msg::Open(Popup::Settings))
                    .send(Msg::Section(section))
                    .send(Msg::Bottom(Bottom::Hidden));
            }
            Self::About => {
                steps.send(Msg::Show(Screen::About));
            }
            Self::Diagnostic => {
                steps
                    .send(Msg::Show(Screen::About))
                    .send(Msg::Diagnostic(crate::diagnostic::DiagnosticMsg::Open))
                    .send(Msg::Diagnostic(crate::diagnostic::DiagnosticMsg::TestFile));
            }
            Self::CleanCacheRunning | Self::CleanCacheDone => {
                steps
                    .send(Msg::Open(Popup::Settings))
                    .send(Msg::Open(Popup::CleanCache));
                steps.0.cache_clean = if self == Self::CleanCacheRunning {
                    crate::clean_cache::CacheClean::Running(crate::clean_cache::Shared::default())
                } else {
                    crate::clean_cache::CacheClean::Finished(crate::clean_cache::Report {
                        lines: vec![
                            "Processed 3 cache files".to_owned(),
                            "Removed 12 entries out of all 340, 328 left".to_owned(),
                            "Time elapsed: 41ms".to_owned(),
                        ],
                        errors: vec!["cache_a.bin: cannot read the file".to_owned()],
                        failed_files: 1,
                        stopped: false,
                    })
                };
            }
            Self::Preview => {
                steps
                    .send(Msg::Show(Screen::Tool(Tool::SimilarImages)))
                    .send(Msg::Scan)
                    .send(Msg::Focus(2));
            }
            Self::Scope | Self::ScopeOverridden | Self::FolderSetName => {
                use crate::{
                    scope::ScopeField,
                    scope_ui::{NameAction, ScopeMsg},
                };
                steps.checked().send(Msg::Bottom(Bottom::Hidden));
                if self == Self::ScopeOverridden {
                    steps
                        .send(Msg::Scope(ScopeMsg::Open))
                        .send(Msg::Scope(ScopeMsg::Override(ScopeField::MinimumSize, true)))
                        .send(Msg::Scope(ScopeMsg::Override(ScopeField::ExcludedItems, true)));
                } else {
                    steps.send(Msg::Scope(ScopeMsg::Open));
                }
                if self == Self::FolderSetName {
                    steps.send(Msg::Scope(ScopeMsg::NameOpen(NameAction::SaveForTool)));
                }
            }
            Self::SettingsChanged => {
                steps
                    .send(Msg::Open(Popup::Settings))
                    .send(Msg::Section(Section::Search))
                    .send(Msg::Switch(crate::options::Switch::Search(
                        crate::options::Search::Recursive,
                    )))
                    .send(Msg::Bottom(Bottom::Hidden));
            }
            Self::Compare => {
                steps
                    .send(Msg::Show(Screen::Tool(Tool::SimilarImages)))
                    .send(Msg::Scan)
                    .send(Msg::Compare(crate::compare::CompareMsg::Open));
            }
        }
        steps.0
    }
}
