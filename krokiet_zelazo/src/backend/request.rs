use std::path::PathBuf;

use czkawka_core::common::tool_data::CommonData;

use crate::{
    data::Tool,
    options::{Search, Switch, TextField},
    settings::SettingsState,
};

const KIBIBYTE: u64 = 1024;

/// Everything a scan needs, copied out of the application so a worker thread owns it.
#[derive(Clone, Debug)]
pub struct ScanRequest {
    pub tool: Tool,
    pub included: Vec<PathBuf>,
    pub referenced: Vec<PathBuf>,
    pub excluded: Vec<PathBuf>,
    pub settings: SettingsState,
}

impl ScanRequest {
    /// Why the scan cannot start, as Krokiet words it.
    pub fn problem(&self) -> Option<String> {
        if self.included.is_empty() {
            return Some(krokiet_zelazo_widgets::i18n::fl(
                "rust_no_included_paths",
                &[],
                "Cannot start scan when no included paths are set.".to_owned(),
            ));
        }
        if self.included.iter().all(|path| self.referenced.contains(path)) {
            return Some(krokiet_zelazo_widgets::i18n::fl(
                "rust_all_paths_referenced",
                &[],
                "Cannot start scan when all included paths are set as referenced paths, you need to disable reference checkbox next to input path.".to_owned(),
            ));
        }
        None
    }

    pub fn on(&self, switch: Switch) -> bool {
        self.settings.is_on(switch)
    }

    /// A size field in KiB as bytes; `None` when it is not a number.
    pub fn kibibytes(&self, field: TextField) -> Option<u64> {
        self.settings
            .text(field)
            .trim()
            .parse::<u64>()
            .ok()
            .map(|kib| kib.saturating_mul(KIBIBYTE))
    }

    pub(crate) fn list(&self, field: TextField) -> Vec<String> {
        self.settings
            .text(field)
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect()
    }

    pub fn configure<T: CommonData>(&self, tool: &mut T) {
        tool.set_included_paths(self.included.clone());
        tool.set_reference_paths(self.referenced.clone());
        tool.set_excluded_paths(self.excluded.clone());
        tool.set_recursive_search(self.on(Switch::Search(Search::Recursive)));
        tool.set_minimal_file_size(self.kibibytes(TextField::MinimumSize).unwrap_or(0));
        tool.set_maximal_file_size(self.kibibytes(TextField::MaximumSize).unwrap_or(u64::MAX));
        tool.set_excluded_items(self.list(TextField::ExcludedItems));
        tool.set_allowed_extensions(self.list(TextField::AllowedExtensions));
        tool.set_excluded_extensions(self.list(TextField::ExcludedExtensions));
        tool.set_hide_hard_links(self.on(Switch::Search(Search::HideHardLinks)));
        tool.set_exclude_other_filesystems(self.on(Switch::Search(Search::OtherFilesystems)));
        tool.set_use_cache(self.on(Switch::Search(Search::UseCache)));
        tool.set_save_also_as_json(self.on(Switch::Search(Search::JsonCache)));
        tool.set_delete_outdated_cache(self.on(Switch::Search(Search::DeleteOutdated)));
    }
}
