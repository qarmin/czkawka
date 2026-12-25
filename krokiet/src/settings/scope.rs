use std::{cell::RefCell, collections::BTreeMap};

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::{
    ActiveTab, Callabler, GuiState, MainWindow, ScopeState, Settings, ToolOwnScope,
    common::{create_excluded_paths_model_from_pathbuf, create_included_paths_model_from_pathbuf},
    flk,
    settings::{
        collect_settings, folder_sets, folder_text,
        model::SettingsCustom,
        scope_model::{FolderScope, FolderSet, SCOPE_FIELD_COUNT, ScopeField, ScopeValues, ToolScopeOverride},
    },
};

const TOOL_KEYS: [(ActiveTab, &str); 16] = [
    (ActiveTab::DuplicateFiles, "duplicate_files"),
    (ActiveTab::EmptyFolders, "empty_folders"),
    (ActiveTab::BigFiles, "big_files"),
    (ActiveTab::EmptyFiles, "empty_files"),
    (ActiveTab::TemporaryFiles, "temporary_files"),
    (ActiveTab::SimilarImages, "similar_images"),
    (ActiveTab::SimilarVideos, "similar_videos"),
    (ActiveTab::SimilarMusic, "similar_music"),
    (ActiveTab::InvalidSymlinks, "invalid_symlinks"),
    (ActiveTab::BrokenFiles, "broken_files"),
    (ActiveTab::BadExtensions, "bad_extensions"),
    (ActiveTab::BadNames, "bad_names"),
    (ActiveTab::ExifRemover, "exif_remover"),
    (ActiveTab::VideoOptimizer, "video_optimizer"),
    (ActiveTab::DiskUsage, "disk_usage"),
    (ActiveTab::FileSearch, "file_search"),
];

/// Tools that measure or list everything, so by default they do not skip any excluded items
const WITHOUT_EXCLUDED_ITEMS_BY_DEFAULT: [ActiveTab; 2] = [ActiveTab::DiskUsage, ActiveTab::FileSearch];

pub(super) const DEFAULT_SET_NAME: &str = "Main";

#[derive(Default)]
pub(super) struct ScopeStore {
    pub(super) sets: Vec<FolderSet>,
    pub(super) default_set: String,
    /// Default set before the command line folders replaced it for this run only
    pub(super) cli_previous_default: Option<String>,
    /// The set shown in the Search section; it only selects what is displayed and edited there
    pub(super) viewed_set: String,
    pub(super) overrides: BTreeMap<String, ToolScopeOverride>,
    pub(super) active: Option<ActiveTab>,
}

impl ScopeStore {
    pub(super) fn active_key(&self) -> Option<&'static str> {
        self.active.and_then(tool_key)
    }

    pub(super) fn set_index(&self, name: &str) -> Option<usize> {
        self.sets.iter().position(|set| set.name == name)
    }

    /// Keeps the invariants: a default set exists, the preset and the tools point only to existing sets
    pub(super) fn normalize(&mut self) {
        if self.set_index(&self.default_set).is_none() {
            if let Some(first) = self.sets.first() {
                self.default_set = first.name.clone();
            } else {
                self.default_set = DEFAULT_SET_NAME.to_string();
                self.sets.push(FolderSet {
                    name: DEFAULT_SET_NAME.to_string(),
                    values: ScopeValues::default(),
                });
            }
        }
        if self.set_index(&self.viewed_set).is_none() {
            self.viewed_set.clone_from(&self.default_set);
        }
        let known = self.sets.iter().map(|set| set.name.clone()).collect::<Vec<_>>();
        for tool in self.overrides.values_mut() {
            if tool.set.as_ref().is_some_and(|name| !known.contains(name)) {
                tool.set = None;
            }
        }
    }

    pub(super) fn set_values(&self, name: &str) -> ScopeValues {
        self.set_index(name)
            .map_or_default(|index| self.sets[index].values.clone())
    }

    pub(super) fn default_values(&self) -> ScopeValues {
        self.set_values(&self.default_set)
    }

    pub(super) fn viewed_values(&self) -> ScopeValues {
        self.set_values(&self.viewed_set)
    }

    pub(super) fn base_name(&self, tool: &ToolScopeOverride) -> String {
        tool.set.clone().unwrap_or_else(|| self.default_set.clone())
    }

    pub(super) fn effective(&self, tool: &ToolScopeOverride) -> ScopeValues {
        self.set_values(&self.base_name(tool)).with_override(tool)
    }

    pub(super) fn active_tool(&self) -> ToolScopeOverride {
        self.active_key()
            .and_then(|key| self.overrides.get(key).cloned())
            .unwrap_or_default()
    }

    /// Tools that picked the set themselves
    pub(super) fn users_of(&self, name: &str) -> Vec<ActiveTab> {
        TOOL_KEYS
            .iter()
            .filter(|(_, key)| self.overrides.get(*key).and_then(|tool| tool.set.as_deref()) == Some(name))
            .map(|(tab, _)| *tab)
            .collect()
    }
}

