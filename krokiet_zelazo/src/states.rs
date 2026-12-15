//! The states the screenshots of the original show (`tmp/krokiet/shots`), each reached by the same steps a user takes:
//! what `--state` renders and what the comparisons with the original pair up.

use zelazo::app::App;

use crate::{
    Bottom, Krokiet, Msg, Popup, Screen,
    data::Tool,
    disk_usage::{DiskZoom, Mode},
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
        SortPopup => "sort_popup",
        InfoPanel => "info_panel",
        EmptyFolders => "empty_folders",
        BigFiles => "big_files",
        EmptyFiles => "empty_files",
        Settings => "settings",
        SettingsSearch => "settings_search",
        SettingsTools => "settings_tools",
        SettingsCache => "settings_cache",
        ToolSettings => "tool_settings",
        Scanning => "scanning",
        DiskUsage => "disk_usage",
        DiskUsageScanned => "disk_usage_scanned",
        DiskRings => "disk_rings",
        DiskZoomed => "disk_zoomed",
        About => "about",
        Compare => "compare",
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
            Self::DiskUsage | Self::DiskUsageScanned | Self::DiskRings | Self::DiskZoomed => {
                steps
                    .send(Msg::Bottom(Bottom::Hidden))
                    .send(Msg::Show(Screen::Tool(Tool::DiskUsage)));
                if self != Self::DiskUsage {
                    steps.send(Msg::Scan);
                }
                if self == Self::DiskRings {
                    steps.send(Msg::DiskMode(Mode::Rings));
                }
                if self == Self::DiskZoomed {
                    steps.send(Msg::DiskZoom(DiskZoom::Into(vec!["Projects".to_owned()])));
                }
            }
            Self::Settings => {
                steps.send(Msg::Open(Popup::Settings));
            }
            Self::SettingsSearch | Self::SettingsTools | Self::SettingsCache => {
                let section = match self {
                    Self::SettingsSearch => Section::Search,
                    Self::SettingsTools => Section::Tools,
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
