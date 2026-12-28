use std::{
    path::MAIN_SEPARATOR,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use crossbeam_channel::Sender;
use czkawka_core::common::{
    path_utils::{text_for_display, text_to_path},
    progress_data::ProgressData,
};
use log::{error, info, warn};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel, Weak};

use crate::{
    ActiveTab, Callabler, GuiState, MainWindow, RenameFileRequest,
    common::StrDataBadNames,
    model_operations::model_processor::{MessageType, ModelProcessor, ProcessFunction},
    simpler_model::{SimplerSingleMainListModel, ToSimplerVec},
};

pub(crate) fn connect_rename(app: &MainWindow, progress_sender: Sender<ProgressData>, stop_flag: Arc<AtomicBool>) {
    let a = app.as_weak();
    app.global::<Callabler>().on_rename_files(move || {
        let weak_app = a.clone();
        let progress_sender = progress_sender.clone();
        let stop_flag = stop_flag.clone();
        stop_flag.store(false, Ordering::Relaxed);
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let active_tab = app.global::<GuiState>().get_active_tab();

        let processor = ModelProcessor::new(active_tab);
        match active_tab {
            ActiveTab::BadExtensions => {
                processor.rename_bad_extensions(progress_sender, weak_app, stop_flag);
            }
            ActiveTab::BadNames => {
                processor.rename_bad_file_names(progress_sender, weak_app, stop_flag);
            }
            _ => panic!("{active_tab:?} is not supported for renaming bad extensions/bad file names"),
        }
    });

    connect_rename_single_file(app);
}

// Issue #162: arbitrary per-row rename to a user-supplied name.
// Unlike `rename_files` (a batch confirm over checked items in BadExtensions/BadNames),
// this renames a single row to any name and updates the row in place - the file stays in its group.
fn connect_rename_single_file(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>().on_rename_single_file(move |request| {
        let RenameFileRequest { row_idx: idx, new_name } = request;
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let active_tab = app.global::<GuiState>().get_active_tab();
        let model = active_tab.get_tool_model(&app);
        let path_idx = active_tab.get_str_path_idx();
        let name_idx = active_tab.get_str_name_idx();

        let report_failure = |app: &MainWindow, msg: String| {
            app.invoke_show_error_popup(msg.into());
        };

        let new_name = new_name.trim();
        if !is_valid_rename_target_name(new_name) {
            warn!("Single rename rejected (row {idx}): invalid name {new_name:?}");
            report_failure(&app, crate::flk!("rust_rename_single_invalid_name"));
            return;
        }

        let row = model.row_data(idx as usize).unwrap_or_else(|| {
            panic!(
                "Single rename: no row at index {idx} (model has {} rows)",
                model.row_count()
            )
        });
        if row.header_row {
            warn!("Single rename aborted: row {idx} is a header row");
            report_failure(&app, crate::flk!("rust_rename_single_invalid_name"));
            return;
        }
        let folder = row.val_str.iter().nth(path_idx).map_or_default(|s| s.to_string());
        let old_name = row.val_str.iter().nth(name_idx).map_or_default(|s| s.to_string());
        if new_name == text_for_display(&old_name) {
            warn!("Single rename skipped (row {idx}): new name equals current name {old_name:?}");
            report_failure(&app, crate::flk!("rust_rename_single_same_name"));
            return;
        }

        let old_full_path = build_full_path(&folder, &old_name);
        let new_full_path = build_full_path(&folder, new_name);

        if text_to_path(&new_full_path).exists() {
            warn!("Single rename rejected: target {new_full_path:?} already exists");
            report_failure(&app, crate::flk!("rust_rename_single_target_exists"));
            return;
        }
        if let Err(e) = std::fs::rename(text_to_path(&old_full_path), text_to_path(&new_full_path)) {
            error!("Failed to rename {old_full_path:?} to {new_full_path:?}: {e}");
            report_failure(
                &app,
                crate::flk!(
                    "rust_failed_to_rename_file",
                    old_path = text_for_display(&old_full_path).into_owned(),
                    new_path = text_for_display(&new_full_path).into_owned(),
                    error = e.to_string()
                ),
            );
            return;
        }
        info!("Renamed {old_full_path:?} to {new_full_path:?}");

        // Update the Name cell in place - keeps the file in its duplicate/similar group.
        let new_val_str: Vec<SharedString> = row
            .val_str
            .iter()
            .enumerate()
            .map(|(i, s)| if i == name_idx { new_name.into() } else { s })
            .collect();
        let mut row = row;
        row.val_str = ModelRc::new(VecModel::from(new_val_str));
        model.set_row_data(idx as usize, row);

        app.global::<GuiState>().set_info_text(
            crate::flk!(
                "rust_renamed_file",
                old_name = text_for_display(&old_name).into_owned(),
                new_name = new_name.to_string()
            )
            .into(),
        );
    });

    // Live check used by the rename popup to disable OK and show a warning when the new name
    // already exists on disk. Returns false for empty/invalid/unchanged names (those are handled
    // by separate warnings), so it only reports a genuine pre-existing target.
    let a = app.as_weak();
    app.global::<Callabler>().on_rename_target_exists(move |request| {
        let RenameFileRequest { row_idx: idx, new_name } = request;
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let active_tab = app.global::<GuiState>().get_active_tab();
        let model = active_tab.get_tool_model(&app);
        let path_idx = active_tab.get_str_path_idx();
        let name_idx = active_tab.get_str_name_idx();

        let new_name = new_name.trim();
        if !is_valid_rename_target_name(new_name) {
            return false;
        }

        let row = model.row_data(idx as usize).unwrap_or_else(|| {
            panic!(
                "Rename target check: no row at index {idx} (model has {} rows)",
                model.row_count()
            )
        });
        if row.header_row {
            return false;
        }
        let folder = row.val_str.iter().nth(path_idx).map_or_default(|s| s.to_string());
        let old_name = row.val_str.iter().nth(name_idx).map_or_default(|s| s.to_string());
        if new_name == text_for_display(&old_name) {
            return false;
        }

        let new_full_path = build_full_path(&folder, new_name);
        text_to_path(&new_full_path).exists()
    });
}

