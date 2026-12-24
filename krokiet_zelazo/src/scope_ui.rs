//! What the scan scope popup and the Search section of the settings do: the messages, and the texts of the fields that
//! are typed (the folder lists and the sizes) which cannot be parsed after every key.

use krokiet_zelazo_widgets::i18n::fl;
use zelazo::app::Task;

use crate::{
    Krokiet, Msg, Popup,
    data::Tool,
    scope::{
        FieldState, FolderScope, ScopeField, ScopeValues, field_applies, field_state, folder_text, store::NewSet,
        tool_defaults,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameAction {
    New,
    Duplicate,
    Rename,
    SaveForTool,
}

/// The values of the fields the user is typing in, kept as typed until the next change of anything else.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScopeUi {
    pub tool_included: String,
    pub tool_excluded: String,
    pub set_included: String,
    pub set_excluded: String,
    pub set_minimum: String,
    pub set_maximum: String,
    pub name: String,
    /// The popup the name or delete question was opened from.
    pub return_to: Option<Popup>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScopeMsg {
    Open,
    Override(ScopeField, bool),
    OwnSet(bool),
    ToolSet(usize),
    ToolFolders(bool, String),
    ResetAll,
    ViewSet(usize),
    SetFolders(bool, String),
    SetText(ScopeField, String),
    ResetField(ScopeField),
    NameOpen(NameAction),
    NameDraft(String),
    NameConfirm,
    DeleteAsk,
    DeleteConfirm,
    SetDefault,
}

impl Krokiet {
    /// Whether the shown tool differs from its defaults, and the sentence that tells how.
    /// Whether the tool has a set or a value of its own, as Krokiet lists them in the Search settings.
    pub fn has_own_scope(&self, tool: Tool) -> bool {
        let over = self.settings.scope.tool_override(tool);
        over.set.is_some()
            || ScopeField::ALL
                .iter()
                .any(|field| field_applies(tool, *field) && over.is_own(*field))
    }

    pub fn tool_differs(&self, tool: Tool) -> bool {
        let over = self.settings.scope.tool_override(tool);
        let defaults = tool_defaults(tool);
        over.set != defaults.set
            || ScopeField::ALL
                .iter()
                .filter(|field| field_applies(tool, **field))
                .any(|field| !over.field_matches(&defaults, *field))
    }

    pub fn scope_status(&self) -> (bool, String) {
        let tool = self.tool;
        let over = self.settings.scope.tool_override(tool);
        let defaults = tool_defaults(tool);
        let applicable = |field: &&ScopeField| field_applies(tool, **field);
        let differs = over.set != defaults.set
            || ScopeField::ALL
                .iter()
                .filter(applicable)
                .any(|field| !over.field_matches(&defaults, *field));
        let states: Vec<_> = ScopeField::ALL
            .iter()
            .filter(applicable)
            .map(|field| (*field, field_state(&over, &defaults, *field)))
            .collect();
        let own: Vec<String> = states
            .iter()
            .filter(|(_, state)| *state == FieldState::Changed)
            .map(|(field, _)| crate::scope_popup::field_label(*field))
            .collect();
        let text = if differs && !own.is_empty() {
            fl(
                "scope_own_fields",
                &[("fields", own.join(", "))],
                format!("Own: {}", own.join(", ")),
            )
        } else if !differs && states.iter().any(|(_, state)| *state == FieldState::ToolDefault) {
            fl("scope_tool_defaults", &[], "Tool defaults, not changed".to_owned())
        } else {
            fl("scope_all_linked", &[], "All settings linked to the preset".to_owned())
        };
        (differs, text)
    }

    /// The drafts show what the store holds.
    pub fn scope_refresh_drafts(&mut self) {
        let ui = &mut self.scope_ui;
        let tool = self.settings.scope.effective_for(self.tool).folders;
        ui.tool_included = folder_text::format_included(&tool);
        ui.tool_excluded = folder_text::format_excluded(&tool);
        let set = self.settings.scope.viewed_values();
        ui.set_included = folder_text::format_included(&set.folders);
        ui.set_excluded = folder_text::format_excluded(&set.folders);
        ui.set_minimum = set.minimum_file_size.to_string();
        ui.set_maximum = set.maximum_file_size.to_string();
    }

    fn scope_changed(&mut self) {
        self.scope_apply();
        self.scope_refresh_drafts();
    }

    fn scope_report_exists(&mut self, name: &str) {
        let text = fl(
            "rust_folder_set_exists",
            &[("name", name.trim().to_owned())],
            format!("A folder set named \"{}\" already exists", name.trim()),
        );
        self.messages.push(text);
    }

    pub(crate) fn scope_msg(&mut self, msg: ScopeMsg) -> Task<Msg> {
        let tool: Tool = self.tool;
        self.scope_flush();
        match msg {
            ScopeMsg::Open => {
                self.scope_refresh_drafts();
                self.popup = Some(Popup::Scope);
            }
            ScopeMsg::Override(field, own) => {
                let edited = self.working_scope();
                self.settings.scope.set_override(tool, field, own, &edited);
                self.scope_changed();
            }
            ScopeMsg::OwnSet(own) => {
                self.settings.scope.set_tool_own_set(tool, own);
                self.scope_changed();
            }
            ScopeMsg::ToolSet(index) => {
                self.settings.open = None;
                self.settings.scope.select_for_tool(tool, index);
                self.scope_changed();
            }
            ScopeMsg::ToolFolders(included, text) => {
                if included {
                    self.scope_ui.tool_included = text;
                } else {
                    self.scope_ui.tool_excluded = text;
                }
                let folders = folder_text::parse(&self.scope_ui.tool_included, &self.scope_ui.tool_excluded);
                self.show_folders(&folders);
                self.scope_flush();
            }
            ScopeMsg::ResetAll => {
                self.settings.scope.reset_tool(tool);
                self.scope_changed();
            }
            ScopeMsg::ViewSet(index) => {
                self.settings.open = None;
                if let Some(name) = self.settings.scope.sets.get(index).map(|set| set.name.clone()) {
                    self.settings.scope.viewed_set = name;
                }
                self.scope_changed();
            }
            ScopeMsg::SetFolders(included, text) => {
                if included {
                    self.scope_ui.set_included = text;
                } else {
                    self.scope_ui.set_excluded = text;
                }
                let folders = folder_text::parse(&self.scope_ui.set_included, &self.scope_ui.set_excluded);
                self.edit_viewed_set(|values| values.folders = folders);
                self.scope_apply();
            }
            ScopeMsg::SetText(field, text) => self.set_text(field, text),
            ScopeMsg::ResetField(field) => {
                self.settings.scope.reset_viewed_field(field);
                self.scope_changed();
            }
            ScopeMsg::NameOpen(action) => {
                self.scope_ui.name = match action {
                    NameAction::New | NameAction::SaveForTool => String::new(),
                    NameAction::Duplicate => fl(
                        "settings_preset_copy_name",
                        &[("name", self.settings.scope.viewed_set.clone())],
                        format!("{} (copy)", self.settings.scope.viewed_set),
                    ),
                    NameAction::Rename => self.settings.scope.viewed_set.clone(),
                };
                self.scope_ui.return_to = self.popup;
                self.popup = Some(Popup::FolderSetName(action));
            }
            ScopeMsg::NameDraft(text) => self.scope_ui.name = text,
            ScopeMsg::NameConfirm => self.scope_name_confirm(),
            ScopeMsg::DeleteAsk => {
                self.scope_ui.return_to = self.popup;
                self.popup = Some(Popup::DeleteFolderSet);
            }
            ScopeMsg::DeleteConfirm => {
                self.settings.scope.delete_viewed();
                self.popup = self.scope_ui.return_to.take();
                self.scope_changed();
            }
            ScopeMsg::SetDefault => {
                self.settings.scope.set_viewed_as_default();
                self.scope_changed();
            }
        }
        Task::none()
    }

    fn show_folders(&mut self, folders: &FolderScope) {
        let mut values = self.working_scope();
        values.folders = folders.clone();
        self.included = crate::scope_sync::entries(&values.folders.included, &values.folders.referenced);
        self.excluded = crate::scope_sync::entries(&values.folders.excluded, &[]);
    }

    fn edit_viewed_set(&mut self, edit: impl FnOnce(&mut ScopeValues)) {
        let scope = &mut self.settings.scope;
        let viewed = scope.viewed_set.clone();
        if let Some(values) = scope.values_mut(&viewed) {
            edit(values);
        }
    }

    fn set_text(&mut self, field: ScopeField, text: String) {
        match field {
            ScopeField::MinimumSize => {
                if let Ok(size) = text.trim().parse() {
                    self.edit_viewed_set(|values| values.minimum_file_size = size);
                }
                self.scope_ui.set_minimum = text;
            }
            ScopeField::MaximumSize => {
                if let Ok(size) = text.trim().parse() {
                    self.edit_viewed_set(|values| values.maximum_file_size = size);
                }
                self.scope_ui.set_maximum = text;
            }
            ScopeField::ExcludedItems => self.edit_viewed_set(|values| values.excluded_items = text),
            ScopeField::AllowedExtensions => self.edit_viewed_set(|values| values.allowed_extensions = text),
            ScopeField::ExcludedExtensions => self.edit_viewed_set(|values| values.excluded_extensions = text),
            ScopeField::Folders => {}
        }
        self.scope_apply();
    }

    fn scope_name_confirm(&mut self) {
        let Some(Popup::FolderSetName(action)) = self.popup else {
            return;
        };
        let name = self.scope_ui.name.clone();
        let tool = self.tool;
        let done = match action {
            NameAction::New => self.settings.scope.create(NewSet::New, &name),
            NameAction::Duplicate => self.settings.scope.create(NewSet::Duplicate, &name),
            NameAction::SaveForTool => self.settings.scope.create(NewSet::SaveForTool(tool), &name),
            NameAction::Rename => self.settings.scope.rename_viewed(&name),
        };
        if !done && !name.trim().is_empty() && self.settings.scope.set_index(name.trim()).is_some() {
            self.scope_report_exists(&name);
        }
        self.popup = self.scope_ui.return_to.take();
        self.scope_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> Krokiet {
        let mut app = Krokiet::mock();
        app.scope_refresh_drafts();
        app
    }

    #[test]
    fn a_tool_can_follow_its_own_set_and_get_its_own_values() {
        let mut app = app();
        drop(app.scope_msg(ScopeMsg::NameOpen(NameAction::New)));
        drop(app.scope_msg(ScopeMsg::NameDraft("Photos".into())));
        drop(app.scope_msg(ScopeMsg::NameConfirm));
        assert_eq!(app.settings.scope.sets.len(), 2);
        drop(app.scope_msg(ScopeMsg::SetText(ScopeField::AllowedExtensions, "jpg".into())));
        drop(app.scope_msg(ScopeMsg::ToolSet(1)));
        assert_eq!(app.settings.text(crate::options::TextField::AllowedExtensions), "jpg");
        drop(app.scope_msg(ScopeMsg::OwnSet(false)));
        assert_eq!(app.settings.text(crate::options::TextField::AllowedExtensions), "");
    }

    #[test]
    fn a_taken_name_is_refused_and_reported() {
        let mut app = app();
        drop(app.scope_msg(ScopeMsg::NameOpen(NameAction::New)));
        drop(app.scope_msg(ScopeMsg::NameDraft("Main".into())));
        drop(app.scope_msg(ScopeMsg::NameConfirm));
        assert_eq!(app.settings.scope.sets.len(), 1);
        assert!(app.messages.iter().any(|message| message.contains("Main")));
    }

    #[test]
    fn typed_folders_replace_the_folders_of_the_tool() {
        let mut app = app();
        drop(app.scope_msg(ScopeMsg::ToolFolders(true, "/a\nref: /b".into())));
        assert_eq!(app.included.len(), 2);
        assert!(app.included[1].reference);
        drop(app.scope_msg(ScopeMsg::ToolFolders(false, "/x".into())));
        assert_eq!(app.excluded.len(), 1);
        assert_eq!(app.settings.scope.default_values().folders.included.len(), 2);
    }

    #[test]
    fn half_typed_sizes_do_not_change_the_set() {
        let mut app = app();
        let before = app.settings.scope.viewed_values().minimum_file_size;
        drop(app.scope_msg(ScopeMsg::SetText(ScopeField::MinimumSize, "1x".into())));
        assert_eq!(app.settings.scope.viewed_values().minimum_file_size, before);
        assert_eq!(app.scope_ui.set_minimum, "1x");
        drop(app.scope_msg(ScopeMsg::SetText(ScopeField::MinimumSize, "7".into())));
        assert_eq!(app.settings.scope.viewed_values().minimum_file_size, 7);
    }

    #[test]
    fn deleting_a_set_returns_the_tools_to_the_default() {
        let mut app = app();
        drop(app.scope_msg(ScopeMsg::NameOpen(NameAction::Duplicate)));
        drop(app.scope_msg(ScopeMsg::NameConfirm));
        assert_eq!(app.settings.scope.sets.len(), 2);
        drop(app.scope_msg(ScopeMsg::ToolSet(1)));
        drop(app.scope_msg(ScopeMsg::DeleteConfirm));
        assert_eq!(app.settings.scope.sets.len(), 1);
        assert_eq!(app.settings.scope.tool_override(app.tool).set, None);
    }
}
