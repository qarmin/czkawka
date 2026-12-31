//! The preset row of the general settings: the combo box of presets with Edit name, or while a name is edited, a
//! line edit for it with Save, as Krokiet's `Presets`.

use std::collections::{HashMap, HashSet};

use zelazo::{
    app::{Element, ViewCx},
    ir::{
        Dimension, FlexDirection, LayoutStyle,
        tokens::{color, radius, typography},
    },
    widgets::{ElementExt, FieldLook, text_input},
};

use crate::{
    Msg,
    options::{Combo, Switch, TextField},
    preset_list::PresetListMsg,
    settings::{ITEM, LABEL_WIDTH, SettingsState, dotted, label_cell, row, wrapping_row},
    widgets::{
        controls::{dialog_button, field_look, focus_line, style, text, with_clear_button},
        i18n::fl,
        tokens,
    },
};

/// The names of the presets as the user left them, the name being edited, and what Save put in each preset.
#[derive(Clone, Debug, PartialEq)]
pub struct Presets {
    /// The regular presets and, last, the reserved one the command line uses.
    pub names: Vec<String>,
    /// The preset loaded at startup.
    pub default: usize,
    pub draft: Option<String>,
    saved: HashMap<usize, Snapshot>,
}

pub const DEFAULT_REGULAR_PRESETS: usize = 3;
pub const MAX_REGULAR_PRESETS: usize = 50;
pub const RESERVED_NAME: &str = "CLI Folders";
const MIN_ENTRIES: usize = 2;

pub fn default_names() -> Vec<String> {
    (1..=DEFAULT_REGULAR_PRESETS)
        .map(|number| format!("Preset {number}"))
        .chain([RESERVED_NAME.to_owned()])
        .collect()
}

/// The list always ends with the reserved entry and has at least one regular preset.
pub fn normalize_names(mut names: Vec<String>) -> Vec<String> {
    if names.is_empty() {
        return default_names();
    }
    if names.len() > MAX_REGULAR_PRESETS + 1 {
        let reserved = names.pop().unwrap_or_else(|| RESERVED_NAME.to_owned());
        names.truncate(MAX_REGULAR_PRESETS);
        names.push(reserved);
    }
    if names.len() < MIN_ENTRIES {
        names.push(RESERVED_NAME.to_owned());
    }
    names
}

impl Presets {
    /// The slot of the reserved preset, which is also how many regular ones there are.
    pub const fn reserved(&self) -> usize {
        self.names.len().saturating_sub(1)
    }

    pub fn is_reserved(&self, preset: usize) -> bool {
        preset >= self.reserved()
    }

    /// The snapshots of the mock follow their presets when a slot opens at `position`.
    pub fn insert_slot(&mut self, position: usize) {
        self.saved = std::mem::take(&mut self.saved)
            .into_iter()
            .map(|(slot, snapshot)| (if slot >= position { slot + 1 } else { slot }, snapshot))
            .collect();
    }

    /// ... and when the slot at `position` closes.
    pub fn remove_slot(&mut self, position: usize) {
        self.saved = std::mem::take(&mut self.saved)
            .into_iter()
            .filter(|(slot, _)| *slot != position)
            .map(|(slot, snapshot)| (if slot > position { slot - 1 } else { slot }, snapshot))
            .collect();
    }

    /// The name of a copy of `name` that no preset has yet.
    pub fn copy_name(&self, name: &str) -> String {
        let first = fl(
            "settings_preset_copy_name",
            &[("name", name.to_owned())],
            format!("{name} (copy)"),
        );
        if !self.names.contains(&first) {
            return first;
        }
        (2..=self.names.len() + 2)
            .map(|number| format!("{first} {number}"))
            .find(|candidate| !self.names.contains(candidate))
            .unwrap_or(first)
    }
}

/// Where the default preset goes when the preset at `deleted` leaves the list.
pub const fn default_after_delete(default: usize, deleted: usize) -> usize {
    if default > deleted {
        default - 1
    } else if default == deleted {
        0
    } else {
        default
    }
}

/// The settings a preset keeps.
#[derive(Clone, Debug, PartialEq)]
struct Snapshot {
    switches: HashSet<Switch>,
    choices: HashMap<Combo, usize>,
    texts: HashMap<TextField, String>,
    scale: f32,
}

/// The buttons under the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetAction {
    Save,
    Load,
    Reset,
}

impl PresetAction {
    pub const ALL: [Self; 3] = [Self::Save, Self::Load, Self::Reset];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Save => "Save",
            Self::Load => "Load",
            Self::Reset => "Reset",
        }
    }
}