fn is_valid_rename_target_name(new_name: &str) -> bool {
    // U+FFFD in the popup stands for a broken byte, saving it would lose the original one
    !new_name.is_empty() && !new_name.contains(['/', '\\', '\u{FFFD}'])
}

fn build_full_path(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_string()
    } else {
        format!("{folder}{MAIN_SEPARATOR}{name}")
    }
}

impl ModelProcessor {
    fn rename_bad_extensions(
        self,
        progress_sender: Sender<ProgressData>,
        weak_app: Weak<MainWindow>,
        stop_flag: Arc<AtomicBool>,
    ) {
        let model = self
            .active_tab
            .get_tool_model(&weak_app.upgrade().expect("Failed to upgrade app :("));
        let simpler_model = model.to_simpler_enumerated_vec();
        thread::spawn(move || {
            let path_idx = self.active_tab.get_str_path_idx();
            let name_idx = self.active_tab.get_str_name_idx();
            let ext_idx = self.active_tab.get_str_proper_extension();

            let rm_fnc = move |data: &SimplerSingleMainListModel| {
                rename_single_extension_item(data, path_idx, name_idx, ext_idx)
            };

            self.process_and_update_gui_state(
                &weak_app,
                stop_flag,
                &progress_sender,
                simpler_model,
                &ProcessFunction::Simple(Box::new(rm_fnc)),
                MessageType::Rename,
                false,
            );
        });
    }
    fn rename_bad_file_names(
        self,
        progress_sender: Sender<ProgressData>,
        weak_app: Weak<MainWindow>,
        stop_flag: Arc<AtomicBool>,
    ) {
        let model = self
            .active_tab
            .get_tool_model(&weak_app.upgrade().expect("Failed to upgrade app :("));
        let simpler_model = model.to_simpler_enumerated_vec();
        thread::spawn(move || {
            let path_idx = self.active_tab.get_str_path_idx();
            let name_idx = self.active_tab.get_str_name_idx();
            let new_name_idx = StrDataBadNames::NewName as usize;

            let rm_fnc = move |data: &SimplerSingleMainListModel| {
                rename_single_file_name_item(data, path_idx, name_idx, new_name_idx)
            };

            self.process_and_update_gui_state(
                &weak_app,
                stop_flag,
                &progress_sender,
                simpler_model,
                &ProcessFunction::Simple(Box::new(rm_fnc)),
                MessageType::Rename,
                false,
            );
        });
    }
}

