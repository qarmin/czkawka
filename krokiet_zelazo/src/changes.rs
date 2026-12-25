//! Which settings differ from what the chosen preset has saved: the orange dots of the settings window, as Krokiet's
//! `changes.rs` and `preset_state.rs`.

use crate::{
    options::{Combo, Search, Switch, TextField, ToolOption},
    scope::ToolScopeOverride,
    settings::{Section, SettingsState},
};

/// The preset as it is stored: every setting a preset keeps, nothing global.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clean {
    switches: Vec<Switch>,
    choices: Vec<(Combo, usize)>,
    texts: Vec<(TextField, String)>,
    overrides: std::collections::BTreeMap<String, ToolScopeOverride>,
}

/// The settings whose rows have a dot; the dot of a section is lit when any of its own rows is.
const SEARCH_SWITCHES: [Switch; 3] = [
    Switch::Search(Search::Recursive),
    Switch::Search(Search::OtherFilesystems),
    Switch::Search(Search::HideHardLinks),
];
const TOOLS_SWITCHES: [Switch; 4] = [
    Switch::Tools(ToolOption::DuplicatePreview),
    Switch::Tools(ToolOption::UsePrehash),
    Switch::Tools(ToolOption::ImagesPreview),
    Switch::Tools(ToolOption::VideosPreview),
];
const THUMBNAIL_SWITCHES: [Switch; 1] = [Switch::Tools(ToolOption::ClearUnusedThumbnails)];
const CACHE_SWITCHES: [Switch; 3] = [
    Switch::Search(Search::UseCache),
    Switch::Search(Search::JsonCache),
    Switch::Search(Search::DeleteOutdated),
];
const TOOLS_TEXTS: [TextField; 2] = [TextField::HashMinimum, TextField::PrehashMinimum];

/// The scan scope values live in the sets, not in the preset.
const SCOPE_TEXTS: [TextField; 5] = [
    TextField::ExcludedItems,
    TextField::AllowedExtensions,
    TextField::ExcludedExtensions,
    TextField::MinimumSize,
    TextField::MaximumSize,
];

impl SettingsState {
    fn snapshot(&self) -> Clean {
        let mut switches: Vec<Switch> = self.switches.iter().copied().filter(|s| !s.is_general()).collect();
        switches.sort_by_key(|switch| switch.path());
        let mut choices: Vec<(Combo, usize)> = Combo::ALL
            .iter()
            .filter(|combo| {
                !matches!(
                    combo,
                    Combo::Preset | Combo::Language | Combo::ToolSet | Combo::ViewedSet
                )
            })
            .map(|combo| (*combo, self.chosen_index(*combo)))
            .collect();
        choices.sort_by_key(|(combo, _)| format!("{combo:?}"));
        let texts = TextField::ALL
            .iter()
            .filter(|field| !SCOPE_TEXTS.contains(field))
            .map(|field| (*field, self.text(*field)))
            .collect();
        Clean {
            switches,
            choices,
            texts,
            overrides: self.scope.persisted_overrides(),
        }
    }

    /// What is shown now is what the preset has stored.
    pub fn mark_clean(&mut self) {
        self.clean = Some(self.snapshot());
    }

    pub fn is_dirty(&self) -> bool {
        self.clean.as_ref().is_some_and(|clean| *clean != self.snapshot())
    }

    fn saved_text(&self, field: TextField) -> Option<&String> {
        self.clean
            .as_ref()?
            .texts
            .iter()
            .find(|(known, _)| *known == field)
            .map(|(_, text)| text)
    }

    /// Whether the checkbox differs from the stored preset.
    pub fn switch_changed(&self, switch: Switch) -> bool {
        let Some(clean) = self.clean.as_ref().filter(|_| !switch.is_general()) else {
            return false;
        };
        clean.switches.contains(&switch) != self.is_on(switch)
    }

    pub fn text_changed(&self, field: TextField) -> bool {
        self.saved_text(field).is_some_and(|saved| *saved != self.text(field))
    }

    pub fn scopes_changed(&self) -> bool {
        self.clean
            .as_ref()
            .is_some_and(|clean| clean.overrides != self.scope.persisted_overrides())
    }

    pub fn section_changed(&self, section: Section) -> bool {
        let any_switch = |list: &[Switch]| list.iter().any(|switch| self.switch_changed(*switch));
        match section {
            Section::General => self.is_dirty(),
            Section::Search => {
                any_switch(&SEARCH_SWITCHES) || self.text_changed(TextField::Threads) || self.scopes_changed()
            }
            Section::Tools => any_switch(&TOOLS_SWITCHES) || TOOLS_TEXTS.iter().any(|field| self.text_changed(*field)),
            Section::Thumbnails => any_switch(&THUMBNAIL_SWITCHES),
            Section::Cache => any_switch(&CACHE_SWITCHES),
            Section::Layout | Section::Notifications | Section::Selection => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::General;

    fn clean_state() -> SettingsState {
        let mut state = SettingsState::default();
        state.mark_clean();
        state
    }

    #[test]
    fn a_fresh_state_has_nothing_changed() {
        let state = clean_state();
        assert!(!state.is_dirty());
        assert!(Section::ALL.iter().all(|section| !state.section_changed(*section)));
    }

    #[test]
    fn a_flipped_search_option_marks_its_row_and_its_section_only() {
        let mut state = clean_state();
        state.flip(Switch::Search(Search::Recursive));
        assert!(state.is_dirty());
        assert!(state.switch_changed(Switch::Search(Search::Recursive)));
        assert!(state.section_changed(Section::Search));
        assert!(!state.section_changed(Section::Cache));
        state.flip(Switch::Search(Search::Recursive));
        assert!(!state.is_dirty());
    }

    #[test]
    fn global_options_do_not_make_a_preset_unsaved() {
        let mut state = clean_state();
        state.flip(Switch::General(General::DarkTheme));
        state.choices.insert(Combo::Language, 3);
        state.presets.names[0] = "Work".to_owned();
        assert!(!state.is_dirty());
    }

    #[test]
    fn a_tool_override_marks_the_scopes_row() {
        let mut state = clean_state();
        state
            .scope
            .overrides
            .entry("big_files".to_owned())
            .or_default()
            .allowed_extensions = Some("mp3".to_owned());
        assert!(state.scopes_changed());
        assert!(state.section_changed(Section::Search));
        assert!(state.is_dirty());
    }

    #[test]
    fn the_scope_values_of_the_sets_are_not_part_of_the_preset() {
        let mut state = clean_state();
        state.texts.insert(TextField::AllowedExtensions, "jpg".to_owned());
        assert!(!state.is_dirty());
        state.texts.insert(TextField::HashMinimum, "1".to_owned());
        assert!(state.text_changed(TextField::HashMinimum));
        assert!(state.section_changed(Section::Tools));
    }
}
