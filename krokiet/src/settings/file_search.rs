use serde::{Deserialize, Serialize};
use slint::ComponentHandle;

use crate::{FileSearchState, MainWindow};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileSearchSettings {
    #[serde(default = "ttrue")]
    pub ignore_excluded_items: bool,
    #[serde(default)]
    pub ignore_excluded_directories: bool,
    #[serde(default)]
    pub content_detection_index: i32,
    #[serde(default)]
    pub regex: bool,
    #[serde(default)]
    pub case_sensitive: bool,
    #[serde(default)]
    pub full_path: bool,
    #[serde(default)]
    pub exact_match: bool,
}

impl Default for FileSearchSettings {
    fn default() -> Self {
        serde_json::from_str("{}").expect("Cannot fail creating {} from string")
    }
}

const fn ttrue() -> bool {
    true
}

pub(crate) fn set_file_search_settings_to_gui(app: &MainWindow, settings: &FileSearchSettings) {
    let state = app.global::<FileSearchState>();
    state.set_ignore_excluded_items(settings.ignore_excluded_items);
    state.set_ignore_excluded_directories(settings.ignore_excluded_directories);
    state.set_content_detection_index(settings.content_detection_index);
    state.set_regex(settings.regex);
    state.set_case_sensitive(settings.case_sensitive);
    state.set_full_path(settings.full_path);
    state.set_exact_match(settings.exact_match);
    // Setting properties from Rust does not fire the toggles, so the shown list must be refreshed by hand.
    state.invoke_filter_changed();
}

pub(crate) fn collect_file_search_settings(app: &MainWindow) -> FileSearchSettings {
    let state = app.global::<FileSearchState>();
    FileSearchSettings {
        ignore_excluded_items: state.get_ignore_excluded_items(),
        ignore_excluded_directories: state.get_ignore_excluded_directories(),
        content_detection_index: state.get_content_detection_index(),
        regex: state.get_regex(),
        case_sensitive: state.get_case_sensitive(),
        full_path: state.get_full_path(),
        exact_match: state.get_exact_match(),
    }
}

#[cfg(test)]
mod tests {
    use super::FileSearchSettings;

    #[test]
    fn defaults_list_everything_and_detect_by_extension() {
        let settings = FileSearchSettings::default();
        assert!(settings.ignore_excluded_items);
        assert!(!settings.ignore_excluded_directories);
        assert_eq!(settings.content_detection_index, 0);
        assert!(!settings.regex && !settings.case_sensitive && !settings.full_path && !settings.exact_match);
    }

    #[test]
    fn settings_survive_json_round_trip() {
        let settings = FileSearchSettings {
            regex: true,
            case_sensitive: true,
            exact_match: true,
            content_detection_index: 2,
            ..FileSearchSettings::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        assert_eq!(serde_json::from_str::<FileSearchSettings>(&json).unwrap(), settings);
    }
}