thread_local! {
    pub(super) static STORE: RefCell<ScopeStore> = RefCell::new(ScopeStore::default());
}

fn tool_key(tab: ActiveTab) -> Option<&'static str> {
    TOOL_KEYS.iter().find(|(t, _)| *t == tab).map(|(_, key)| *key)
}

pub(super) fn tool_defaults_for_key(key: &str) -> ToolScopeOverride {
    let without_excluded_items = WITHOUT_EXCLUDED_ITEMS_BY_DEFAULT
        .iter()
        .any(|tab| tool_key(*tab) == Some(key));
    ToolScopeOverride {
        excluded_items: without_excluded_items.then(String::new),
        ..ToolScopeOverride::default()
    }
}

fn has_own_defaults(key: &str) -> bool {
    !tool_defaults_for_key(key).is_empty()
}

fn field_state(tool: &ToolScopeOverride, defaults: &ToolScopeOverride, field: ScopeField) -> ScopeState {
    if !tool.is_own(field) {
        ScopeState::Linked
    } else if tool.field_matches(defaults, field) {
        ScopeState::ToolDefault
    } else {
        ScopeState::Changed
    }
}

pub(super) fn scope_from_custom(custom: &SettingsCustom) -> ScopeValues {
    ScopeValues {
        folders: FolderScope {
            included: custom.included_paths.clone(),
            referenced: custom.included_paths_referenced.clone(),
            excluded: custom.excluded_paths.clone(),
        },
        excluded_items: custom.excluded_items.clone(),
        allowed_extensions: custom.allowed_extensions.clone(),
        excluded_extensions: custom.excluded_extensions.clone(),
        minimum_file_size: custom.minimum_file_size,
        maximum_file_size: custom.maximum_file_size,
    }
}

fn scope_to_custom(scope: &ScopeValues, custom: &mut SettingsCustom) {
    custom.included_paths = scope.folders.included.clone();
    custom.included_paths_referenced = scope.folders.referenced.clone();
    custom.excluded_paths = scope.folders.excluded.clone();
    custom.excluded_items = scope.excluded_items.clone();
    custom.allowed_extensions = scope.allowed_extensions.clone();
    custom.excluded_extensions = scope.excluded_extensions.clone();
    custom.minimum_file_size = scope.minimum_file_size;
    custom.maximum_file_size = scope.maximum_file_size;
}

pub(super) fn scope_from_gui(app: &MainWindow) -> ScopeValues {
    scope_from_custom(&collect_settings(app))
}

pub(super) fn folders_to_gui(app: &MainWindow, folders: &FolderScope) {
    let settings = app.global::<Settings>();
    settings.set_included_paths_model(create_included_paths_model_from_pathbuf(
        &folders.included,
        &folders.referenced,
    ));
    settings.set_excluded_paths_model(create_excluded_paths_model_from_pathbuf(&folders.excluded));
}

