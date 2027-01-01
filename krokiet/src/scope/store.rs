//! The scan scope sets and the scope overrides of single tools, as Krokiet's `ScopeStore`: the logic without a window.

use std::collections::BTreeMap;

use super::model::{FolderSet, ScopeField, ScopeValues, ToolScopeOverride};
use crate::data::Tool;

pub const DEFAULT_SET_NAME: &str = "Main";
pub const IMPORTED_SET_NAME: &str = "Imported";

/// The key Krokiet stores the scope override of a tool under.
pub const fn tool_key(tool: Tool) -> &'static str {
    match tool {
        Tool::DuplicateFiles => "duplicate_files",
        Tool::EmptyFolders => "empty_folders",
        Tool::BigFiles => "big_files",
        Tool::EmptyFiles => "empty_files",
        Tool::TemporaryFiles => "temporary_files",
        Tool::SimilarImages => "similar_images",
        Tool::SimilarVideos => "similar_videos",
        Tool::MusicDuplicates => "similar_music",
        Tool::InvalidSymlinks => "invalid_symlinks",
        Tool::BrokenFiles => "broken_files",
        Tool::BadExtensions => "bad_extensions",
        Tool::BadNames => "bad_names",
        Tool::ExifRemover => "exif_remover",
        Tool::VideoOptimizer => "video_optimizer",
        Tool::DiskUsage => "disk_usage",
        Tool::FileSearch => "file_search",
    }
}

/// Tools that measure or list everything, so by default they do not skip any excluded items.
const WITHOUT_EXCLUDED_ITEMS_BY_DEFAULT: [Tool; 2] = [Tool::DiskUsage, Tool::FileSearch];

/// Whether the field matters to the tool: tools with their own scan ignore extensions and sizes.
pub const fn field_applies(tool: Tool, field: ScopeField) -> bool {
    let own_scan = matches!(
        tool,
        Tool::EmptyFolders | Tool::TemporaryFiles | Tool::DiskUsage | Tool::FileSearch
    );
    let fixed_size = own_scan || matches!(tool, Tool::BigFiles | Tool::EmptyFiles | Tool::BadNames);
    match field {
        ScopeField::Folders | ScopeField::ExcludedItems => true,
        ScopeField::AllowedExtensions | ScopeField::ExcludedExtensions => !own_scan,
        ScopeField::MinimumSize | ScopeField::MaximumSize => !fixed_size,
    }
}

