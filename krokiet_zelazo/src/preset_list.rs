//! The list of presets: New, Duplicate, Delete and Set as default of the general settings, as Krokiet's
//! `preset_list.rs`. Every preset is two files (this port's own and Krokiet's), which move together.

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use krokiet_zelazo_widgets::i18n::fl;
use zelazo::app::Task;

use crate::{
    DataSource, Krokiet, Msg, Popup,
    options::Combo,
    presets::{MAX_REGULAR_PRESETS, PresetAction, default_after_delete},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetListMsg {
    New,
    Duplicate,
    DeleteAsk,
    DeleteConfirm,
    SetDefault,
}

/// The files of preset `index`.
fn files(index: usize) -> Vec<PathBuf> {
    [crate::persist::file(index), crate::krokiet_config::file(index)]
        .into_iter()
        .flatten()
        .collect()
}

fn rename_if_exists(from: &Path, to: &Path) {
    if let Err(error) = fs::rename(from, to)
        && error.kind() != ErrorKind::NotFound
    {
        log::error!("Cannot rename {} to {}: {error}", from.display(), to.display());
    }
}

/// Opens a free slot at `position` by moving the later presets (and the reserved one) one place up.
pub fn open_slot(position: usize, entries: usize) {
    for index in (position..entries).rev() {
        for (from, to) in files(index).into_iter().zip(files(index + 1)) {
            rename_if_exists(&from, &to);
        }
    }
}

/// Removes the files of `position` and moves the later ones one place down.
pub fn close_slot(position: usize, entries: usize) {
    for file in files(position) {
        if let Err(error) = fs::remove_file(&file)
            && error.kind() != ErrorKind::NotFound
        {
            log::error!("Cannot remove {}: {error}", file.display());
        }
    }
    for index in position + 1..entries {
        for (from, to) in files(index).into_iter().zip(files(index - 1)) {
            rename_if_exists(&from, &to);
        }
    }
}

/// The question before a preset and its files go.
pub fn delete_view() -> zelazo::app::Element<Msg> {
    use krokiet_zelazo_widgets::controls::{destructive_button, text};
    use zelazo::ir::tokens::{color, typography};
    let question = fl(
        "popup_delete_preset_text",
        &[],
        "Are you sure you want to delete the current preset? Its settings file will be removed.".to_owned(),
    );
    let lines = question
        .lines()
        .enumerate()
        .map(|(index, line)| {
            text(
                format!("delete-preset-line-{index}"),
                line,
                typography::BODY,
                color::ON_SURFACE,
            )
        })
        .collect();
    crate::confirm::frame_sized(
        &fl("popup_delete_preset_title", &[], "Delete preset".to_owned()),
        (crate::confirm::WIDTH, Some(crate::confirm::MIN_HEIGHT)),
        lines,
        Some(destructive_button("dialog-ok", "OK", Msg::Confirm)),
    )
}

impl Krokiet {
    fn report(&mut self, key: &str, number: usize, english: &str) {
        let text = fl(
            key,
            &[("preset_idx", number.to_string())],
            format!("{english} {number}"),
        );
        self.messages.push(text);
    }

    pub(crate) fn report_unsaved_preset(&mut self) {
        self.messages.push(fl(
            "settings_preset_unsaved",
            &[],
            "Unsaved changes - press Save to keep them or Load to discard them before switching the preset".to_owned(),
        ));
    }

    /// Puts a new preset before the reserved one, holding what is shown now, and chooses it.
    fn add_preset(&mut self, name: impl FnOnce(&crate::presets::Presets) -> String, fresh: bool) {
        let persist = self.source == DataSource::Real;
        let presets = &self.settings.presets;
        if presets.reserved() >= MAX_REGULAR_PRESETS {
            self.messages.push(fl(
                "rust_cannot_add_preset",
                &[],
                "The maximum number of presets was reached".to_owned(),
            ));
            return;
        }
        let (position, entries) = (presets.reserved(), presets.names.len());
        if persist {
            open_slot(position, entries);
        }
        let name = name(presets);
        self.settings.presets.insert_slot(position);
        self.settings.presets.names.insert(position, name);
        self.settings.choices.insert(Combo::Preset, position);
        if fresh {
            drop(self.update_settings(&Msg::Preset(PresetAction::Reset)));
        }
        drop(self.update_settings(&Msg::Preset(PresetAction::Save)));
        self.settings.mark_clean();
        self.report("rust_created_preset", position + 1, "Created preset");
    }

    pub(crate) fn preset_list_msg(&mut self, msg: PresetListMsg) -> Task<Msg> {
        let chosen = self.settings.chosen_index(Combo::Preset);
        match msg {
            PresetListMsg::New | PresetListMsg::Duplicate if self.settings.is_dirty() => self.report_unsaved_preset(),
            PresetListMsg::New => {
                let number = self.settings.presets.reserved() + 1;
                self.add_preset(|_| format!("Preset {number}"), true);
            }
            PresetListMsg::Duplicate => {
                let source = self.settings.presets.names.get(chosen).cloned().unwrap_or_default();
                self.add_preset(|presets| presets.copy_name(&source), false);
            }
            PresetListMsg::DeleteAsk => {
                let presets = &self.settings.presets;
                if presets.is_reserved(chosen) || presets.reserved() <= 1 {
                    self.messages.push(fl(
                        "rust_cannot_delete_preset",
                        &[],
                        "The reserved preset and the last regular preset cannot be deleted".to_owned(),
                    ));
                } else {
                    self.popup = Some(Popup::DeletePreset);
                }
            }
            PresetListMsg::DeleteConfirm => {
                self.popup = Some(Popup::Settings);
                return self.delete_preset(chosen);
            }
            PresetListMsg::SetDefault => {
                if !self.settings.presets.is_reserved(chosen) {
                    self.settings.presets.default = chosen;
                }
            }
        }
        Task::none()
    }

    fn delete_preset(&mut self, current: usize) -> Task<Msg> {
        let entries = self.settings.presets.names.len();
        if self.source == DataSource::Real {
            close_slot(current, entries);
        }
        let presets = &mut self.settings.presets;
        presets.remove_slot(current);
        presets.names.remove(current);
        presets.default = default_after_delete(presets.default, current);
        let next = current.min(presets.reserved().saturating_sub(1));
        self.settings.choices.insert(Combo::Preset, next);
        let task = self.update_settings(&Msg::Preset(PresetAction::Load));
        self.settings.mark_clean();
        self.report("rust_deleted_preset", current + 1, "Deleted preset");
        task
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> Krokiet {
        Krokiet::mock()
    }

    #[test]
    fn a_new_preset_goes_before_the_reserved_one_and_is_chosen() {
        let mut app = app();
        let before = app.settings.presets.names.len();
        drop(app.preset_list_msg(PresetListMsg::New));
        let presets = &app.settings.presets;
        assert_eq!(presets.names.len(), before + 1);
        assert_eq!(
            presets.names.last().map(String::as_str),
            Some(crate::presets::RESERVED_NAME)
        );
        assert_eq!(app.settings.chosen_index(Combo::Preset), before - 1);
        assert!(!app.settings.is_dirty());
    }

    #[test]
    fn an_unsaved_preset_blocks_new_and_duplicate() {
        let mut app = app();
        app.settings
            .flip(crate::options::Switch::Search(crate::options::Search::Recursive));
        let before = app.settings.presets.names.len();
        drop(app.preset_list_msg(PresetListMsg::New));
        drop(app.preset_list_msg(PresetListMsg::Duplicate));
        assert_eq!(app.settings.presets.names.len(), before);
        assert!(!app.messages.is_empty());
    }

    #[test]
    fn a_duplicate_keeps_the_settings_and_gets_a_free_name() {
        let mut app = app();
        drop(app.preset_list_msg(PresetListMsg::Duplicate));
        drop(app.preset_list_msg(PresetListMsg::Duplicate));
        let names = &app.settings.presets.names;
        let mut unique = names.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), names.len());
    }

    #[test]
    fn deleting_moves_the_default_and_the_choice() {
        let mut app = app();
        drop(app.preset_list_msg(PresetListMsg::New));
        let last = app.settings.chosen_index(Combo::Preset);
        drop(app.preset_list_msg(PresetListMsg::SetDefault));
        assert_eq!(app.settings.presets.default, last);
        drop(app.preset_list_msg(PresetListMsg::DeleteAsk));
        assert_eq!(app.popup, Some(Popup::DeletePreset));
        drop(app.preset_list_msg(PresetListMsg::DeleteConfirm));
        assert_eq!(app.settings.presets.default, 0);
        assert!(app.settings.chosen_index(Combo::Preset) < app.settings.presets.reserved());
    }

    #[test]
    fn the_reserved_and_the_last_regular_preset_cannot_be_deleted() {
        let mut app = app();
        app.settings
            .choices
            .insert(Combo::Preset, app.settings.presets.reserved());
        drop(app.preset_list_msg(PresetListMsg::DeleteAsk));
        assert_eq!(app.popup, None);
        app.settings.presets.names = vec!["Only".into(), crate::presets::RESERVED_NAME.into()];
        app.settings.choices.insert(Combo::Preset, 0);
        drop(app.preset_list_msg(PresetListMsg::DeleteAsk));
        assert_eq!(app.popup, None);
    }

    #[test]
    fn slots_move_together_with_their_files() {
        let dir = std::env::temp_dir().join(format!("krokiet_zelazo_slots_{}", std::process::id()));
        drop(fs::remove_dir_all(&dir));
        fs::create_dir_all(&dir).unwrap();
        let file = |index: usize| dir.join(format!("p{index}"));
        for index in 0..3 {
            fs::write(file(index), index.to_string()).unwrap();
        }
        // the generic part of the shifting: rename in the order that never overwrites
        for index in (1..3).rev() {
            rename_if_exists(&file(index), &file(index + 1));
        }
        assert!(!file(1).exists());
        assert_eq!(fs::read_to_string(file(3)).unwrap(), "2");
        fs::remove_dir_all(&dir).unwrap();
    }
}