impl Default for Presets {
    fn default() -> Self {
        Self {
            names: default_names(),
            default: 0,
            draft: None,
            saved: HashMap::new(),
        }
    }
}

/// Save keeps the settings in the chosen preset, Load brings them back, Reset returns to the defaults; what was done
/// goes to the messages.
pub fn act(state: &mut SettingsState, action: PresetAction, persist: bool) -> String {
    let note = act_unmarked(state, action, persist);
    if matches!(action, PresetAction::Save | PresetAction::Load) {
        state.mark_clean();
    }
    note
}

fn act_unmarked(state: &mut SettingsState, action: PresetAction, persist: bool) -> String {
    let chosen = state.chosen_index(Combo::Preset);
    let name = state.presets.names.get(chosen).cloned().unwrap_or_default();
    let number = (chosen + 1).to_string();
    let preset = |key: &str, english: String| fl(key, &[("preset_idx", number.clone())], english);
    let failed = |key: &str, reason: String, english: &str| {
        fl(
            key,
            &[("preset_idx", number.clone()), ("reason", reason.clone())],
            format!("{english} {number} - reason {reason}"),
        )
    };
    match action {
        PresetAction::Save => {
            let snapshot = Snapshot {
                switches: state.switches.clone(),
                choices: state.choices.clone(),
                texts: state.texts.clone(),
                scale: state.scale,
            };
            state.presets.saved.insert(chosen, snapshot);
            if persist {
                return match crate::persist::save(state, chosen) {
                    Ok(_) => preset("rust_saved_preset", format!("Saved preset {number}")),
                    Err(error) => failed("rust_cannot_save_preset", error, "Cannot save preset"),
                };
            }
            preset("rust_saved_preset", format!("Saved preset {number}"))
        }
        PresetAction::Load if persist => match crate::persist::load(state, chosen) {
            Ok(true) => preset("rust_loaded_preset", format!("Loaded preset {number}")),
            Ok(false) => format!("{name} has no saved settings yet"),
            Err(error) => failed("rust_cannot_load_preset", error, "Cannot change and load preset"),
        },
        PresetAction::Load => match state.presets.saved.get(&chosen).cloned() {
            Some(snapshot) => {
                state.switches = snapshot.switches;
                state.choices = snapshot.choices;
                state.texts = snapshot.texts;
                state.choices.insert(Combo::Preset, chosen);
                state.scale = snapshot.scale;
                preset("rust_loaded_preset", format!("Loaded preset {number}"))
            }
            None => format!("{name} has no saved settings yet"),
        },
        PresetAction::Reset => {
            let fresh = SettingsState::default();
            let general: Vec<Switch> = state
                .switches
                .iter()
                .copied()
                .filter(|switch| switch.is_general())
                .collect();
            let language = state.choices.get(&Combo::Language).copied();
            state.switches = fresh
                .switches
                .into_iter()
                .filter(|switch| !switch.is_general())
                .chain(general)
                .collect();
            state.choices = HashMap::from([(Combo::Preset, chosen)]);
            if let Some(language) = language {
                state.choices.insert(Combo::Language, language);
            }
            state.texts = fresh.texts;
            state.scope.overrides.clear();
            state.scope.add_tool_defaults();
            preset("rust_reset_preset", format!("Reset preset {number}"))
        }
    }
}

pub fn update(state: &mut SettingsState, msg: &Msg) {
    let chosen = state.chosen_index(Combo::Preset);
    let presets = &mut state.presets;
    match msg {
        Msg::EditPresetName => presets.draft = presets.names.get(chosen).cloned(),
        Msg::PresetNameDraft(name) => presets.draft = Some(name.clone()),
        Msg::SavePresetName => {
            if let (Some(name), Some(slot)) = (presets.draft.take(), presets.names.get_mut(chosen)) {
                *slot = name;
            }
        }
        _ => {}
    }
}

pub fn rows(state: &SettingsState, cx: &ViewCx) -> Vec<Element<Msg>> {
    let dirty = state.is_dirty();
    let mut rows = vec![dotted("preset", dirty, name_row(state, cx, dirty))];
    let presets = &state.presets;
    let chosen = state.chosen_index(Combo::Preset);
    let default_name = presets.names.get(presets.default).map_or("", String::as_str);
    rows.push(dotted(
        "default-preset",
        false,
        row(
            "default-preset-row",
            vec![
                label_cell(
                    "default-preset-label",
                    &fl("settings_preset_default_label", &[], "Default preset:".to_owned()),
                    LABEL_WIDTH,
                ),
                text("default-preset-name", default_name, typography::BODY, color::ON_SURFACE),
                dialog_button(
                    "set-default-preset",
                    None,
                    &fl("settings_preset_set_default", &[], "Set as default".to_owned()),
                    chosen != presets.default && !presets.is_reserved(chosen),
                    Msg::PresetList(PresetListMsg::SetDefault),
                ),
            ],
        ),
    ));
    if dirty {
        rows.push(dotted(
            "preset-unsaved",
            false,
            text(
                "preset-unsaved-note",
                fl(
                    "settings_preset_unsaved",
                    &[],
                    "Unsaved changes - press Save to keep them or Load to discard them before switching the preset"
                        .to_owned(),
                ),
                tokens::SMALL,
                tokens::UNSAVED,
            ),
        ));
    }
    rows
}