/// What a tool starts with before the user changes anything.
pub fn tool_defaults(tool: Tool) -> ToolScopeOverride {
    ToolScopeOverride {
        excluded_items: WITHOUT_EXCLUDED_ITEMS_BY_DEFAULT.contains(&tool).then(String::new),
        ..ToolScopeOverride::default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldState {
    Linked,
    ToolDefault,
    Changed,
}

pub fn field_state(tool: &ToolScopeOverride, defaults: &ToolScopeOverride, field: ScopeField) -> FieldState {
    if !tool.is_own(field) {
        FieldState::Linked
    } else if tool.field_matches(defaults, field) {
        FieldState::ToolDefault
    } else {
        FieldState::Changed
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeStore {
    pub sets: Vec<FolderSet>,
    pub default_set: String,
    /// Default set before the command line folders replaced it for this run only.
    pub cli_previous_default: Option<String>,
    /// The set shown in the Search section; it only selects what is displayed and edited there.
    pub viewed_set: String,
    pub overrides: BTreeMap<String, ToolScopeOverride>,
}

impl Default for ScopeStore {
    fn default() -> Self {
        Self::with_default_values(ScopeValues::default())
    }
}

impl ScopeStore {
    pub fn with_default_values(values: ScopeValues) -> Self {
        let mut store = Self {
            sets: vec![FolderSet {
                name: DEFAULT_SET_NAME.to_owned(),
                values,
            }],
            default_set: DEFAULT_SET_NAME.to_owned(),
            cli_previous_default: None,
            viewed_set: DEFAULT_SET_NAME.to_owned(),
            overrides: BTreeMap::new(),
        };
        store.add_tool_defaults();
        store
    }

    /// Every tool with defaults of its own has an override from the start.
    pub fn add_tool_defaults(&mut self) {
        for tool in Tool::ALL {
            let defaults = tool_defaults(tool);
            if !defaults.is_empty() {
                self.overrides.entry(tool_key(tool).to_owned()).or_insert(defaults);
            }
        }
    }

    pub fn set_index(&self, name: &str) -> Option<usize> {
        self.sets.iter().position(|set| set.name == name)
    }

    pub fn values_mut(&mut self, name: &str) -> Option<&mut ScopeValues> {
        self.sets
            .iter_mut()
            .find(|set| set.name == name)
            .map(|set| &mut set.values)
    }

    /// Keeps the invariants: a default set exists, the viewed set and the tools point only to existing sets.
    pub fn normalize(&mut self) {
        if self.set_index(&self.default_set).is_none() {
            if let Some(first) = self.sets.first() {
                self.default_set = first.name.clone();
            } else {
                self.default_set = DEFAULT_SET_NAME.to_owned();
                self.sets.push(FolderSet {
                    name: DEFAULT_SET_NAME.to_owned(),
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

    pub fn set_values(&self, name: &str) -> ScopeValues {
        self.sets
            .iter()
            .find(|set| set.name == name)
            .map_or_default(|set| set.values.clone())
    }

    pub fn default_values(&self) -> ScopeValues {
        self.set_values(&self.default_set)
    }

    pub fn viewed_values(&self) -> ScopeValues {
        self.set_values(&self.viewed_set)
    }

    pub fn base_name(&self, tool: &ToolScopeOverride) -> String {
        tool.set.clone().unwrap_or_else(|| self.default_set.clone())
    }

    pub fn effective(&self, tool: &ToolScopeOverride) -> ScopeValues {
        self.set_values(&self.base_name(tool)).with_override(tool)
    }

    pub fn tool_override(&self, tool: Tool) -> ToolScopeOverride {
        self.overrides.get(tool_key(tool)).cloned().unwrap_or_default()
    }

    pub fn effective_for(&self, tool: Tool) -> ScopeValues {
        self.effective(&self.tool_override(tool))
    }

    /// Tools that picked the set themselves.
    pub fn users_of(&self, name: &str) -> Vec<Tool> {
        Tool::ALL
            .into_iter()
            .filter(|tool| self.overrides.get(tool_key(*tool)).and_then(|o| o.set.as_deref()) == Some(name))
            .collect()
    }

    /// Stores what the user edited for a tool: own fields go to its override, linked ones to its set.
    pub fn flush(&mut self, tool: Tool, edited: &ScopeValues) {
        let mut over = self.overrides.remove(tool_key(tool)).unwrap_or_default();
        let base = self.base_name(&over);
        if let Some(values) = self.values_mut(&base) {
            values.absorb_edited(&mut over, edited);
        }
        self.overrides.insert(tool_key(tool).to_owned(), over);
    }

    pub fn set_override(&mut self, tool: Tool, field: ScopeField, own: bool, edited: &ScopeValues) {
        if !field_applies(tool, field) {
            return;
        }
        let entry = self.overrides.entry(tool_key(tool).to_owned()).or_default();
        if own {
            entry.make_own(field, edited);
        } else {
            entry.link(field);
        }
    }

    pub fn reset_tool(&mut self, tool: Tool) {
        self.overrides.insert(tool_key(tool).to_owned(), tool_defaults(tool));
    }

    pub fn select_for_tool(&mut self, tool: Tool, index: usize) {
        if let Some(name) = self.sets.get(index).map(|set| set.name.clone()) {
            self.overrides.entry(tool_key(tool).to_owned()).or_default().set = Some(name);
        }
    }

    pub fn set_tool_own_set(&mut self, tool: Tool, own: bool) {
        let current = self.base_name(&self.tool_override(tool));
        self.overrides.entry(tool_key(tool).to_owned()).or_default().set = own.then_some(current);
    }

    /// Returns `false` when the name is empty or already used.
    pub fn create(&mut self, action: NewSet, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() || self.set_index(name).is_some() {
            return false;
        }
        match action {
            NewSet::New => {
                self.sets.push(FolderSet {
                    name: name.to_owned(),
                    values: ScopeValues::default(),
                });
                self.viewed_set = name.to_owned();
            }
            NewSet::Duplicate => {
                let values = self.viewed_values();
                self.sets.push(FolderSet {
                    name: name.to_owned(),
                    values,
                });
                self.viewed_set = name.to_owned();
            }
            NewSet::SaveForTool(tool) => {
                let values = self.effective_for(tool);
                self.sets.push(FolderSet {
                    name: name.to_owned(),
                    values,
                });
                let mut reset = tool_defaults(tool);
                reset.set = Some(name.to_owned());
                self.overrides.insert(tool_key(tool).to_owned(), reset);
            }
        }
        true
    }

    /// Returns `false` when the name is empty, unchanged or used.
    pub fn rename_viewed(&mut self, new_name: &str) -> bool {
        let new_name = new_name.trim();
        let old = self.viewed_set.clone();
        if new_name.is_empty() || new_name == old || self.set_index(new_name).is_some() {
            return false;
        }
        for set in self.sets.iter_mut().filter(|set| set.name == old) {
            set.name = new_name.to_owned();
        }
        if self.default_set == old {
            self.default_set = new_name.to_owned();
        }
        self.viewed_set = new_name.to_owned();
        for tool in self
            .overrides
            .values_mut()
            .filter(|tool| tool.set.as_deref() == Some(old.as_str()))
        {
            tool.set = Some(new_name.to_owned());
        }
        true
    }

    /// The default set cannot be deleted; the tools that used the deleted one return to the default.
    pub fn delete_viewed(&mut self) -> bool {
        let name = self.viewed_set.clone();
        if name == self.default_set {
            return false;
        }
        self.sets.retain(|set| set.name != name);
        self.viewed_set.clone_from(&self.default_set);
        for tool in self
            .overrides
            .values_mut()
            .filter(|tool| tool.set.as_deref() == Some(name.as_str()))
        {
            tool.set = None;
        }
        true
    }

    pub fn set_viewed_as_default(&mut self) {
        self.default_set.clone_from(&self.viewed_set);
        self.cli_previous_default = None;
    }

    pub fn reset_viewed_field(&mut self, field: ScopeField) {
        let viewed = self.viewed_set.clone();
        if let Some(values) = self.values_mut(&viewed) {
            values.copy_field_from(field, &ScopeValues::default());
        }
    }

    /// Folders given on the command line are used through a set that becomes the default for this run only.
    pub fn adopt_cli_values(&mut self, values: ScopeValues) {
        if self.set_values(&self.default_set) == values {
            return;
        }
        match self.values_mut(IMPORTED_SET_NAME) {
            Some(slot) => *slot = values,
            None => self.sets.push(FolderSet {
                name: IMPORTED_SET_NAME.to_owned(),
                values,
            }),
        }
        if self.cli_previous_default.is_none() {
            self.cli_previous_default = Some(self.default_set.clone());
        }
        self.default_set = IMPORTED_SET_NAME.to_owned();
        self.viewed_set = IMPORTED_SET_NAME.to_owned();
    }

    /// The sets as they are written: the one made for the command line is left out.
    pub fn persisted_sets(&self) -> Vec<FolderSet> {
        self.sets
            .iter()
            .filter(|set| self.cli_previous_default.is_none() || set.name != IMPORTED_SET_NAME)
            .cloned()
            .collect()
    }

    pub fn persisted_default(&self) -> &str {
        self.cli_previous_default.as_ref().unwrap_or(&self.default_set)
    }

    /// The overrides as a preset file keeps them: the empty ones are not written, except the defaults of a tool.
    pub fn persisted_overrides(&self) -> BTreeMap<String, ToolScopeOverride> {
        self.overrides
            .iter()
            .filter(|(key, tool)| {
                !tool.is_empty()
                    || Tool::ALL
                        .iter()
                        .any(|t| tool_key(*t) == key.as_str() && !tool_defaults(*t).is_empty())
            })
            .map(|(key, tool)| (key.clone(), tool.clone()))
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewSet {
    New,
    Duplicate,
    SaveForTool(Tool),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> ScopeStore {
        ScopeStore::with_default_values(ScopeValues {
            allowed_extensions: "jpg".into(),
            ..ScopeValues::default()
        })
    }

    #[test]
    fn a_new_store_has_the_default_set_and_the_tool_defaults() {
        let store = store();
        assert_eq!(store.sets.len(), 1);
        assert_eq!(store.default_set, store.viewed_set);
        assert_eq!(store.tool_override(Tool::DiskUsage).excluded_items.as_deref(), Some(""));
        assert!(store.tool_override(Tool::DuplicateFiles).is_empty());
    }

    #[test]
    fn edits_of_linked_fields_go_to_the_set_and_own_ones_to_the_tool() {
        let mut store = store();
        store.set_override(Tool::BigFiles, ScopeField::ExcludedItems, true, &store.default_values());
        let mut edited = store.effective_for(Tool::BigFiles);
        edited.excluded_items = "*/x/*".into();
        edited.allowed_extensions = "png".into();
        store.flush(Tool::BigFiles, &edited);
        assert_eq!(
            store.tool_override(Tool::BigFiles).excluded_items.as_deref(),
            Some("*/x/*")
        );
        assert_eq!(store.default_values().allowed_extensions, "png");
        assert_ne!(store.default_values().excluded_items, "*/x/*");
        assert_eq!(store.effective_for(Tool::EmptyFiles).allowed_extensions, "png");
    }

    #[test]
    fn fields_a_tool_ignores_cannot_be_made_own() {
        let mut store = store();
        store.set_override(Tool::DiskUsage, ScopeField::MinimumSize, true, &store.default_values());
        assert!(!store.tool_override(Tool::DiskUsage).is_own(ScopeField::MinimumSize));
        assert!(!field_applies(Tool::FileSearch, ScopeField::AllowedExtensions));
        assert!(field_applies(Tool::DuplicateFiles, ScopeField::MaximumSize));
        assert!(!field_applies(Tool::BigFiles, ScopeField::MaximumSize));
        assert!(!field_applies(Tool::BadNames, ScopeField::MinimumSize));
        assert!(!field_applies(Tool::BadNames, ScopeField::MaximumSize));
    }

    #[test]
    fn sets_are_created_renamed_and_deleted() {
        let mut store = store();
        assert!(store.create(NewSet::New, " Work "));
        assert_eq!(store.viewed_set, "Work");
        assert!(!store.create(NewSet::New, "Work"));
        assert!(!store.create(NewSet::Duplicate, "  "));
        store.select_for_tool(Tool::BigFiles, 1);
        assert_eq!(store.users_of("Work"), vec![Tool::BigFiles]);
        assert!(store.rename_viewed("Office"));
        assert_eq!(store.tool_override(Tool::BigFiles).set.as_deref(), Some("Office"));
        assert!(store.delete_viewed());
        assert_eq!(store.tool_override(Tool::BigFiles).set, None);
        assert_eq!(store.viewed_set, store.default_set);
        assert!(!store.delete_viewed(), "the default set stays");
    }

    #[test]
    fn saving_the_scope_of_a_tool_makes_it_a_set_the_tool_uses() {
        let mut store = store();
        let mut edited = store.effective_for(Tool::SimilarImages);
        edited.allowed_extensions = "png".into();
        store.set_override(Tool::SimilarImages, ScopeField::AllowedExtensions, true, &edited);
        store.flush(Tool::SimilarImages, &edited);
        assert!(store.create(NewSet::SaveForTool(Tool::SimilarImages), "Pictures"));
        assert_eq!(store.set_values("Pictures").allowed_extensions, "png");
        assert_eq!(
            store.tool_override(Tool::SimilarImages).set.as_deref(),
            Some("Pictures")
        );
        assert!(
            !store
                .tool_override(Tool::SimilarImages)
                .is_own(ScopeField::AllowedExtensions)
        );
    }

    #[test]
    fn command_line_values_make_a_set_that_is_not_persisted() {
        let mut store = store();
        let same = store.default_values();
        store.adopt_cli_values(same);
        assert_eq!(store.sets.len(), 1);
        let other = ScopeValues {
            allowed_extensions: "mp3".into(),
            ..ScopeValues::default()
        };
        store.adopt_cli_values(other.clone());
        store.adopt_cli_values(other);
        assert_eq!(store.sets.len(), 2);
        assert_eq!(store.default_set, IMPORTED_SET_NAME);
        assert_eq!(store.persisted_sets().len(), 1);
        assert_eq!(store.persisted_default(), DEFAULT_SET_NAME);
    }

    #[test]
    fn unknown_sets_fall_back_to_the_default() {
        let mut store = store();
        store.viewed_set = "gone".into();
        store.overrides.entry("big_files".into()).or_default().set = Some("gone".into());
        store.normalize();
        assert_eq!(store.viewed_set, store.default_set);
        assert_eq!(store.tool_override(Tool::BigFiles).set, None);
    }

    #[test]
    fn field_states_tell_linked_default_and_changed_apart() {
        let defaults = tool_defaults(Tool::DiskUsage);
        let mut tool = defaults.clone();
        assert_eq!(
            field_state(&tool, &defaults, ScopeField::ExcludedItems),
            FieldState::ToolDefault
        );
        assert_eq!(field_state(&tool, &defaults, ScopeField::Folders), FieldState::Linked);
        tool.excluded_items = Some("*/tmp/*".into());
        assert_eq!(
            field_state(&tool, &defaults, ScopeField::ExcludedItems),
            FieldState::Changed
        );
    }

    #[test]
    fn tool_keys_are_unique() {
        let mut keys = Tool::ALL.iter().map(|tool| tool_key(*tool)).collect::<Vec<_>>();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), Tool::ALL.len());
    }

    #[test]
    fn the_default_overrides_of_a_tool_are_persisted_even_when_untouched() {
        let store = store();
        assert!(store.persisted_overrides().contains_key("disk_usage"));
        assert!(!store.persisted_overrides().contains_key("duplicate_files"));
    }
}
