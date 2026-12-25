//! The settings Krokiet keeps outside the presets, in `config_general.json`: the preset to start with, the names of
//! the presets, the theme, the language and the few general options. As in `krokiet_config`, only the keys listed
//! here are touched and the rest of the file is kept.

use std::path::PathBuf;

use czkawka_core::common::config_cache_path::get_config_cache_path;
use serde_json::{Map, Value};

use crate::{
    data::Tool,
    options::{Combo, General, Pick, Selector, Switch},
    scope::FolderSet,
    settings::SettingsState,
};

const FILE_NAME: &str = "config_general.json";
const DEFAULT_PRESET_KEY: &str = "default_preset";
const PRESET_NAMES_KEY: &str = "preset_names";
const LANGUAGE_KEY: &str = "language";
const HIDDEN_TOOLS_KEY: &str = "hidden_tools";
const FOLDER_SETS_KEY: &str = "folder_sets";
const DEFAULT_FOLDER_SET_KEY: &str = "default_folder_set";

const FLAGS: [(General, &str); 8] = [
    (General::DarkTheme, "dark_theme"),
    (General::ShowOnlyIcons, "show_only_icons"),
    (General::FillColumnWidths, "fill_column_widths"),
    (General::PlaySound, "play_audio_on_scan_completion"),
    (General::ShowNotification, "show_notification_on_scan_completion"),
    (General::LoadWindowSize, "settings_load_windows_size_at_startup"),
    (General::LoadTabSizes, "settings_load_tabs_sizes_at_startup"),
    (General::ManualScale, "use_manual_application_scale"),
];

const SCALE_KEY: &str = "manual_application_scale";
const MIN_SCALE: f32 = 0.5;
const MAX_SCALE: f32 = 3.0;
const WINDOW_WIDTH_KEY: &str = "window_width";
const WINDOW_HEIGHT_KEY: &str = "window_height";
/// The limits Krokiet puts on a stored window size, in units of layout.
const MIN_WINDOW_SIDE: u32 = 100;
const MAX_WINDOW_WIDTH: u32 = 1920 * 4;
const MAX_WINDOW_HEIGHT: u32 = 1080 * 4;

/// Krokiet's short name of each language of `Combo::Language`, in the order of the combo box.
const LANGUAGES: [&str; 27] = [
    "en", "pl", "fr", "it", "ru", "uk", "ko", "cs", "de", "ja", "pt-PT", "pt-BR", "zh-CN", "zh-TW", "es-ES", "no",
    "sv-SE", "ar", "bg", "el", "nl", "ro", "tr", "fa", "hi", "id", "vi",
];

fn file() -> Option<PathBuf> {
    crate::backend::init_paths(None);
    get_config_cache_path().map(|paths| paths.config_folder.join(FILE_NAME))
}

fn read() -> Option<Map<String, Value>> {
    let json = std::fs::read_to_string(file()?).ok()?;
    match serde_json::from_str(&json).ok()? {
        Value::Object(object) => Some(object),
        _ => None,
    }
}

/// The visibility of the choices of the select popup, global in Krokiet.
const SELECT_FLAGS: [(Selector, Pick, &str); 16] = [
    (Selector::Date, Pick::First, "select_show_oldest"),
    (Selector::Date, Pick::Second, "select_show_newest"),
    (Selector::Size, Pick::First, "select_show_smallest_size"),
    (Selector::Size, Pick::Second, "select_show_biggest_size"),
    (Selector::Resolution, Pick::First, "select_show_smallest_resolution"),
    (Selector::Resolution, Pick::Second, "select_show_biggest_resolution"),
    (Selector::Path, Pick::First, "select_show_shortest_path"),
    (Selector::Path, Pick::Second, "select_show_longest_path"),
    (Selector::Date, Pick::ExceptFirst, "select_show_except_oldest"),
    (Selector::Date, Pick::ExceptSecond, "select_show_except_newest"),
    (Selector::Size, Pick::ExceptFirst, "select_show_except_smallest_size"),
    (Selector::Size, Pick::ExceptSecond, "select_show_except_biggest_size"),
    (
        Selector::Resolution,
        Pick::ExceptFirst,
        "select_show_except_smallest_resolution",
    ),
    (
        Selector::Resolution,
        Pick::ExceptSecond,
        "select_show_except_biggest_resolution",
    ),
    (Selector::Path, Pick::ExceptFirst, "select_show_except_shortest_path"),
    (Selector::Path, Pick::ExceptSecond, "select_show_except_longest_path"),
];