fn name_row(state: &SettingsState, cx: &ViewCx, dirty: bool) -> Element<Msg> {
    let chosen = state.chosen_index(Combo::Preset);
    let Some(draft) = &state.presets.draft else {
        let names: Vec<&str> = state.presets.names.iter().map(String::as_str).collect();
        let combo = crate::widgets::combo::Combo {
            key: "preset",
            values: &names,
            chosen,
            open: state.open == Some(Combo::Preset),
            height: crate::widgets::combo::HEIGHT,
            disabled: dirty,
        }
        .view(
            Msg::ToggleCombo(Combo::Preset),
            Msg::ToggleCombo(Combo::Preset),
            |index| Msg::Choose(Combo::Preset, index),
        );
        let presets = &state.presets;
        let can_delete = !presets.is_reserved(chosen) && presets.reserved() > 1;
        let button = |key: &str, english: &str, ftl: &str, enabled: bool, msg: Msg| {
            dialog_button(key, None, &fl(ftl, &[], english.to_owned()), enabled, msg)
        };
        return wrapping_row(
            "preset-row",
            vec![
                label_cell(
                    "preset-label",
                    &fl("settings_current_preset", &[], "Current Preset:".to_owned()),
                    LABEL_WIDTH,
                ),
                combo,
                dialog_button("edit-name", None, "Edit name", true, Msg::EditPresetName),
                button(
                    "preset-new",
                    "New",
                    "settings_preset_new",
                    !dirty,
                    Msg::PresetList(PresetListMsg::New),
                ),
                button(
                    "preset-duplicate",
                    "Duplicate",
                    "settings_preset_duplicate",
                    true,
                    Msg::PresetList(PresetListMsg::Duplicate),
                ),
                button(
                    "preset-delete",
                    "Delete",
                    "settings_preset_delete",
                    can_delete,
                    Msg::PresetList(PresetListMsg::DeleteAsk),
                ),
            ],
        );
    };
    let input = text_input(cx, "preset-name", "Preset name", draft.clone())
        .look(FieldLook {
            height: ITEM,
            ..field_look(true)
        })
        .build()
        .on_input(Msg::PresetNameDraft)
        .on_submit(|_| Msg::SavePresetName)
        .style(style(
            Some(tokens::FIELD),
            Some(tokens::BUTTON_BORDER),
            Some(radius::SM),
        ));
    let input = with_clear_button(
        cx,
        "preset-name",
        (false, !draft.is_empty()),
        Msg::cleared("preset-name", Msg::PresetNameDraft(String::new())),
        input,
    );
    let input = focus_line(cx, "preset-name", false, input);
    let field = Element::container("preset-name-box")
        .layout(LayoutStyle {
            grow: 1.0,
            basis: Dimension::Px(0.0),
            direction: FlexDirection::Column,
            ..LayoutStyle::default()
        })
        .child(input);
    row(
        "preset-row",
        vec![
            text(
                "preset-label",
                format!("Choose name for prefix {}", chosen + 1),
                typography::BODY,
                color::ON_SURFACE,
            ),
            field,
            dialog_button("save-name", None, "Save", true, Msg::SavePresetName),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::{General, Search};

    #[test]
    fn a_reset_restores_the_tool_settings_and_keeps_the_general_ones() {
        let mut state = SettingsState::default();
        state.flip(Switch::General(General::DarkTheme));
        state.flip(Switch::Search(Search::Recursive));
        state.choices.insert(Combo::Language, 3);
        state.scale = 1.75;
        let dark = state.is_on(Switch::General(General::DarkTheme));
        let recursive = SettingsState::default().is_on(Switch::Search(Search::Recursive));
        act(&mut state, PresetAction::Reset, false);
        assert_eq!(state.is_on(Switch::General(General::DarkTheme)), dark);
        assert_eq!(state.is_on(Switch::Search(Search::Recursive)), recursive);
        assert_eq!(state.chosen_index(Combo::Language), 3);
        assert!((state.scale - 1.75).abs() < f32::EPSILON);
    }
}