#[cfg(not(test))]
fn rename_single_file_name_item(
    data: &SimplerSingleMainListModel,
    path_idx: usize,
    name_idx: usize,
    new_file_name_idx: usize,
) -> Result<(), String> {
    use std::path::MAIN_SEPARATOR;
    let folder = &data.val_str[path_idx];
    let file_name = &data.val_str[name_idx];
    let new_file_name = &data.val_str[new_file_name_idx];

    let new_full_path = format!("{folder}{MAIN_SEPARATOR}{new_file_name}");
    let old_full_path = format!("{folder}{MAIN_SEPARATOR}{file_name}");

    if let Err(e) = std::fs::rename(text_to_path(&old_full_path), text_to_path(&new_full_path)) {
        Err(crate::flk!(
            "rust_failed_to_rename_file",
            old_path = text_for_display(&old_full_path).into_owned(),
            new_path = text_for_display(&new_full_path).into_owned(),
            error = e.to_string()
        ))
    } else {
        Ok(())
    }
}

#[cfg(not(test))]
fn rename_single_extension_item(
    data: &SimplerSingleMainListModel,
    path_idx: usize,
    name_idx: usize,
    ext_idx: usize,
) -> Result<(), String> {
    use std::path::MAIN_SEPARATOR;
    let folder = &data.val_str[path_idx];
    let file_name = &data.val_str[name_idx];
    let new_extension = &data.val_str[ext_idx];

    let file_stem = std::path::Path::new(&file_name)
        .file_stem()
        .map_or_default(|e| e.to_string_lossy().to_string());
    let new_full_path = format!("{folder}{MAIN_SEPARATOR}{file_stem}.{new_extension}");
    let old_full_path = format!("{folder}{MAIN_SEPARATOR}{file_name}");

    if let Err(e) = std::fs::rename(text_to_path(&old_full_path), text_to_path(&new_full_path)) {
        Err(crate::flk!(
            "rust_failed_to_rename_file",
            old_path = text_for_display(&old_full_path).into_owned(),
            new_path = text_for_display(&new_full_path).into_owned(),
            error = e.to_string()
        ))
    } else {
        Ok(())
    }
}

#[cfg(test)]
fn rename_single_extension_item(
    data: &SimplerSingleMainListModel,
    path_idx: usize,
    _name_idx: usize,
    _ext_idx: usize,
) -> Result<(), String> {
    let full_path = &data.val_str[path_idx];
    if full_path.contains("test_error") {
        return Err(format!("Test error for item: {full_path}"));
    }
    Ok(())
}

