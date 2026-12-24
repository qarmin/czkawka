//! The preset row of the general settings: the combo box of presets with Edit name, or while a name is edited, a
//! line edit for it with Save, as Krokiet's `Presets`.

use std::collections::{HashMap, HashSet};

use krokiet_zelazo_widgets::{
    controls::{dialog_button, field_look, focus_line, style, text, with_clear_button},
    i18n::fl,
    tokens,
};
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
    settings::{ITEM, SettingsState, row},
};

/// The names of the presets as the user left them, the name being edited, and what Save put in each preset.
#[derive(Clone, Debug, PartialEq)]
pub struct Presets {
    pub names: Vec<String>,
    pub draft: Option<String>,
    saved: HashMap<usize, Snapshot>,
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
            names: Combo::Preset.values().iter().map(|name| (*name).to_owned()).collect(),
            draft: None,
            saved: HashMap::new(),
        }
    }
}

/// Save keeps the settings in the chosen preset, Load brings them back, Reset returns to the defaults; what was done
/// goes to the messages.
pub fn act(state: &mut SettingsState, action: PresetAction, persist: bool) -> String {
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

pub fn view(state: &SettingsState, cx: &ViewCx) -> Element<Msg> {
    let chosen = state.chosen_index(Combo::Preset);
    let Some(draft) = &state.presets.draft else {
        let names: Vec<&str> = state.presets.names.iter().map(String::as_str).collect();
        let combo = krokiet_zelazo_widgets::combo::Combo {
            key: "preset",
            values: &names,
            chosen,
            open: state.open == Some(Combo::Preset),
            height: krokiet_zelazo_widgets::combo::HEIGHT,
            disabled: false,
        }
        .view(
            Msg::ToggleCombo(Combo::Preset),
            Msg::ToggleCombo(Combo::Preset),
            |index| Msg::Choose(Combo::Preset, index),
        );
        return row(
            "preset-row",
            vec![
                text("preset-label", "Current Preset:", typography::BODY, color::ON_SURFACE),
                combo,
                dialog_button("edit-name", None, "Edit name", true, Msg::EditPresetName),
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