fn scope_to_gui(app: &MainWindow, scope: &ScopeValues) {
    let settings = app.global::<Settings>();
    folders_to_gui(app, &scope.folders);
    settings.set_excluded_items(scope.excluded_items.clone().into());
    settings.set_allowed_extensions(scope.allowed_extensions.clone().into());
    settings.set_excluded_extensions(scope.excluded_extensions.clone().into());
    settings.set_minimum_file_size(scope.minimum_file_size.to_string().into());
    settings.set_maximum_file_size(scope.maximum_file_size.to_string().into());
}

fn field_label(field: ScopeField) -> String {
    match field {
        ScopeField::Folders => flk!("scope_field_folders"),
        ScopeField::ExcludedItems => flk!("scope_field_excluded_items"),
        ScopeField::AllowedExtensions => flk!("scope_field_allowed_extensions"),
        ScopeField::ExcludedExtensions => flk!("scope_field_excluded_extensions"),
        ScopeField::MinimumSize => flk!("scope_field_minimum_size"),
        ScopeField::MaximumSize => flk!("scope_field_maximum_size"),
    }
}

fn field_applies(tab: ActiveTab, field: ScopeField) -> bool {
    let own_scan = matches!(
        tab,
        ActiveTab::EmptyFolders | ActiveTab::TemporaryFiles | ActiveTab::DiskUsage | ActiveTab::FileSearch
    );
    let fixed_size = own_scan || matches!(tab, ActiveTab::BigFiles | ActiveTab::EmptyFiles);
    match field {
        ScopeField::Folders | ScopeField::ExcludedItems => true,
        ScopeField::AllowedExtensions | ScopeField::ExcludedExtensions => !own_scan,
        ScopeField::MinimumSize | ScopeField::MaximumSize => !fixed_size,
    }
}

fn current_tool_tab(app: &MainWindow) -> Option<ActiveTab> {
    let tab = app.global::<GuiState>().get_active_tab();
    tool_key(tab).map(|_| tab)
}

pub(super) fn tool_title(tab: ActiveTab) -> String {
    match tab {
        ActiveTab::DuplicateFiles => flk!("tool_duplicate_files"),
        ActiveTab::EmptyFolders => flk!("tool_empty_folders"),
        ActiveTab::BigFiles => flk!("tool_big_files"),
        ActiveTab::EmptyFiles => flk!("tool_empty_files"),
        ActiveTab::TemporaryFiles => flk!("tool_temporary_files"),
        ActiveTab::SimilarImages => flk!("tool_similar_images"),
        ActiveTab::SimilarVideos => flk!("tool_similar_videos"),
        ActiveTab::SimilarMusic => flk!("tool_music_duplicates"),
        ActiveTab::InvalidSymlinks => flk!("tool_invalid_symlinks"),
        ActiveTab::BrokenFiles => flk!("tool_broken_files"),
        ActiveTab::BadExtensions => flk!("tool_bad_extensions"),
        ActiveTab::BadNames => flk!("tool_bad_names"),
        ActiveTab::ExifRemover => flk!("tool_exif_remover"),
        ActiveTab::VideoOptimizer => flk!("tool_video_optimizer"),
        ActiveTab::DiskUsage => flk!("tool_disk_usage"),
        ActiveTab::FileSearch => flk!("tool_file_search"),
        _ => String::new(),
    }
}

fn tools_with_own_scope() -> Vec<ToolOwnScope> {
    STORE.with_borrow(|store| {
        TOOL_KEYS
            .iter()
            .filter_map(|(tab, key)| {
                let tool = store.overrides.get(*key)?;
                let fields = tool
                    .set
                    .iter()
                    .map(|_| flk!("scope_preset_label"))
                    .chain(
                        ScopeField::ALL
                            .into_iter()
                            .filter(|f| field_applies(*tab, *f) && tool.is_own(*f))
                            .map(field_label),
                    )
                    .collect::<Vec<_>>();
                (!fields.is_empty()).then(|| ToolOwnScope {
                    tab: *tab,
                    text: format!("{}: {}", tool_title(*tab), fields.join(", ")).into(),
                })
            })
            .collect()
    })
}

