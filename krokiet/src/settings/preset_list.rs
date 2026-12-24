use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use log::error;
use slint::{ComponentHandle, Model, ModelRc};

use crate::{
    Callabler, MainWindow, Settings,
    common::create_vec_model_from_vec_string,
    flk,
    settings::{
        folder_sets::default_set_values,
        get_config_file,
        model::{DEFAULT_REGULAR_PRESETS, MAX_REGULAR_PRESETS, PRESET_NAME_RESERVED, SettingsCustom},
        preset_file_name,
        preset_state::{mark_preset_clean, refresh_preset_dirty},
        save_data_to_file,
        scope::collect_preset_settings,
        set_settings_to_gui,
    },
};

const MIN_ENTRIES: usize = 2;

pub fn default_preset_names() -> Vec<String> {
    let mut names = (1..=DEFAULT_REGULAR_PRESETS)
        .map(|i| format!("Preset {i}"))
        .collect::<Vec<_>>();
    names.push(PRESET_NAME_RESERVED.to_string());
    names
}

/// The list always ends with the reserved entry used by the command line mode, and has at least one regular preset
pub fn normalize_preset_names(mut names: Vec<String>) -> Vec<String> {
    if names.is_empty() {
        return default_preset_names();
    }
    if names.len() > MAX_REGULAR_PRESETS + 1 {
        let reserved = names.pop().unwrap_or_else(|| PRESET_NAME_RESERVED.to_string());
        names.truncate(MAX_REGULAR_PRESETS);
        names.push(reserved);
    }
    if names.len() < MIN_ENTRIES {
        names.push(PRESET_NAME_RESERVED.to_string());
    }
    names
}

pub const fn reserved_idx(entries: usize) -> usize {
    entries.saturating_sub(1)
}

pub const fn regular_count(entries: usize) -> usize {
    entries.saturating_sub(1)
}

pub fn copy_name(name: &str, taken: &[String]) -> String {
    let first = flk!("settings_preset_copy_name", name = name);
    if !taken.contains(&first) {
        return first;
    }
    (2..=taken.len() + 2)
        .map(|i| format!("{first} {i}"))
        .find(|candidate| !taken.contains(candidate))
        .unwrap_or(first)
}

fn rename_if_exists(from: &Path, to: &Path) {
    if let Err(e) = fs::rename(from, to)
        && e.kind() != ErrorKind::NotFound
    {
        error!("Cannot rename preset file {} to {} - {e}", from.display(), to.display());
    }
}

fn config_dir() -> Option<PathBuf> {
    get_config_file(0)?.parent().map(Path::to_path_buf)
}

/// Opens a free slot at `position` by moving the file of the reserved preset (and any later one) one place up
pub fn open_slot(dir: &Path, position: usize, entries: usize) {
    for index in (position..entries).rev() {
        rename_if_exists(
            &dir.join(preset_file_name(index)),
            &dir.join(preset_file_name(index + 1)),
        );
    }
}

/// Removes the file of `position` and moves the later ones one place down
pub fn close_slot(dir: &Path, position: usize, entries: usize) {
    let file = dir.join(preset_file_name(position));
    if let Err(e) = fs::remove_file(&file)
        && e.kind() != ErrorKind::NotFound
    {
        error!("Cannot remove preset file {} - {e}", file.display());
    }
    for index in position + 1..entries {
        rename_if_exists(
            &dir.join(preset_file_name(index)),
            &dir.join(preset_file_name(index - 1)),
        );
    }
}

fn names(app: &MainWindow) -> Vec<String> {
    app.global::<Settings>()
        .get_settings_presets()
        .iter()
        .map(|name| name.to_string())
        .collect()
}

fn set_names(app: &MainWindow, names: Vec<String>) {
    app.global::<Settings>()
        .set_settings_presets(ModelRc::new(create_vec_model_from_vec_string(names)));
}

fn report(app: &MainWindow, text: String) {
    app.set_text_summary_text(text.into());
}

fn add_preset(app: &MainWindow, name_for: impl FnOnce(&[String]) -> String, custom: &SettingsCustom, reload: bool) {
    let mut list = names(app);
    if regular_count(list.len()) >= MAX_REGULAR_PRESETS {
        report(app, flk!("rust_cannot_add_preset"));
        return;
    }
    let position = reserved_idx(list.len());
    if let Some(dir) = config_dir() {
        open_slot(&dir, position, list.len());
    }
    if let Err(e) = save_data_to_file(get_config_file(position as i32), custom) {
        error!("Cannot save the new preset - {e}");
    }
    let name = name_for(&list);
    list.insert(position, name);
    set_names(app, list);
    app.global::<Settings>().set_settings_preset_idx(position as i32);
    if reload {
        set_settings_to_gui(app, custom, None);
    }
    mark_preset_clean(app);
    report(app, flk!("rust_created_preset", preset_idx = (position + 1)));
}

fn new_preset(app: &MainWindow) {
    if refresh_preset_dirty(app) {
        report(app, flk!("settings_preset_unsaved"));
        return;
    }
    let position = reserved_idx(names(app).len());
    let mut custom = SettingsCustom::default();
    let values = default_set_values();
    custom.included_paths = values.folders.included;
    custom.included_paths_referenced = values.folders.referenced;
    custom.excluded_paths = values.folders.excluded;
    add_preset(app, |_| format!("Preset {}", position + 1), &custom, true);
}

fn duplicate_preset(app: &MainWindow) {
    if refresh_preset_dirty(app) {
        report(app, flk!("settings_preset_unsaved"));
        return;
    }
    let current = app.global::<Settings>().get_settings_preset_idx();
    let source_name = names(app).get(current as usize).cloned().unwrap_or_default();
    let custom = collect_preset_settings(app);
    add_preset(app, |taken| copy_name(&source_name, taken), &custom, false);
}