/// The id Krokiet stores for a tool: the name of its `ActiveTab`, which calls Music Duplicates "`SimilarMusic`".
fn tool_id(tool: Tool) -> String {
    match tool {
        Tool::MusicDuplicates => "SimilarMusic".to_owned(),
        other => format!("{other:?}"),
    }
}

fn language_index(short_name: &str) -> Option<usize> {
    LANGUAGES
        .iter()
        .position(|known| known.eq_ignore_ascii_case(short_name))
}

/// The names of the presets and the one to start with, as the file has them (normalized, the default being a regular
/// preset); the defaults when there is no file.
pub fn load_preset_list(state: &mut SettingsState) {
    if let Some(object) = read() {
        import_preset_list(state, &object);
    }
}

fn import_preset_list(state: &mut SettingsState, object: &Map<String, Value>) {
    if let Some(names) = object.get(PRESET_NAMES_KEY).and_then(Value::as_array) {
        let names = names
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect::<Vec<_>>();
        state.presets.names = crate::presets::normalize_names(names);
    }
    let regular = state.presets.reserved();
    if let Some(default) = object.get(DEFAULT_PRESET_KEY).and_then(Value::as_u64) {
        state.presets.default = usize::try_from(default).map_or(0, |default| default.min(regular.saturating_sub(1)));
    }
}

fn import(state: &mut SettingsState, object: &Map<String, Value>) {
    for (option, key) in FLAGS {
        let switch = Switch::General(option);
        if let Some(on) = object.get(key).and_then(Value::as_bool)
            && on != state.is_on(switch)
        {
            state.flip(switch);
        }
    }
    if let Some(scale) = object.get(SCALE_KEY).and_then(Value::as_f64) {
        state.scale = (scale as f32).clamp(MIN_SCALE, MAX_SCALE);
    }
    for (selector, pick, key) in SELECT_FLAGS {
        let switch = Switch::Select(selector, pick);
        if let Some(on) = object.get(key).and_then(Value::as_bool)
            && on != state.is_on(switch)
        {
            state.flip(switch);
        }
    }
    if let Some(hidden) = object.get(HIDDEN_TOOLS_KEY).and_then(Value::as_array) {
        let hidden: Vec<&str> = hidden.iter().filter_map(Value::as_str).collect();
        let nothing_left = Tool::ALL.iter().all(|tool| hidden.contains(&tool_id(*tool).as_str()));
        for tool in Tool::ALL {
            let visible = nothing_left || !hidden.contains(&tool_id(tool).as_str());
            let switch = Switch::Visible(tool);
            if visible != state.is_on(switch) {
                state.flip(switch);
            }
        }
    }
    import_scope_sets(state, object);
    import_preset_list(state, object);
    if let Some(index) = object
        .get(LANGUAGE_KEY)
        .and_then(Value::as_str)
        .and_then(language_index)
    {
        state.choices.insert(Combo::Language, index);
    }
}

/// Whether the base file already holds scan scope sets; a file from before them has none and the folders of the
/// preset become the default set.
pub fn has_folder_sets() -> bool {
    read().is_some_and(|object| {
        object
            .get(FOLDER_SETS_KEY)
            .and_then(Value::as_array)
            .is_some_and(|sets| !sets.is_empty())
    })
}

fn import_scope_sets(state: &mut SettingsState, object: &Map<String, Value>) {
    let sets: Vec<FolderSet> = object
        .get(FOLDER_SETS_KEY)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_default();
    if sets.is_empty() {
        return;
    }
    let scope = &mut state.scope;
    scope.sets = sets;
    scope.default_set = object
        .get(DEFAULT_FOLDER_SET_KEY)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    scope.cli_previous_default = None;
    scope.normalize();
}

fn export_scope_sets(state: &SettingsState, object: &mut Map<String, Value>) {
    if let Ok(sets) = serde_json::to_value(state.scope.persisted_sets()) {
        object.insert(FOLDER_SETS_KEY.to_owned(), sets);
    }
    object.insert(
        DEFAULT_FOLDER_SET_KEY.to_owned(),
        Value::String(state.scope.persisted_default().to_owned()),
    );
}

/// Takes the general settings from Krokiet's base file; `false` when there is none.
pub fn load(state: &mut SettingsState) -> bool {
    read().is_some_and(|object| {
        import(state, &object);
        true
    })
}