fn update_status(app: &MainWindow) {
    let (active, tool, defaults) = STORE.with_borrow(|store| {
        let key = store.active.and_then(tool_key);
        let tool = key
            .and_then(|key| store.overrides.get(key).cloned())
            .unwrap_or_default();
        (store.active, tool, key.map_or_default(tool_defaults_for_key))
    });
    let applicable: Vec<bool> = ScopeField::ALL
        .iter()
        .map(|f| active.is_none_or(|tab| field_applies(tab, *f)))
        .collect();
    let states: Vec<ScopeState> = ScopeField::ALL
        .iter()
        .zip(&applicable)
        .map(|(f, applies)| {
            if *applies {
                field_state(&tool, &defaults, *f)
            } else {
                ScopeState::Linked
            }
        })
        .collect();
    debug_assert_eq!(states.len(), SCOPE_FIELD_COUNT);
    let differs = tool.set != defaults.set
        || ScopeField::ALL
            .iter()
            .zip(&applicable)
            .any(|(f, applies)| *applies && !tool.field_matches(&defaults, *f));
    let own_fields = ScopeField::ALL
        .into_iter()
        .zip(&states)
        .filter(|(_, state)| **state == ScopeState::Changed)
        .map(|(f, _)| f)
        .collect::<Vec<_>>();

    let status = if differs && own_fields.is_empty() {
        flk!("scope_all_linked")
    } else if differs {
        let names = own_fields.into_iter().map(field_label).collect::<Vec<_>>().join(", ");
        flk!("scope_own_fields", fields = names)
    } else if states.contains(&ScopeState::ToolDefault) {
        flk!("scope_tool_defaults")
    } else {
        flk!("scope_all_linked")
    };
    let settings = app.global::<Settings>();
    settings.set_scope_differs_from_default(differs);
    settings.set_scope_states(ModelRc::new(VecModel::from(states)));
    settings.set_scope_applicable(ModelRc::new(VecModel::from(applicable)));
    settings.set_scope_status_text(status.into());
    settings.set_tools_with_own(ModelRc::new(VecModel::from(tools_with_own_scope())));
}

pub(super) fn flush(app: &MainWindow) {
    let Some(key) = STORE.with_borrow(|s| s.active.and_then(tool_key)) else {
        return;
    };
    let edited = scope_from_gui(app);
    STORE.with_borrow_mut(|store| {
        let mut tool = store.overrides.remove(key).unwrap_or_default();
        let base = store.base_name(&tool);
        if let Some(index) = store.set_index(&base) {
            store.sets[index].values.absorb_edited(&mut tool, &edited);
        }
        store.overrides.insert(key.to_string(), tool);
    });
}

fn preset_to_gui(app: &MainWindow) {
    let preset = STORE.with_borrow(ScopeStore::viewed_values);
    let factory = ScopeValues::default();
    let settings = app.global::<Settings>();
    settings.set_preset_excluded_items(preset.excluded_items.clone().into());
    settings.set_preset_allowed_extensions(preset.allowed_extensions.clone().into());
    settings.set_preset_excluded_extensions(preset.excluded_extensions.clone().into());
    settings.set_preset_minimum_file_size(preset.minimum_file_size.to_string().into());
    settings.set_preset_maximum_file_size(preset.maximum_file_size.to_string().into());
    settings.set_preset_included_text(folder_text::format_included(&preset.folders).into());
    settings.set_preset_excluded_text(folder_text::format_excluded(&preset.folders).into());
    let differs = ScopeField::ALL
        .into_iter()
        .map(|field| !preset.same_field(&factory, field))
        .collect::<Vec<_>>();
    settings.set_preset_differs_from_factory(ModelRc::new(VecModel::from(differs)));
}

pub(super) fn apply(app: &MainWindow) {
    apply_effective(app);
    preset_to_gui(app);
}

#[derive(Clone, Copy)]
pub(super) enum EditedTexts {
    Preset,
    Tool,
}

