//! The settings of a preset on disk, in the configuration folder of `czkawka_core`, as JSON.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

use czkawka_core::common::config_cache_path::get_config_cache_path;
use serde::{Deserialize, Serialize};

use crate::{
    disk_detail::DiskView,
    krokiet_config::{DISK_MAX_LEVELS, DISK_MIN_LEVELS},
    options::{Combo, Switch, TextField},
    scope::ToolScopeOverride,
    settings::SettingsState,
};

#[derive(Debug, Default, Serialize, Deserialize)]
struct Stored {
    switches: BTreeSet<String>,
    choices: BTreeMap<String, usize>,
    texts: BTreeMap<String, String>,
    scale: f32,
    #[serde(default)]
    tab_widths: BTreeMap<String, Vec<f32>>,
    #[serde(default)]
    tab_locks: BTreeMap<String, Vec<usize>>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    disk_view: Option<DiskView>,
    #[serde(default)]
    tool_scopes: BTreeMap<String, ToolScopeOverride>,
}

pub(crate) fn file(preset: usize) -> Option<PathBuf> {
    crate::backend::init_paths(None);
    get_config_cache_path().map(|paths| {
        paths
            .config_folder
            .join(format!("krokiet_zelazo_preset_{}.json", preset + 1))
    })
}

/// Writes the settings of `state` as preset `preset`; the path of the file.
pub fn save(state: &SettingsState, preset: usize) -> Result<PathBuf, String> {
    let path = file(preset).ok_or("No configuration folder")?;
    let stored = Stored {
        switches: state.switches.iter().map(|switch| switch.path()).collect(),
        choices: state
            .choices
            .iter()
            .filter(|(combo, _)| **combo != Combo::Preset)
            .map(|(combo, index)| (format!("{combo:?}"), *index))
            .collect(),
        texts: state
            .texts
            .iter()
            .map(|(field, text)| (field.as_str().to_owned(), text.clone()))
            .collect(),
        scale: state.scale,
        tab_widths: state.tab_widths.clone(),
        tab_locks: state.tab_locks.clone(),
        name: state.presets.names.get(preset).cloned(),
        disk_view: Some(state.disk_view),
        tool_scopes: state.scope.persisted_overrides(),
    };
    let json = serde_json::to_string_pretty(&stored).map_err(|error| error.to_string())?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|error| format!("Cannot create {}: {error}", folder.display()))?;
    }
    std::fs::write(&path, json).map_err(|error| format!("Cannot write {}: {error}", path.display()))?;
    crate::krokiet_config::write(state, preset)?;
    crate::base_config::write(state)?;
    Ok(path)
}

/// Labels the port used before it took Krokiet's wording; the saved presets still name the options by them.
const RENAMED: [(&str, &str); 4] = [
    (
        "General/Fill column widths",
        "General/Columns fill the window (off - fixed widths with scrolling)",
    ),
    (
        "General/Show notification when scan completes successfully",
        "General/Show notification when scan completes",
    ),
    (
        "Search/Hide hard links (only Linux and macOS)",
        "Search/Hide hard links",
    ),
    (
        "Tools/Generate a grid of images instead of a single thumbnail",
        "Tools/Generate thumbnail grid instead of single image",
    ),
];

fn current_name(name: &String) -> &String {
    static CURRENT: std::sync::OnceLock<BTreeMap<String, String>> = std::sync::OnceLock::new();
    CURRENT
        .get_or_init(|| {
            RENAMED
                .iter()
                .map(|(old, new)| ((*old).to_owned(), (*new).to_owned()))
                .collect()
        })
        .get(name)
        .unwrap_or(name)
}

/// Reads preset `preset` into `state`; `Ok(false)` when it was never saved.
pub fn load(state: &mut SettingsState, preset: usize) -> Result<bool, String> {
    let Some(path) = file(preset) else {
        return Ok(false);
    };
    if !path.exists() {
        return Ok(crate::krokiet_config::load(state, preset));
    }
    let json = match std::fs::read_to_string(&path) {
        Ok(json) => json,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(format!("Cannot read {}: {error}", path.display())),
    };
    let stored: Stored = serde_json::from_str(&json).map_err(|error| format!("{}: {error}", path.display()))?;
    let known: BTreeMap<String, Switch> = Switch::every()
        .into_iter()
        .map(|switch| (switch.path(), switch))
        .collect();
    let general: Vec<Switch> = state
        .switches
        .iter()
        .copied()
        .filter(|switch| switch.is_general())
        .collect();
    let (language, scale) = (state.choices.get(&Combo::Language).copied(), state.scale);
    state.switches = stored
        .switches
        .iter()
        .filter_map(|name| known.get(current_name(name)).copied())
        .filter(|switch| !switch.is_general())
        .chain(general)
        .collect();
    let preset_choice = state.choices.get(&Combo::Preset).copied();
    state.choices = Combo::ALL
        .iter()
        .filter_map(|combo| stored.choices.get(&format!("{combo:?}")).map(|index| (*combo, *index)))
        .collect();
    if let Some(chosen) = preset_choice {
        state.choices.insert(Combo::Preset, chosen);
    }
    if let Some(language) = language {
        state.choices.insert(Combo::Language, language);
    }
    state.texts = TextField::ALL
        .iter()
        .filter_map(|field| stored.texts.get(field.as_str()).map(|text| (*field, text.clone())))
        .collect();
    state.scale = scale;
    state.tab_widths = stored.tab_widths;
    state.tab_locks = stored.tab_locks;
    state.scope.overrides = stored.tool_scopes;
    state.scope.add_tool_defaults();
    state.scope.normalize();
    if let Some(view) = stored.disk_view {
        let mut view = view;
        view.levels = view.levels.clamp(DISK_MIN_LEVELS, DISK_MAX_LEVELS);
        state.disk_view = view;
    }
    Ok(true)
}

/// Gives every preset the name its file holds; presets never saved keep their default name.
pub fn restore_names(state: &mut SettingsState) {
    for (preset, slot) in state.presets.names.iter_mut().enumerate() {
        let stored = file(preset)
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|json| serde_json::from_str::<Stored>(&json).ok());
        if let Some(name) = stored.and_then(|stored| stored.name) {
            *slot = name;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_renamed_option_still_has_a_current_one() {
        let known: Vec<String> = Switch::every().into_iter().map(Switch::path).collect();
        for (old, new) in RENAMED {
            assert!(!known.iter().any(|name| name == old), "{old} is still a name");
            assert!(known.iter().any(|name| name == new), "{new} is not a name");
            assert_eq!(current_name(&old.to_owned()), new);
        }
    }
}