fn export(state: &SettingsState, object: &mut Map<String, Value>) {
    for (option, key) in FLAGS {
        object.insert(key.to_owned(), Value::Bool(state.is_on(Switch::General(option))));
    }
    for (selector, pick, key) in SELECT_FLAGS {
        object.insert(key.to_owned(), Value::Bool(state.is_on(Switch::Select(selector, pick))));
    }
    object.insert(
        SCALE_KEY.to_owned(),
        Value::from(f64::from(
            (state.scale.clamp(MIN_SCALE, MAX_SCALE) * 100.0).round() / 100.0,
        )),
    );
    let hidden = Tool::ALL
        .iter()
        .filter(|tool| !state.is_on(Switch::Visible(**tool)))
        .map(|tool| Value::String(tool_id(*tool)))
        .collect();
    object.insert(HIDDEN_TOOLS_KEY.to_owned(), Value::Array(hidden));
    object.insert(DEFAULT_PRESET_KEY.to_owned(), Value::from(state.presets.default));
    object.insert(
        PRESET_NAMES_KEY.to_owned(),
        Value::Array(state.presets.names.iter().cloned().map(Value::String).collect()),
    );
    export_scope_sets(state, object);
    if let Some(short_name) = LANGUAGES.get(state.chosen_index(Combo::Language)) {
        object.insert(LANGUAGE_KEY.to_owned(), Value::String((*short_name).to_owned()));
    }
}

/// Writes the general settings into Krokiet's base file, creating it when it does not exist.
pub fn write(state: &SettingsState) -> Result<(), String> {
    let path = file().ok_or("No configuration folder")?;
    let mut object = read().unwrap_or_default();
    export(state, &mut object);
    let json = serde_json::to_string_pretty(&object).map_err(|error| error.to_string())?;
    std::fs::write(&path, json).map_err(|error| format!("Cannot write {}: {error}", path.display()))
}

/// The window size the last run saved, when the general settings ask for it to be loaded at startup.
pub fn saved_window_size() -> Option<(u32, u32)> {
    window_size_of(&read()?)
}

fn window_size_of(object: &Map<String, Value>) -> Option<(u32, u32)> {
    if !object
        .get("settings_load_windows_size_at_startup")
        .and_then(Value::as_bool)?
    {
        return None;
    }
    let side = |key: &str, max: u32| {
        let value = object.get(key)?.as_u64()?;
        Some(u32::try_from(value).unwrap_or(max).clamp(MIN_WINDOW_SIDE, max))
    };
    Some((
        side(WINDOW_WIDTH_KEY, MAX_WINDOW_WIDTH)?,
        side(WINDOW_HEIGHT_KEY, MAX_WINDOW_HEIGHT)?,
    ))
}