/// Like `apply`, but leaves the folder texts the user is typing in alone
pub(super) fn apply_keeping_texts(app: &MainWindow, edited: EditedTexts) {
    let settings = app.global::<Settings>();
    let preset = (settings.get_preset_included_text(), settings.get_preset_excluded_text());
    let tool = (settings.get_scope_included_text(), settings.get_scope_excluded_text());
    apply(app);
    match edited {
        EditedTexts::Preset => {
            settings.set_preset_included_text(preset.0);
            settings.set_preset_excluded_text(preset.1);
        }
        EditedTexts::Tool => {
            settings.set_scope_included_text(tool.0);
            settings.set_scope_excluded_text(tool.1);
        }
    }
}

fn apply_effective(app: &MainWindow) {
    let values = STORE.with_borrow(|store| store.effective(&store.active_tool()));
    scope_to_gui(app, &values);
    let settings = app.global::<Settings>();
    settings.set_scope_included_text(folder_text::format_included(&values.folders).into());
    settings.set_scope_excluded_text(folder_text::format_excluded(&values.folders).into());
    update_status(app);
    folder_sets::to_gui(app);
}

/// Called after a preset was written to the GUI: the GUI then holds the values saved in the preset file
pub(crate) fn load_after_gui_set(app: &MainWindow, custom: &SettingsCustom, folders_from_cli: bool) {
    let (sets, default_set, cli_previous_default) = STORE.with_borrow_mut(|store| {
        (
            std::mem::take(&mut store.sets),
            std::mem::take(&mut store.default_set),
            store.cli_previous_default.take(),
        )
    });
    let mut overrides = custom.tool_scopes.clone();
    for (_, key) in TOOL_KEYS {
        if has_own_defaults(key) {
            overrides
                .entry(key.to_string())
                .or_insert_with(|| tool_defaults_for_key(key));
        }
    }
    let active = current_tool_tab(app).or(Some(ActiveTab::DuplicateFiles));
    let mut new_store = ScopeStore {
        sets,
        default_set,
        cli_previous_default,
        viewed_set: String::new(),
        overrides,
        active,
    };
    new_store.normalize();
    if folders_from_cli {
        folder_sets::adopt_cli_values(&mut new_store, scope_from_gui(app));
    }
    STORE.with_borrow_mut(|store| *store = new_store);
    apply(app);
}

pub(crate) fn on_tab_changed(app: &MainWindow) {
    let Some(tab) = current_tool_tab(app) else {
        return;
    };
    if STORE.with_borrow(|store| store.active == Some(tab)) {
        return;
    }
    flush(app);
    STORE.with_borrow_mut(|store| store.active = Some(tab));
    apply(app);
}

/// The scan scope values live in the shared sets, so they are not part of what makes a preset unsaved
pub(crate) fn without_set_values(mut custom: SettingsCustom) -> SettingsCustom {
    scope_to_custom(&ScopeValues::default(), &mut custom);
    custom
}

/// Settings of the preset as they are stored in its file: preset values plus the tool overrides
pub(crate) fn collect_preset_settings(app: &MainWindow) -> SettingsCustom {
    flush(app);
    let mut custom = collect_settings(app);
    STORE.with_borrow(|store| {
        scope_to_custom(&store.default_values(), &mut custom);
        custom.folder_set = None;
        custom.tool_scopes = store
            .overrides
            .iter()
            .filter(|(key, tool)| !tool.is_empty() || has_own_defaults(key))
            .map(|(key, tool)| (key.clone(), tool.clone()))
            .collect();
    });
    custom
}

fn set_override(app: &MainWindow, field_index: i32, own: bool) {
    let Some(field) = ScopeField::from_index(field_index) else {
        return;
    };
    if STORE.with_borrow(|store| store.active.is_some_and(|tab| !field_applies(tab, field))) {
        return;
    }
    flush(app);
    let edited = scope_from_gui(app);
    STORE.with_borrow_mut(|store| {
        let Some(key) = store.active.and_then(tool_key) else {
            return;
        };
        let tool = store.overrides.entry(key.to_string()).or_default();
        if own {
            tool.make_own(field, &edited);
        } else {
            tool.link(field);
        }
    });
    apply(app);
}