#[cfg(test)]
fn rename_single_file_name_item(
    data: &SimplerSingleMainListModel,
    path_idx: usize,
    _name_idx: usize,
    _file_name: usize,
) -> Result<(), String> {
    let full_path = &data.val_str[path_idx];
    if full_path.contains("test_error") {
        return Err(format!("Test error for item: {full_path}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crossbeam_channel::{Receiver, unbounded};
    use slint::{Model, ModelRc, VecModel};

    use super::*;
    use crate::{
        ActiveTab, SingleMainListModel, common::create_model_from_model_vec, simpler_model::ToSlintModel,
        test_common::get_model_vec,
    };

    impl ModelProcessor {
        pub(crate) fn process_rename_test(
            &self,
            progress_sender: Sender<ProgressData>,
            model: ModelRc<SingleMainListModel>,
        ) -> Option<(Vec<SingleMainListModel>, Vec<String>, usize, usize)> {
            let items_queued_to_delete = model.iter().filter(|e| e.checked).count();
            if items_queued_to_delete == 0 {
                return None; // No items to delete
            }
            let simplified_model = model.to_simpler_enumerated_vec();

            let path_idx = 0;
            let name_idx = 0;
            let ext_idx = 0;

            let rm_fnc = move |data: &SimplerSingleMainListModel| {
                rename_single_extension_item(data, path_idx, name_idx, ext_idx)
            };

            let output = Self::process_items(
                simplified_model,
                items_queued_to_delete,
                progress_sender,
                &Arc::default(),
                &ProcessFunction::Simple(Box::new(rm_fnc)),
                MessageType::Rename,
                self.active_tab.get_int_size_opt_idx(),
                false,
            );

            let (new_simple_model, errors, items_deleted) = Self::remove_processed_items_from_model(output);

            Some((
                new_simple_model.to_vec_model(),
                errors,
                items_queued_to_delete,
                items_deleted,
            ))
        }
    }

    #[test]
    fn test_no_rename_items() {
        let (progress, _receiver): (Sender<ProgressData>, Receiver<ProgressData>) = unbounded();
        let model = get_model_vec(10);
        let model = create_model_from_model_vec(&model);
        let processor = ModelProcessor::new(ActiveTab::EmptyFolders);
        assert!(processor.process_rename_test(progress, model).is_none());
    }

    #[test]
    fn test_rename_bad_extensions() {
        let (progress, _receiver): (Sender<ProgressData>, Receiver<ProgressData>) = unbounded();
        let mut model = get_model_vec(10);
        model[0].checked = true;
        model[0].val_str = ModelRc::new(VecModel::from(vec!["normal1".to_string().into(); 10]));
        model[1].checked = true;
        model[1].val_str = ModelRc::new(VecModel::from(vec!["normal2".to_string().into(); 10]));
        model[3].checked = true;
        model[3].val_str = ModelRc::new(VecModel::from(vec!["test_error".to_string().into(); 10]));
        let model = create_model_from_model_vec(&model);
        let processor = ModelProcessor::new(ActiveTab::EmptyFolders);
        let (new_model, errors, items_queued_to_delete, items_deleted) =
            processor.process_rename_test(progress, model).unwrap();

        assert_eq!(new_model.len(), 8);
        assert_eq!(errors.len(), 1);
        assert_eq!(items_queued_to_delete, 3);
        assert_eq!(items_deleted, 2);

        assert!(new_model[1].checked);
        assert!(new_model[1].val_str.iter().all(|s| s == "test_error"));
        assert!(!new_model[0].checked);
        assert!(new_model.iter().skip(2).all(|model| !model.checked));
    }

    #[test]
    fn test_is_valid_rename_target_name() {
        assert!(is_valid_rename_target_name("new_name.txt"));
        assert!(!is_valid_rename_target_name(""));
        assert!(!is_valid_rename_target_name("has/slash"));
        assert!(!is_valid_rename_target_name("has\\backslash"));
        assert!(!is_valid_rename_target_name("still broken \u{FFFD}.txt"));
    }

    #[test]
    fn test_build_full_path_empty_folder() {
        assert_eq!(build_full_path("", "file.txt"), "file.txt");
    }

    #[test]
    fn test_build_full_path_with_folder() {
        assert_eq!(
            build_full_path("/home/user", "file.txt"),
            format!("/home/user{MAIN_SEPARATOR}file.txt")
        );
    }
}
