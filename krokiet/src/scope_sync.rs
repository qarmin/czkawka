//! Moves the scan scope between the application and the scope store: the folder lists and the text fields of the
//! Search section hold what the shown tool uses (its working copy), the store holds the sets and the overrides.

use std::path::PathBuf;

use crate::{
    Krokiet, PathEntry,
    options::TextField,
    scope::{FolderScope, ScopeValues, model::DEFAULT_MAXIMUM_SIZE_KB_I64},
};

fn paths(entries: &[PathEntry]) -> Vec<PathBuf> {
    entries.iter().map(|entry| PathBuf::from(&entry.path)).collect()
}

pub(crate) fn entries(paths: &[PathBuf], referenced: &[PathBuf]) -> Vec<PathEntry> {
    paths
        .iter()
        .map(|path| PathEntry {
            reference: referenced.contains(path),
            ..PathEntry::new(&path.to_string_lossy())
        })
        .collect()
}

impl Krokiet {
    /// What the folder lists and the fields show now.
    pub fn working_scope(&self) -> ScopeValues {
        let state = &self.settings;
        let size = |field: TextField, fallback: i32| {
            state.number::<i64>(field).map_or(fallback, |value| {
                i32::try_from(value.clamp(0, DEFAULT_MAXIMUM_SIZE_KB_I64)).unwrap_or(fallback)
            })
        };
        let defaults = ScopeValues::default();
        ScopeValues {
            folders: FolderScope {
                included: paths(&self.included),
                referenced: paths(
                    &self
                        .included
                        .iter()
                        .filter(|entry| entry.reference)
                        .cloned()
                        .collect::<Vec<_>>(),
                ),
                excluded: paths(&self.excluded),
            },
            excluded_items: state.text(TextField::ExcludedItems),
            allowed_extensions: state.text(TextField::AllowedExtensions),
            excluded_extensions: state.text(TextField::ExcludedExtensions),
            minimum_file_size: size(TextField::MinimumSize, defaults.minimum_file_size),
            maximum_file_size: size(TextField::MaximumSize, defaults.maximum_file_size),
        }
    }

    fn show_scope(&mut self, values: &ScopeValues) {
        self.included = entries(&values.folders.included, &values.folders.referenced);
        self.excluded = entries(&values.folders.excluded, &[]);
        let state = &mut self.settings;
        state
            .texts
            .insert(TextField::ExcludedItems, values.excluded_items.clone());
        state
            .texts
            .insert(TextField::AllowedExtensions, values.allowed_extensions.clone());
        state
            .texts
            .insert(TextField::ExcludedExtensions, values.excluded_extensions.clone());
        state
            .texts
            .insert(TextField::MinimumSize, values.minimum_file_size.to_string());
        state
            .texts
            .insert(TextField::MaximumSize, values.maximum_file_size.to_string());
    }

    /// Stores what was edited for the shown tool in the store.
    pub fn scope_flush(&mut self) {
        let edited = self.working_scope();
        self.settings.scope.flush(self.tool, &edited);
    }

    /// Shows what the store says the shown tool uses.
    pub fn scope_apply(&mut self) {
        let values = self.settings.scope.effective_for(self.tool);
        self.show_scope(&values);
    }

    /// A tool replaces the shown one: what was edited stays with the old one.
    pub fn scope_switch_tool(&mut self, tool: crate::data::Tool) {
        self.scope_flush();
        self.tool = tool;
        self.scope_apply();
    }

    /// The store starts from the folders and fields as they are, which are the factory ones in a fresh application.
    pub fn scope_seed_default(&mut self) {
        let values = self.working_scope();
        self.settings.scope = crate::scope::ScopeStore::with_default_values(values);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Tool;

    #[test]
    fn edits_stay_with_the_tool_they_were_made_for() {
        let mut app = Krokiet::mock();
        app.scope_seed_default();
        app.settings
            .texts
            .insert(TextField::AllowedExtensions, "jpg".to_owned());
        app.scope_switch_tool(Tool::BigFiles);
        assert_eq!(
            app.settings.text(TextField::AllowedExtensions),
            "jpg",
            "linked fields follow the set"
        );
        app.settings.scope.set_override(
            Tool::BigFiles,
            crate::scope::ScopeField::AllowedExtensions,
            true,
            &app.working_scope(),
        );
        app.settings
            .texts
            .insert(TextField::AllowedExtensions, "mp3".to_owned());
        app.scope_switch_tool(Tool::DuplicateFiles);
        assert_eq!(app.settings.text(TextField::AllowedExtensions), "jpg");
        app.scope_switch_tool(Tool::BigFiles);
        assert_eq!(app.settings.text(TextField::AllowedExtensions), "mp3");
    }

    #[test]
    fn disk_usage_starts_without_excluded_items() {
        let mut app = Krokiet::mock();
        app.scope_seed_default();
        app.scope_switch_tool(Tool::DiskUsage);
        assert_eq!(app.settings.text(TextField::ExcludedItems), "");
        app.scope_switch_tool(Tool::DuplicateFiles);
        assert!(!app.settings.text(TextField::ExcludedItems).is_empty());
    }

    #[test]
    fn folders_are_edited_per_tool_the_same_way() {
        let mut app = Krokiet::mock();
        app.scope_seed_default();
        app.included.push(PathEntry {
            reference: true,
            ..PathEntry::new("/extra")
        });
        app.scope_switch_tool(Tool::EmptyFiles);
        assert!(
            app.included
                .iter()
                .any(|entry| entry.path == "/extra" && entry.reference)
        );
    }
}