fn preset_edited(app: &MainWindow) {
    flush(app);
    let settings = app.global::<Settings>();
    STORE.with_borrow_mut(|store| {
        let Some(index) = store.set_index(&store.viewed_set) else {
            return;
        };
        let values = &mut store.sets[index].values;
        values.excluded_items = settings.get_preset_excluded_items().to_string();
        values.allowed_extensions = settings.get_preset_allowed_extensions().to_string();
        values.excluded_extensions = settings.get_preset_excluded_extensions().to_string();
        if let Ok(size) = settings.get_preset_minimum_file_size().parse() {
            values.minimum_file_size = size;
        }
        if let Ok(size) = settings.get_preset_maximum_file_size().parse() {
            values.maximum_file_size = size;
        }
    });
    apply_effective(app);
    preset_to_gui(app);
}

fn reset_all(app: &MainWindow) {
    flush(app);
    STORE.with_borrow_mut(|store| {
        let Some(key) = store.active.and_then(tool_key) else {
            return;
        };
        store.overrides.insert(key.to_string(), tool_defaults_for_key(key));
    });
    apply(app);
}

pub(crate) fn connect_scope(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>().on_scope_override_changed(move |field, own| {
        let app = a.upgrade().expect("Failed to upgrade app :(");
        set_override(&app, field, own);
    });
    let a = app.as_weak();
    app.global::<Callabler>().on_scope_preset_edited(move || {
        let app = a.upgrade().expect("Failed to upgrade app :(");
        preset_edited(&app);
    });
    let a = app.as_weak();
    app.global::<Callabler>().on_scope_reset_all(move || {
        let app = a.upgrade().expect("Failed to upgrade app :(");
        reset_all(&app);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_with_own_scan_ignore_extensions_and_sizes() {
        for tab in [
            ActiveTab::EmptyFolders,
            ActiveTab::TemporaryFiles,
            ActiveTab::DiskUsage,
            ActiveTab::FileSearch,
        ] {
            assert!(field_applies(tab, ScopeField::Folders));
            assert!(field_applies(tab, ScopeField::ExcludedItems));
            assert!(!field_applies(tab, ScopeField::AllowedExtensions));
            assert!(!field_applies(tab, ScopeField::MinimumSize));
        }
    }

    #[test]
    fn fixed_size_tools_still_use_extensions() {
        for tab in [ActiveTab::BigFiles, ActiveTab::EmptyFiles] {
            assert!(field_applies(tab, ScopeField::ExcludedExtensions));
            assert!(!field_applies(tab, ScopeField::MaximumSize));
        }
        assert!(field_applies(ActiveTab::DuplicateFiles, ScopeField::MaximumSize));
    }

    #[test]
    fn every_tool_tab_has_a_unique_key() {
        let mut keys = TOOL_KEYS.iter().map(|(_, key)| *key).collect::<Vec<_>>();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), TOOL_KEYS.len());
    }

    #[test]
    fn disk_usage_and_file_search_default_to_no_excluded_items() {
        for key in ["disk_usage", "file_search"] {
            let defaults = tool_defaults_for_key(key);
            assert_eq!(defaults.excluded_items.as_deref(), Some(""));
            assert!(!defaults.is_own(ScopeField::Folders));
        }
        assert!(tool_defaults_for_key("duplicate_files").is_empty());
    }

    #[test]
    fn field_state_tells_linked_default_and_changed_apart() {
        let defaults = tool_defaults_for_key("disk_usage");
        let mut tool = defaults.clone();
        assert_eq!(
            field_state(&tool, &defaults, ScopeField::ExcludedItems),
            ScopeState::ToolDefault
        );
        assert_eq!(field_state(&tool, &defaults, ScopeField::Folders), ScopeState::Linked);
        tool.excluded_items = Some("*/tmp/*".into());
        assert_eq!(
            field_state(&tool, &defaults, ScopeField::ExcludedItems),
            ScopeState::Changed
        );
        tool.link(ScopeField::ExcludedItems);
        assert_eq!(
            field_state(&tool, &defaults, ScopeField::ExcludedItems),
            ScopeState::Linked
        );
        assert!(!tool.field_matches(&defaults, ScopeField::ExcludedItems));
    }
}
