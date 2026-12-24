use slint::{ComponentHandle, ModelRc};

use crate::{
    Callabler, FolderSetAction, MainWindow, Settings,
    common::create_vec_model_from_vec_string,
    flk,
    settings::{
        folder_text,
        model::SettingsCustom,
        scope::{self, EditedTexts, STORE, ScopeStore, scope_from_custom, tool_defaults_for_key, tool_title},
        scope_model::{FolderSet, ScopeField, ScopeValues},
    },
};

const IMPORTED_SET_NAME: &str = "Imported";

fn report(app: &MainWindow, text: String) {
    app.set_text_summary_text(text.into());
}

pub(super) fn to_gui(app: &MainWindow) {
    let (names, preset_idx, tool_idx, preset_name, tool_name, default_name, preset_is_default, copy_name, tool_own) =
        STORE.with_borrow(|store| {
            let names = store
                .sets
                .iter()
                .map(|set| {
                    if set.name == store.default_set {
                        flk!("scope_folder_set_default_suffix", name = set.name.as_str())
                    } else {
                        set.name.clone()
                    }
                })
                .collect::<Vec<_>>();
            let tool_set = store.base_name(&store.active_tool());
            (
                names,
                store.set_index(&store.viewed_set).unwrap_or_default() as i32,
                store.set_index(&tool_set).unwrap_or_default() as i32,
                store.viewed_set.clone(),
                tool_set,
                store.default_set.clone(),
                store.viewed_set == store.default_set,
                flk!("settings_preset_copy_name", name = store.viewed_set.as_str()),
                store.active_tool().set.is_some(),
            )
        });
    let settings = app.global::<Settings>();
    settings.set_folder_set_names(ModelRc::new(create_vec_model_from_vec_string(names)));
    settings.set_preset_folder_set_idx(preset_idx);
    settings.set_scope_folder_set_idx(tool_idx);
    settings.set_preset_folder_set_name(preset_name.into());
    settings.set_scope_folder_set_name(tool_name.into());
    settings.set_default_folder_set_name(default_name.into());
    settings.set_preset_folder_set_is_default(preset_is_default);
    settings.set_preset_folder_set_copy_name(copy_name.into());
    settings.set_scope_set_own(tool_own);
}

pub(crate) fn init(sets: Vec<FolderSet>, default_set: Option<String>) {
    STORE.with_borrow_mut(|store| {
        store.sets = sets;
        store.default_set = default_set.unwrap_or_default();
        store.normalize();
    });
}

pub(crate) fn all() -> Vec<FolderSet> {
    STORE.with_borrow(|store| {
        store
            .sets
            .iter()
            .filter(|set| store.cli_previous_default.is_none() || set.name != IMPORTED_SET_NAME)
            .cloned()
            .collect()
    })
}

pub(crate) fn default_set_name() -> Option<String> {
    STORE.with_borrow(|store| {
        let name = store.cli_previous_default.as_ref().unwrap_or(&store.default_set);
        (!name.is_empty()).then(|| name.clone())
    })
}

/// A configuration written before the sets existed has no set, so the default one takes over its scan scope
pub(crate) fn seed_default_from_preset(custom: &SettingsCustom) {
    STORE.with_borrow_mut(|store| {
        store.normalize();
        if let Some(index) = store.set_index(&store.default_set) {
            store.sets[index].values = scope_from_custom(custom);
        }
    });
}

/// Values a newly created preset file starts with
pub(crate) fn default_set_values() -> ScopeValues {
    STORE.with_borrow(ScopeStore::default_values)
}

/// Folders given on the command line are used through a set that becomes the default for this run
pub(super) fn adopt_cli_values(store: &mut ScopeStore, values: ScopeValues) {
    if store.set_values(&store.default_set) == values {
        return;
    }
    match store.set_index(IMPORTED_SET_NAME) {
        Some(index) => store.sets[index].values = values,
        None => store.sets.push(FolderSet {
            name: IMPORTED_SET_NAME.to_string(),
            values,
        }),
    }
    if store.cli_previous_default.is_none() {
        store.cli_previous_default = Some(store.default_set.clone());
    }
    store.default_set = IMPORTED_SET_NAME.to_string();
    store.viewed_set = IMPORTED_SET_NAME.to_string();
}

fn select_preset(app: &MainWindow, index: i32) {
    scope::flush(app);
    STORE.with_borrow_mut(|store| {
        if let Some(set) = usize::try_from(index).ok().and_then(|i| store.sets.get(i)) {
            store.viewed_set = set.name.clone();
        }
    });
    scope::apply(app);
}

