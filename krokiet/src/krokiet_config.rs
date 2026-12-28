//! The settings both Krokiets understand, kept in Krokiet's own preset file (`config_preset_N.json`) so a preset
//! saved here shows up there and the other way round. Only the keys listed here are touched: the rest of the file
//! (window and everything this port does not have) is kept as it is.

use std::path::PathBuf;

use czkawka_core::common::config_cache_path::get_config_cache_path;
use serde_json::{Map, Value};

use crate::{
    PathEntry,
    data::Tool,
    disk_detail::{DetailSlider, DiskView},
    options::{Combo, Search, SubCheck, Switch, TextField, ToolOption},
    scope::FolderScope,
    settings::SettingsState,
};

const FLAGS: [(Switch, &str); 22] = [
    (Switch::Search(Search::Recursive), "recursive_search"),
    (Switch::Search(Search::UseCache), "use_cache"),
    (Switch::Search(Search::JsonCache), "save_also_as_json"),
    (Switch::Search(Search::OtherFilesystems), "ignore_other_file_systems"),
    (Switch::Search(Search::HideHardLinks), "hide_hard_links"),
    (Switch::Search(Search::DeleteOutdated), "delete_outdated_cache_entries"),
    (Switch::Tools(ToolOption::DuplicatePreview), "duplicate_image_preview"),
    (Switch::Tools(ToolOption::UsePrehash), "duplicate_use_prehash"),
    (
        Switch::Tools(ToolOption::ImagesPreview),
        "similar_images_show_image_preview",
    ),
    (Switch::Tools(ToolOption::VideosPreview), "video_thumbnails_preview"),
    (
        Switch::Tools(ToolOption::ClearUnusedThumbnails),
        "clear_unused_video_thumbnails",
    ),
    (
        Switch::Sub(Tool::SimilarImages, SubCheck::IgnoreSameSize),
        "similar_images_sub_ignore_same_size",
    ),
    (
        Switch::Sub(Tool::SimilarImages, SubCheck::IgnoreSameResolution),
        "similar_images_sub_ignore_same_resolution",
    ),
    (
        Switch::Sub(Tool::SimilarVideos, SubCheck::IgnoreSameVideoSize),
        "similar_videos_sub_ignore_same_size",
    ),
    (
        Switch::Sub(Tool::SimilarVideos, SubCheck::IgnoreSameVideoResolution),
        "similar_videos_sub_ignore_same_resolution",
    ),
    (
        Switch::Sub(Tool::DuplicateFiles, SubCheck::CaseSensitive),
        "duplicates_sub_name_case_sensitive",
    ),
    (
        Switch::Sub(Tool::MusicDuplicates, SubCheck::ApproximateTags),
        "similar_music_sub_approximate_comparison",
    ),
    (
        Switch::Sub(Tool::MusicDuplicates, SubCheck::SimilarTitles),
        "similar_music_compare_fingerprints_only_with_similar_titles",
    ),
    (
        Switch::Sub(Tool::MusicDuplicates, SubCheck::Title),
        "similar_music_sub_title",
    ),
    (
        Switch::Sub(Tool::MusicDuplicates, SubCheck::Artist),
        "similar_music_sub_artist",
    ),
    (
        Switch::Sub(Tool::MusicDuplicates, SubCheck::Year),
        "similar_music_sub_year",
    ),
    (
        Switch::Sub(Tool::MusicDuplicates, SubCheck::Bitrate),
        "similar_music_sub_bitrate",
    ),
];

/// The range of the rings depth slider.
pub const DISK_MIN_LEVELS: usize = 2;
pub const DISK_MAX_LEVELS: usize = 8;
const DISK_KEY: &str = "disk_usage";
const DISK_DEPTH_KEY: &str = "depth";
const DISK_HEADERS_KEY: &str = "folder_headers";
const DISK_BORDERS_KEY: &str = "nested_borders";
const DISK_GROUP_KEY: &str = "group_exponent";
const DISK_MIN_ITEM_KEY: &str = "min_item_px";
const DISK_BLOCK_KEY: &str = "folder_block_px";

const NUMBERS: [(TextField, &str); 8] = [
    (TextField::MinimumSize, "minimum_file_size"),
    (TextField::MaximumSize, "maximum_file_size"),
    (TextField::Threads, "thread_number"),
    (TextField::HashMinimum, "duplicate_minimal_hash_cache_size"),
    (TextField::PrehashMinimum, "duplicate_minimal_prehash_cache_size"),
    (TextField::BigFilesCount, "biggest_files_sub_number_of_files"),
    (TextField::ImagesMaxDifference, "similar_images_sub_similarity"),
    (TextField::VideoMaxDifference, "similar_videos_sub_similarity"),
];