/// Remembers the window size in the general settings, next to everything else that file holds.
pub fn write_window_size((width, height): (u32, u32)) -> Result<(), String> {
    let path = file().ok_or("No configuration folder")?;
    let mut object = read().unwrap_or_default();
    object.insert(WINDOW_WIDTH_KEY.to_owned(), Value::from(width));
    object.insert(WINDOW_HEIGHT_KEY.to_owned(), Value::from(height));
    let json = serde_json::to_string_pretty(&object).map_err(|error| error.to_string())?;
    std::fs::write(&path, json).map_err(|error| format!("Cannot write {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_exported_is_imported_and_other_keys_are_left_alone() {
        let mut state = SettingsState::default();
        state.flip(Switch::General(General::DarkTheme));
        state.choices.insert(Combo::Language, 8);
        state.presets.names[2] = "Work".to_owned();
        state.presets.default = 2;
        state.flip(Switch::Visible(Tool::MusicDuplicates));
        let mut object = Map::new();
        object.insert("unknown_key".to_owned(), Value::from(1));
        export(&state, &mut object);
        assert!(object.contains_key("unknown_key"));
        assert_eq!(object[HIDDEN_TOOLS_KEY], serde_json::json!(["SimilarMusic"]));
        assert_eq!(object[DEFAULT_PRESET_KEY], 2);
        assert_eq!(object[LANGUAGE_KEY], "de");

        let mut fresh = SettingsState::default();
        import(&mut fresh, &object);
        assert_eq!(
            fresh.is_on(Switch::General(General::DarkTheme)),
            state.is_on(Switch::General(General::DarkTheme))
        );
        assert_eq!(fresh.chosen_index(Combo::Language), 8);
        assert_eq!(fresh.presets.names[2], "Work");
        assert!(!fresh.is_on(Switch::Visible(Tool::MusicDuplicates)));
        assert!(fresh.is_on(Switch::Visible(Tool::BigFiles)));
        assert_eq!(
            object["select_show_oldest"],
            state.is_on(Switch::Select(Selector::Date, Pick::First))
        );
        assert!(object.contains_key("select_show_except_longest_path"));
    }

    #[test]
    fn the_scan_scope_sets_go_through_the_file() {
        let mut state = SettingsState::default();
        state.scope.create(crate::scope::NewSet::New, "Work");
        state.scope.set_viewed_as_default();
        let mut object = Map::new();
        export(&state, &mut object);
        assert_eq!(object[DEFAULT_FOLDER_SET_KEY], "Work");
        assert_eq!(object[FOLDER_SETS_KEY].as_array().map(Vec::len), Some(2));
        let mut fresh = SettingsState::default();
        import(&mut fresh, &object);
        assert_eq!(fresh.scope.sets, state.scope.sets);
        assert_eq!(fresh.scope.default_set, "Work");
    }

    #[test]
    fn a_file_without_sets_leaves_the_store_alone() {
        let mut state = SettingsState::default();
        import(&mut state, &Map::new());
        assert_eq!(state.scope.sets.len(), 1);
    }

    #[test]
    fn hiding_every_tool_shows_them_all_as_krokiet_does() {
        let hidden: Vec<Value> = Tool::ALL.iter().map(|tool| Value::String(tool_id(*tool))).collect();
        let object = Map::from_iter([(HIDDEN_TOOLS_KEY.to_owned(), Value::Array(hidden))]);
        let mut state = SettingsState::default();
        import(&mut state, &object);
        assert!(Tool::ALL.iter().all(|tool| state.is_on(Switch::Visible(*tool))));
    }

    #[test]
    fn the_reserved_preset_is_never_the_startup_preset() {
        let object: Map<String, Value> =
            serde_json::from_str(r#"{"default_preset": 99, "preset_names": ["A", "B", "CLI Folders"]}"#).unwrap();
        let mut state = SettingsState::default();
        import_preset_list(&mut state, &object);
        assert_eq!(state.presets.names, ["A", "B", "CLI Folders"]);
        assert_eq!(state.presets.default, 1);
    }

    #[test]
    fn any_number_of_presets_goes_through_the_file() {
        let mut state = SettingsState::default();
        state.presets.names = (1..=7)
            .map(|n| format!("P{n}"))
            .chain(["CLI Folders".to_owned()])
            .collect();
        state.presets.default = 5;
        let mut object = Map::new();
        export(&state, &mut object);
        let mut fresh = SettingsState::default();
        import(&mut fresh, &object);
        assert_eq!(fresh.presets.names, state.presets.names);
        assert_eq!(fresh.presets.default, 5);
    }

    #[test]
    fn the_window_size_is_read_only_when_asked_for_and_is_clamped() {
        let mut object = Map::new();
        object.insert("window_width".to_owned(), Value::from(1500));
        object.insert("window_height".to_owned(), Value::from(5));
        assert_eq!(window_size_of(&object), None);
        object.insert("settings_load_windows_size_at_startup".to_owned(), Value::Bool(true));
        assert_eq!(window_size_of(&object), Some((1500, MIN_WINDOW_SIDE)));
    }

    #[test]
    fn the_manual_scale_goes_through_the_file() {
        let mut state = SettingsState {
            scale: 1.5,
            ..SettingsState::default()
        };
        state.flip(Switch::General(General::ManualScale));
        let mut object = Map::new();
        export(&state, &mut object);
        let mut fresh = SettingsState::default();
        import(&mut fresh, &object);
        assert!((fresh.scale - 1.5).abs() < f32::EPSILON);
        assert!(fresh.is_on(Switch::General(General::ManualScale)));
    }

    #[test]
    fn a_file_in_the_layout_krokiet_writes_is_understood() {
        let object: Map<String, Value> = serde_json::from_str(
            r#"{"default_preset": 2, "window_width": 1280, "window_height": 720, "language": "pl", "dark_theme": true,
            "show_only_icons": true, "hidden_tools": ["BadNames"], "settings_load_windows_size_at_startup": true,
            "settings_load_tabs_sizes_at_startup": false, "fill_column_widths": false,
            "manual_application_scale": 1.25, "use_manual_application_scale": true,
            "play_audio_on_scan_completion": false, "show_notification_on_scan_completion": true,
            "select_show_oldest": false}"#,
        )
        .unwrap();
        let mut state = SettingsState::default();
        import(&mut state, &object);
        assert!(state.is_on(Switch::General(General::DarkTheme)));
        assert!(state.is_on(Switch::General(General::ShowOnlyIcons)));
        assert!(!state.is_on(Switch::General(General::LoadTabSizes)));
        assert!(state.is_on(Switch::General(General::ManualScale)));
        assert!((state.scale - 1.25).abs() < f32::EPSILON);
        assert!(!state.is_on(Switch::Visible(Tool::BadNames)));
        assert_eq!(state.chosen_index(Combo::Language), language_index("pl").unwrap());
        assert_eq!(window_size_of(&object), Some((1280, 720)));
    }
}