/// Position of the default preset after the one at `deleted` left the list
const fn default_after_delete(default: i32, deleted: usize) -> i32 {
    let deleted = deleted as i32;
    if default > deleted {
        default - 1
    } else if default == deleted {
        0
    } else {
        default
    }
}

fn set_default_preset(app: &MainWindow) {
    let settings = app.global::<Settings>();
    let current = settings.get_settings_preset_idx();
    if (current as usize) < reserved_idx(names(app).len()) {
        settings.set_default_preset_idx(current);
    }
}

fn delete_preset(app: &MainWindow) {
    let settings = app.global::<Settings>();
    let mut list = names(app);
    let current = settings.get_settings_preset_idx() as usize;
    if current >= reserved_idx(list.len()) || regular_count(list.len()) <= 1 {
        report(app, flk!("rust_cannot_delete_preset"));
        return;
    }
    if let Some(dir) = config_dir() {
        close_slot(&dir, current, list.len());
    }
    list.remove(current);
    settings.set_default_preset_idx(default_after_delete(settings.get_default_preset_idx(), current));
    let new_current = current.min(reserved_idx(list.len()).saturating_sub(1));
    set_names(app, list);
    settings.set_settings_preset_idx(new_current as i32);
    settings.set_settings_preset_committed_idx(new_current as i32);
    app.global::<Callabler>().invoke_changed_settings_preset();
    report(app, flk!("rust_deleted_preset", preset_idx = (current + 1)));
}

pub(crate) fn connect_preset_list(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>().on_new_preset(move || {
        new_preset(&a.upgrade().expect("Failed to upgrade app :("));
    });
    let a = app.as_weak();
    app.global::<Callabler>().on_duplicate_preset(move || {
        duplicate_preset(&a.upgrade().expect("Failed to upgrade app :("));
    });
    let a = app.as_weak();
    app.global::<Callabler>().on_set_default_preset(move || {
        set_default_preset(&a.upgrade().expect("Failed to upgrade app :("));
    });
    let a = app.as_weak();
    app.global::<Callabler>().on_delete_preset(move || {
        delete_preset(&a.upgrade().expect("Failed to upgrade app :("));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_list_gets_defaults_with_reserved_entry_last() {
        let names = normalize_preset_names(Vec::new());
        assert_eq!(names.len(), DEFAULT_REGULAR_PRESETS + 1);
        assert_eq!(names.last().map(String::as_str), Some(PRESET_NAME_RESERVED));
    }

    #[test]
    fn single_entry_is_kept_as_regular_preset() {
        let names = normalize_preset_names(vec!["Work".into()]);
        assert_eq!(names, vec!["Work".to_string(), PRESET_NAME_RESERVED.to_string()]);
    }

    #[test]
    fn legacy_eleven_entries_stay_unchanged() {
        let legacy = (1..=10)
            .map(|i| format!("Preset {i}"))
            .chain([PRESET_NAME_RESERVED.to_string()])
            .collect::<Vec<_>>();
        assert_eq!(normalize_preset_names(legacy.clone()), legacy);
    }

    #[test]
    fn too_long_list_is_truncated() {
        let mut input = vec!["x".to_string(); MAX_REGULAR_PRESETS + 20];
        input.push(PRESET_NAME_RESERVED.to_string());
        let names = normalize_preset_names(input);
        assert_eq!(names.len(), MAX_REGULAR_PRESETS + 1);
        assert_eq!(names.last().map(String::as_str), Some(PRESET_NAME_RESERVED));
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("krokiet_preset_list_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_presets(dir: &Path, contents: &[&str]) {
        for (index, content) in contents.iter().enumerate() {
            fs::write(dir.join(preset_file_name(index)), content).unwrap();
        }
    }

    fn read_presets(dir: &Path, count: usize) -> Vec<Option<String>> {
        (0..count)
            .map(|index| fs::read_to_string(dir.join(preset_file_name(index))).ok())
            .collect()
    }

    #[test]
    fn opening_a_slot_moves_the_reserved_preset_up() {
        let dir = temp_dir("open");
        write_presets(&dir, &["a", "b", "cli"]);
        open_slot(&dir, 2, 3);
        assert_eq!(
            read_presets(&dir, 4),
            vec![Some("a".into()), Some("b".into()), None, Some("cli".into())]
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn closing_a_slot_moves_later_presets_down() {
        let dir = temp_dir("close");
        write_presets(&dir, &["a", "b", "c", "cli"]);
        close_slot(&dir, 1, 4);
        assert_eq!(
            read_presets(&dir, 4),
            vec![Some("a".into()), Some("c".into()), Some("cli".into()), None]
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_files_do_not_break_shifting() {
        let dir = temp_dir("missing");
        write_presets(&dir, &["a"]);
        open_slot(&dir, 1, 3);
        close_slot(&dir, 0, 3);
        assert_eq!(read_presets(&dir, 3), vec![None, None, None]);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn default_preset_follows_deletions() {
        assert_eq!(default_after_delete(3, 1), 2);
        assert_eq!(default_after_delete(1, 1), 0);
        assert_eq!(default_after_delete(0, 2), 0);
    }

    #[test]
    fn copy_name_avoids_taken_names() {
        let first = copy_name("Work", &[]);
        let second = copy_name("Work", std::slice::from_ref(&first));
        assert_ne!(first, second);
    }

    #[test]
    fn reserved_entry_is_the_last_one() {
        assert_eq!(reserved_idx(11), 10);
        assert_eq!(regular_count(11), 10);
        assert_eq!(regular_count(2), 1);
    }
}