const TEXTS: [(TextField, &str); 3] = [
    (TextField::ExcludedItems, "excluded_items"),
    (TextField::AllowedExtensions, "allowed_extensions"),
    (TextField::ExcludedExtensions, "excluded_extensions"),
];

const MINIMUM_SIZE_KEY: &str = "minimum_file_size";
const MAXIMUM_SIZE_KEY: &str = "maximum_file_size";
const EXCLUDED_ITEMS_KEY: &str = "excluded_items";
const ALLOWED_EXTENSIONS_KEY: &str = "allowed_extensions";
const EXCLUDED_EXTENSIONS_KEY: &str = "excluded_extensions";
const TOOL_SCOPES_KEY: &str = "tool_scopes";

const CHOICES: [(Combo, &str); 2] = [
    (Combo::VideoPreset, "similar_videos_visual_preset_index"),
    (Combo::AudioPreset, "similar_videos_audio_preset_index"),
];

pub(crate) fn file(preset: usize) -> Option<PathBuf> {
    crate::backend::init_paths(None);
    get_config_cache_path().map(|paths| paths.config_folder.join(format!("config_preset_{preset}.json")))
}

/// Puts the settings of `state` into `object`, leaving the keys it has no setting for.
fn export(state: &SettingsState, object: &mut Map<String, Value>) {
    for (switch, key) in FLAGS {
        object.insert(key.to_owned(), Value::Bool(state.is_on(switch)));
    }
    for (field, key) in NUMBERS {
        if SCOPE_FIELDS.contains(&field) {
            continue;
        }
        if let Some(number) = state.number::<i64>(field) {
            let clamped = number.clamp(i64::from(i32::MIN), i64::from(i32::MAX));
            object.insert(key.to_owned(), Value::from(clamped));
        }
    }
    export_scope(state, object);
    for (combo, key) in CHOICES {
        object.insert(key.to_owned(), Value::from(state.chosen_index(combo)));
    }
    export_disk(&state.disk_view, object);
}

const SCOPE_FIELDS: [TextField; 5] = [
    TextField::MinimumSize,
    TextField::MaximumSize,
    TextField::ExcludedItems,
    TextField::AllowedExtensions,
    TextField::ExcludedExtensions,
];

/// The scope values of the default set, as Krokiet's preset files keep them, and the overrides of the tools.
fn export_scope(state: &SettingsState, object: &mut Map<String, Value>) {
    let values = state.scope.default_values();
    object.insert(MINIMUM_SIZE_KEY.to_owned(), Value::from(values.minimum_file_size));
    object.insert(MAXIMUM_SIZE_KEY.to_owned(), Value::from(values.maximum_file_size));
    object.insert(EXCLUDED_ITEMS_KEY.to_owned(), Value::String(values.excluded_items));
    object.insert(
        ALLOWED_EXTENSIONS_KEY.to_owned(),
        Value::String(values.allowed_extensions),
    );
    object.insert(
        EXCLUDED_EXTENSIONS_KEY.to_owned(),
        Value::String(values.excluded_extensions),
    );
    let overrides = state.scope.persisted_overrides();
    if overrides.is_empty() {
        object.remove(TOOL_SCOPES_KEY);
    } else if let Ok(value) = serde_json::to_value(overrides) {
        object.insert(TOOL_SCOPES_KEY.to_owned(), value);
    }
}

/// Krokiet keeps the Disk Usage view in one nested object next to settings this port does not have.
fn export_disk(view: &DiskView, object: &mut Map<String, Value>) {
    let mut disk = match object.remove(DISK_KEY) {
        Some(Value::Object(disk)) => disk,
        _ => Map::new(),
    };
    disk.insert(DISK_DEPTH_KEY.to_owned(), Value::from(view.levels));
    disk.insert(DISK_HEADERS_KEY.to_owned(), Value::Bool(view.headers));
    disk.insert(DISK_BORDERS_KEY.to_owned(), Value::Bool(view.borders));
    disk.insert(DISK_GROUP_KEY.to_owned(), Value::from(view.detail.group_exponent));
    disk.insert(DISK_MIN_ITEM_KEY.to_owned(), Value::from(view.detail.min_item_px));
    disk.insert(DISK_BLOCK_KEY.to_owned(), Value::from(view.detail.folder_block_px));
    object.insert(DISK_KEY.to_owned(), Value::Object(disk));
}