fn select_for_tool(app: &MainWindow, index: i32) {
    scope::flush(app);
    STORE.with_borrow_mut(|store| {
        let Some(name) = usize::try_from(index)
            .ok()
            .and_then(|i| store.sets.get(i))
            .map(|set| set.name.clone())
        else {
            return;
        };
        let Some(key) = store.active_key() else {
            return;
        };
        store.overrides.entry(key.to_string()).or_default().set = Some(name);
    });
    scope::apply(app);
}

fn set_tool_override(app: &MainWindow, own: bool) {
    scope::flush(app);
    STORE.with_borrow_mut(|store| {
        let Some(key) = store.active_key() else {
            return;
        };
        let current = store.base_name(&store.active_tool());
        store.overrides.entry(key.to_string()).or_default().set = own.then_some(current);
    });
    scope::apply(app);
}

fn create(app: &MainWindow, action: FolderSetAction, name: &str) {
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    scope::flush(app);
    if STORE.with_borrow(|store| store.set_index(name).is_some()) {
        report(app, flk!("rust_folder_set_exists", name = name));
        return;
    }
    STORE.with_borrow_mut(|store| match action {
        FolderSetAction::New => {
            store.sets.push(FolderSet {
                name: name.to_string(),
                values: ScopeValues::default(),
            });
            store.viewed_set = name.to_string();
        }
        FolderSetAction::Duplicate => {
            let values = store.viewed_values();
            store.sets.push(FolderSet {
                name: name.to_string(),
                values,
            });
            store.viewed_set = name.to_string();
        }
        FolderSetAction::SaveForTool => {
            let tool = store.active_tool();
            let Some(key) = store.active_key() else {
                return;
            };
            store.sets.push(FolderSet {
                name: name.to_string(),
                values: store.effective(&tool),
            });
            let mut reset = tool_defaults_for_key(key);
            reset.set = Some(name.to_string());
            store.overrides.insert(key.to_string(), reset);
        }
        FolderSetAction::Rename => {}
    });
    scope::apply(app);
}

fn rename(app: &MainWindow, new_name: &str) {
    let new_name = new_name.trim();
    scope::flush(app);
    let old_name = STORE.with_borrow(|store| store.viewed_set.clone());
    if new_name.is_empty() || new_name == old_name {
        return;
    }
    if STORE.with_borrow(|store| store.set_index(new_name).is_some()) {
        report(app, flk!("rust_folder_set_exists", name = new_name));
        return;
    }
    STORE.with_borrow_mut(|store| {
        for set in store.sets.iter_mut().filter(|set| set.name == old_name) {
            set.name = new_name.to_string();
        }
        if store.default_set == old_name {
            store.default_set = new_name.to_string();
        }
        store.viewed_set = new_name.to_string();
        for tool in store
            .overrides
            .values_mut()
            .filter(|tool| tool.set.as_deref() == Some(old_name.as_str()))
        {
            tool.set = Some(new_name.to_string());
        }
    });
    scope::apply(app);
}

fn request_delete(app: &MainWindow) {
    let text = STORE.with_borrow(|store| {
        let mut users = store
            .users_of(&store.viewed_set)
            .into_iter()
            .map(tool_title)
            .collect::<Vec<_>>();
        if users.is_empty() {
            users.push(flk!("scope_set_user_none"));
        }
        flk!(
            "popup_delete_folder_set_text",
            name = store.viewed_set.as_str(),
            users = users.join(", "),
            default = store.default_set.as_str()
        )
    });
    app.global::<Settings>().set_folder_set_delete_text(text.into());
}

fn delete(app: &MainWindow) {
    scope::flush(app);
    STORE.with_borrow_mut(|store| {
        let name = store.viewed_set.clone();
        if name == store.default_set {
            return;
        }
        store.sets.retain(|set| set.name != name);
        store.viewed_set.clone_from(&store.default_set);
        for tool in store
            .overrides
            .values_mut()
            .filter(|tool| tool.set.as_deref() == Some(name.as_str()))
        {
            tool.set = None;
        }
    });
    scope::apply(app);
}

fn set_default(app: &MainWindow) {
    scope::flush(app);
    STORE.with_borrow_mut(|store| {
        store.default_set.clone_from(&store.viewed_set);
        store.cli_previous_default = None;
    });
    scope::apply(app);
}

fn reset_preset_field(app: &MainWindow, index: i32) {
    let Some(field) = ScopeField::from_index(index) else {
        return;
    };
    scope::flush(app);
    STORE.with_borrow_mut(|store| {
        if let Some(set_index) = store.set_index(&store.viewed_set) {
            store.sets[set_index]
                .values
                .copy_field_from(field, &ScopeValues::default());
        }
    });
    scope::apply(app);
}

