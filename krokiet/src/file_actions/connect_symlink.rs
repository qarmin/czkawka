use std::{
    path::MAIN_SEPARATOR,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use crossbeam_channel::Sender;
use czkawka_core::common::progress_data::ProgressData;
use slint::{ComponentHandle, Weak};

use crate::{
    Callabler, GuiState, MainWindow,
    model_operations::model_processor::{MessageType, ModelProcessor, ProcessFunction},
    simpler_model::{SimplerSingleMainListModel, ToSimplerVec},
};

pub(crate) fn connect_symlink(app: &MainWindow, progress_sender: Sender<ProgressData>, stop_flag: Arc<AtomicBool>) {
    let a = app.as_weak();
    app.global::<Callabler>().on_softlink_items(move || {
        let weak_app = a.clone();
        let progress_sender = progress_sender.clone();
        let stop_flag = stop_flag.clone();
        stop_flag.store(false, Ordering::Relaxed);
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let active_tab = app.global::<GuiState>().get_active_tab();

        let processor = ModelProcessor::new(active_tab);
        processor.symlink_selected_items(progress_sender, weak_app, stop_flag);
    });
}

impl ModelProcessor {
    fn symlink_selected_items(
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

            let symlink_fnc = move |original: &SimplerSingleMainListModel, derived: &SimplerSingleMainListModel| {
                symlink_single_item(
                    &format!(
                        "{}{MAIN_SEPARATOR}{}",
                        original.val_str[path_idx], original.val_str[name_idx]
                    ),
                    &format!(
                        "{}{MAIN_SEPARATOR}{}",
                        derived.val_str[path_idx], derived.val_str[name_idx]
                    ),
                )
            };

            self.process_and_update_gui_state(
                &weak_app,
                stop_flag,
                &progress_sender,
                simpler_model,
                &ProcessFunction::Related(Box::new(symlink_fnc)),
                MessageType::Symlink,
                false,
            );
        });
    }
}

#[cfg(not(test))]
fn symlink_single_item(original_path: &str, derived_path: &str) -> Result<(), String> {
    use czkawka_core::common::{text_for_display, text_to_path};

    czkawka_core::common::make_file_symlink(text_to_path(original_path), text_to_path(derived_path)).map_err(|e| {
        crate::flk!(
            "rust_symlink_failed",
            name = text_for_display(original_path).into_owned(),
            target = text_for_display(derived_path).into_owned(),
            reason = e.to_string()
        )
    })
}

#[cfg(test)]
fn symlink_single_item(original_path: &str, _derived_path: &str) -> Result<(), String> {
    if original_path.contains("test_error") {
        return Err(format!("Test error for item: {original_path}"));
    }
    Ok(())
}