fn import_disk(view: &mut DiskView, object: &Map<String, Value>) {
    let Some(Value::Object(disk)) = object.get(DISK_KEY) else {
        return;
    };
    let number = |key: &str| {
        disk.get(key)
            .and_then(Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
    };
    if let Some(levels) = number(DISK_DEPTH_KEY) {
        view.levels = (levels as usize).clamp(DISK_MIN_LEVELS, DISK_MAX_LEVELS);
    }
    if let Some(headers) = disk.get(DISK_HEADERS_KEY).and_then(Value::as_bool) {
        view.headers = headers;
    }
    if let Some(borders) = disk.get(DISK_BORDERS_KEY).and_then(Value::as_bool) {
        view.borders = borders;
    }
    for (key, slider) in [
        (DISK_GROUP_KEY, DetailSlider::GroupBelow),
        (DISK_MIN_ITEM_KEY, DetailSlider::MinItem),
        (DISK_BLOCK_KEY, DetailSlider::FolderBlock),
    ] {
        if let Some(value) = number(key) {
            slider.set(&mut view.detail, value);
        }
    }
}

/// Reads what `object` has of the settings; the keys it lacks keep their value.
fn import(state: &mut SettingsState, object: &Map<String, Value>) {
    for (switch, key) in FLAGS {
        if let Some(on) = object.get(key).and_then(Value::as_bool)
            && on != state.is_on(switch)
        {
            state.flip(switch);
        }
    }
    for (field, key) in NUMBERS {
        if let Some(number) = object.get(key).and_then(Value::as_i64) {
            state.texts.insert(field, number.to_string());
        }
    }
    for (field, key) in TEXTS {
        if let Some(text) = object.get(key).and_then(Value::as_str) {
            state.texts.insert(field, text.to_owned());
        }
    }
    for (combo, key) in CHOICES {
        if let Some(index) = object.get(key).and_then(Value::as_u64) {
            state.choices.insert(combo, index as usize);
        }
    }
    if let Some(overrides) = object
        .get(TOOL_SCOPES_KEY)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
    {
        state.scope.overrides = overrides;
        state.scope.add_tool_defaults();
    }
    import_disk(&mut state.disk_view, object);
}

const CUSTOM_SAVE_RESTORE_KEY: &str = "popup_custom_select_save_restore";

/// Whether preset `preset` has Custom Select's "Save and restore filter data" on.
pub fn saved_custom_select_restore(preset: usize) -> bool {
    read(preset)
        .and_then(|object| object.get(CUSTOM_SAVE_RESTORE_KEY).and_then(Value::as_bool))
        .unwrap_or(false)
}

/// Remembers Custom Select's "Save and restore filter data" in preset `preset`.
pub fn write_custom_select_restore(preset: usize, on: bool) -> Result<(), String> {
    let path = file(preset).ok_or("No configuration folder")?;
    let mut object = read(preset).unwrap_or_default();
    object.insert(CUSTOM_SAVE_RESTORE_KEY.to_owned(), Value::Bool(on));
    let json = serde_json::to_string_pretty(&object).map_err(|error| error.to_string())?;
    std::fs::write(&path, json).map_err(|error| format!("Cannot write {}: {error}", path.display()))
}

fn read(preset: usize) -> Option<Map<String, Value>> {
    let json = std::fs::read_to_string(file(preset)?).ok()?;
    match serde_json::from_str(&json).ok()? {
        Value::Object(object) => Some(object),
        _ => None,
    }
}

/// Writes the shared settings into Krokiet's preset file, creating it when it does not exist.
pub fn write(state: &SettingsState, preset: usize) -> Result<(), String> {
    let path = file(preset).ok_or("No configuration folder")?;
    let mut object = read(preset).unwrap_or_default();
    export(state, &mut object);
    let json = serde_json::to_string_pretty(&object).map_err(|error| error.to_string())?;
    std::fs::write(&path, json).map_err(|error| format!("Cannot write {}: {error}", path.display()))
}

const INCLUDED_KEY: &str = "included_paths";
const REFERENCED_KEY: &str = "included_paths_referenced";
const EXCLUDED_KEY: &str = "excluded_paths";

fn strings(object: &Map<String, Value>, key: &str) -> Option<Vec<String>> {
    Some(
        object
            .get(key)?
            .as_array()?
            .iter()
            .filter_map(|value| value.as_str().map(str::to_owned))
            .collect(),
    )
}

/// Writes the included, referenced and excluded folders of the default set into the preset file next to the settings.
pub fn write_paths(preset: usize, folders: &FolderScope) -> Result<(), String> {
    let path = file(preset).ok_or("No configuration folder")?;
    let mut object = read(preset).unwrap_or_default();
    let paths = |paths: &[PathBuf]| {
        Value::from(
            paths
                .iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect::<Vec<_>>(),
        )
    };
    object.insert(INCLUDED_KEY.to_owned(), paths(&folders.included));
    object.insert(REFERENCED_KEY.to_owned(), paths(&folders.referenced));
    object.insert(EXCLUDED_KEY.to_owned(), paths(&folders.excluded));
    let json = serde_json::to_string_pretty(&object).map_err(|error| error.to_string())?;
    std::fs::write(&path, json).map_err(|error| format!("Cannot write {}: {error}", path.display()))
}

/// The included and excluded folders the preset file holds; `None` when it has none of them.
pub fn read_paths(preset: usize) -> Option<(Vec<PathEntry>, Vec<PathEntry>)> {
    let object = read(preset)?;
    let included = strings(&object, INCLUDED_KEY);
    let excluded = strings(&object, EXCLUDED_KEY);
    if included.is_none() && excluded.is_none() {
        return None;
    }
    let referenced = strings(&object, REFERENCED_KEY).unwrap_or_default();
    let entries = |paths: Vec<String>, referenced: &[String]| -> Vec<PathEntry> {
        paths
            .iter()
            .map(|path| PathEntry {
                reference: referenced.contains(path),
                ..PathEntry::new(path)
            })
            .collect()
    };
    Some((
        entries(included.unwrap_or_default(), &referenced),
        entries(excluded.unwrap_or_default(), &[]),
    ))
}

/// Takes the shared settings from Krokiet's preset file; `false` when there is none.
pub fn load(state: &mut SettingsState, preset: usize) -> bool {
    read(preset).is_some_and(|object| {
        import(state, &object);
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_exported_is_imported_and_other_keys_are_left_alone() {
        let mut state = SettingsState::default();
        state.flip(Switch::Search(Search::Recursive));
        let default = state.scope.default_set.clone();
        let index = state.scope.set_index(&default).unwrap();
        state.scope.sets[index].values.minimum_file_size = 99;
        state.scope.sets[index].values.excluded_items = "*/x/*".to_owned();
        state
            .scope
            .overrides
            .entry("big_files".to_owned())
            .or_default()
            .allowed_extensions = Some("mp3".to_owned());
        let mut object = Map::new();
        object.insert("included_paths".to_owned(), Value::from(vec!["/home"]));
        export(&state, &mut object);
        assert!(object.contains_key("included_paths"));
        let mut fresh = SettingsState::default();
        import(&mut fresh, &object);
        assert_eq!(
            fresh.is_on(Switch::Search(Search::Recursive)),
            state.is_on(Switch::Search(Search::Recursive))
        );
        assert_eq!(fresh.text(TextField::MinimumSize), "99");
        assert_eq!(fresh.text(TextField::ExcludedItems), "*/x/*");
        assert_eq!(object[TOOL_SCOPES_KEY]["big_files"]["allowed_extensions"], "mp3");
        assert_eq!(
            fresh.scope.overrides["big_files"].allowed_extensions.as_deref(),
            Some("mp3")
        );
    }

    #[test]
    fn the_video_preset_choice_goes_through_the_file() {
        let mut state = SettingsState::default();
        state.choices.insert(Combo::VideoPreset, 2);
        state.choices.insert(Combo::AudioPreset, 3);
        let mut object = Map::new();
        export(&state, &mut object);
        assert_eq!(object.get("similar_videos_visual_preset_index"), Some(&Value::from(2)));
        let mut fresh = SettingsState::default();
        import(&mut fresh, &object);
        assert_eq!(fresh.chosen_index(Combo::VideoPreset), 2);
        assert_eq!(fresh.chosen_index(Combo::AudioPreset), 3);
    }

    #[test]
    fn the_disk_usage_view_goes_through_the_file_and_keeps_other_keys_of_its_object() {
        let mut state = SettingsState::default();
        state.disk_view.levels = 4;
        state.disk_view.borders = true;
        state.disk_view.detail.min_item_px = 7;
        let mut object = Map::new();
        object.insert("disk_usage".to_owned(), serde_json::json!({ "sunburst": true }));
        export(&state, &mut object);
        assert_eq!(object["disk_usage"]["sunburst"], Value::Bool(true));
        assert_eq!(object["disk_usage"]["depth"], Value::from(4));
        let mut fresh = SettingsState::default();
        import(&mut fresh, &object);
        assert_eq!(fresh.disk_view, state.disk_view);
    }
}