fn preset_folders_edited(app: &MainWindow) {
    let settings = app.global::<Settings>();
    let folders = folder_text::parse(
        settings.get_preset_included_text().as_str(),
        settings.get_preset_excluded_text().as_str(),
    );
    scope::flush(app);
    STORE.with_borrow_mut(|store| {
        if let Some(index) = store.set_index(&store.viewed_set) {
            store.sets[index].values.folders = folders;
        }
    });
    scope::apply_keeping_texts(app, EditedTexts::Preset);
}

fn tool_folders_edited(app: &MainWindow) {
    let settings = app.global::<Settings>();
    let folders = folder_text::parse(
        settings.get_scope_included_text().as_str(),
        settings.get_scope_excluded_text().as_str(),
    );
    scope::folders_to_gui(app, &folders);
    scope::flush(app);
    scope::apply_keeping_texts(app, EditedTexts::Tool);
}

pub(crate) fn connect(app: &MainWindow) {
    let callabler = app.global::<Callabler>();
    let a = app.as_weak();
    callabler.on_scope_folder_set_selected(move |index| {
        select_for_tool(&a.upgrade().expect("Failed to upgrade app :("), index);
    });
    let a = app.as_weak();
    callabler.on_scope_set_override_changed(move |own| {
        set_tool_override(&a.upgrade().expect("Failed to upgrade app :("), own);
    });
    let a = app.as_weak();
    callabler.on_scope_preset_folder_set_selected(move |index| {
        select_preset(&a.upgrade().expect("Failed to upgrade app :("), index);
    });
    let a = app.as_weak();
    callabler.on_scope_folder_set_name_confirmed(move |action, name| {
        let app = a.upgrade().expect("Failed to upgrade app :(");
        match action {
            FolderSetAction::Rename => rename(&app, name.as_str()),
            FolderSetAction::New | FolderSetAction::Duplicate | FolderSetAction::SaveForTool => {
                create(&app, action, name.as_str());
            }
        }
    });
    let a = app.as_weak();
    callabler.on_scope_request_delete_folder_set(move || {
        request_delete(&a.upgrade().expect("Failed to upgrade app :("));
    });
    let a = app.as_weak();
    callabler.on_scope_delete_folder_set(move || {
        delete(&a.upgrade().expect("Failed to upgrade app :("));
    });
    let a = app.as_weak();
    callabler.on_scope_set_default_folder_set(move || {
        set_default(&a.upgrade().expect("Failed to upgrade app :("));
    });
    let a = app.as_weak();
    callabler.on_scope_reset_preset_field(move |field| {
        reset_preset_field(&a.upgrade().expect("Failed to upgrade app :("), field);
    });
    let a = app.as_weak();
    callabler.on_scope_preset_folders_edited(move || {
        preset_folders_edited(&a.upgrade().expect("Failed to upgrade app :("));
    });
    let a = app.as_weak();
    callabler.on_scope_tool_folders_edited(move || {
        tool_folders_edited(&a.upgrade().expect("Failed to upgrade app :("));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store_with_default() -> ScopeStore {
        let mut store = ScopeStore::default();
        store.normalize();
        store
    }

    #[test]
    fn normalize_creates_the_default_set() {
        let store = store_with_default();
        assert_eq!(store.sets.len(), 1);
        assert_eq!(store.default_set, store.viewed_set);
    }

    #[test]
    fn cli_values_equal_to_the_default_keep_it() {
        let mut store = store_with_default();
        let values = store.default_values();
        adopt_cli_values(&mut store, values);
        assert_eq!(store.sets.len(), 1);
    }

    #[test]
    fn different_cli_values_create_the_imported_set_once() {
        let mut store = store_with_default();
        let values = ScopeValues {
            allowed_extensions: "jpg".into(),
            ..ScopeValues::default()
        };
        adopt_cli_values(&mut store, values.clone());
        adopt_cli_values(&mut store, values);
        assert_eq!(store.sets.len(), 2);
        assert_eq!(store.default_set, IMPORTED_SET_NAME);
    }

    #[test]
    fn cli_set_is_not_persisted() {
        STORE.with_borrow_mut(|store| {
            *store = store_with_default();
            let values = ScopeValues {
                allowed_extensions: "jpg".into(),
                ..ScopeValues::default()
            };
            adopt_cli_values(store, values);
        });
        assert_eq!(all().len(), 1);
        assert_eq!(
            default_set_name().as_deref(),
            Some(crate::settings::scope::DEFAULT_SET_NAME)
        );
    }

    #[test]
    fn unknown_sets_fall_back_to_the_default() {
        let mut store = store_with_default();
        store.viewed_set = "gone".into();
        store.overrides.entry("big_files".into()).or_default().set = Some("gone".into());
        store.normalize();
        assert_eq!(store.viewed_set, store.default_set);
        assert_eq!(store.overrides["big_files"].set, None);
    }
}
