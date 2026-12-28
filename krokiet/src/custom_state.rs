//! The filters of Custom Select kept per tool in Krokiet's `config_custom_select_state.json`, so both programs restore the
//! same ones when "Save and restore filter data" is on.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use czkawka_core::common::config_cache_path::get_config_cache_path;
use serde::{Deserialize, Serialize};

use crate::{custom_select::CustomSelect, data::Tool};

const FILE_NAME: &str = "config_custom_select_state.json";

#[derive(Debug, Default, Serialize, Deserialize)]
struct ColumnState {
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    filter_value: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct TabState {
    #[serde(default)]
    case_sensitive: bool,
    #[serde(default = "default_leave_one")]
    leave_one_in_group: bool,
    #[serde(default)]
    columns: Vec<ColumnState>,
}

fn default_leave_one() -> bool {
    true
}

pub fn default_file() -> Option<PathBuf> {
    crate::backend::init_paths(None);
    get_config_cache_path().map(|paths| paths.config_folder.join(FILE_NAME))
}

fn read_all(path: &Path) -> BTreeMap<String, TabState> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

/// Puts the filters saved for `tool` into `custom`; false when nothing fits the `wanted` columns.
pub fn restore(path: &Path, tool: Tool, wanted: usize, custom: &mut CustomSelect) -> bool {
    let Some(saved) = read_all(path).remove(&format!("{tool:?}")) else {
        return false;
    };
    if saved.columns.len() != wanted {
        return false;
    }
    custom.columns = saved.columns.into_iter().map(|c| (c.enabled, c.filter_value)).collect();
    custom.case_sensitive = saved.case_sensitive;
    custom.leave_one = saved.leave_one_in_group;
    true
}

/// Adds the filters of `custom` as those of `tool`, leaving the other tools' entries alone.
pub fn store(path: &Path, tool: Tool, custom: &CustomSelect) -> Result<(), String> {
    let mut all = read_all(path);
    all.insert(
        format!("{tool:?}"),
        TabState {
            case_sensitive: custom.case_sensitive,
            leave_one_in_group: custom.leave_one,
            columns: custom
                .columns
                .iter()
                .map(|(enabled, filter)| ColumnState {
                    enabled: *enabled,
                    filter_value: filter.clone(),
                })
                .collect(),
        },
    );
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|error| format!("Cannot create {}: {error}", folder.display()))?;
    }
    let json = serde_json::to_string_pretty(&all).map_err(|error| error.to_string())?;
    std::fs::write(path, json).map_err(|error| format!("Cannot write {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_of_one_tool_come_back_and_other_tools_are_kept() {
        let folder = std::env::temp_dir().join(format!("kz_custom_state_{}", std::process::id()));
        let path = folder.join(FILE_NAME);
        let mut custom = CustomSelect {
            columns: vec![(false, String::new()), (true, "*.png".to_owned())],
            case_sensitive: true,
            leave_one: false,
            ..CustomSelect::default()
        };
        store(&path, Tool::BigFiles, &custom).unwrap();
        store(&path, Tool::EmptyFiles, &CustomSelect::default()).unwrap();
        custom.columns.clear();
        assert!(!restore(&path, Tool::BigFiles, 3, &mut custom));
        assert!(restore(&path, Tool::BigFiles, 2, &mut custom));
        assert_eq!(custom.columns[1], (true, "*.png".to_owned()));
        assert!(custom.case_sensitive && !custom.leave_one);
        assert!(!restore(&path, Tool::BadNames, 2, &mut custom));
        let _ = std::fs::remove_dir_all(folder);
    }
}
