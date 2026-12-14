use std::{path::PathBuf, thread};

use czkawka_core::common::fs_ops::{remove_single_file, remove_single_folder};
use humansize::{BINARY, format_size};
use log::error;
use slint::ComponentHandle;

use crate::{
    FileSearchState, GuiState, MainWindow, PopupRequest, Translations, connect_row_selection::clipboard::set_clipboard,
    file_search::FileSearchView, flk,
};

struct Target {
    index: u32,
    path: PathBuf,
    is_directory: bool,
}

struct DeleteOutcome {
    removed: Vec<u32>,
    failed: usize,
    first_error: Option<String>,
}

impl FileSearchView {
    pub(super) fn row_path(&self, row: usize) -> Option<PathBuf> {
        let index = self.model.entry_at(row)?;
        let table = self.model.table()?;
        let path = table.read().expect("Table lock poisoned").path(index);
        Some(path)
    }

    pub(super) fn open_row(&self, row: usize, parent: bool) {
        let Some(path) = self.row_path(row) else {
            return;
        };
        let target = if parent {
            path.parent().map_or(path.clone(), std::path::Path::to_path_buf)
        } else {
            path
        };
        thread::spawn(move || {
            if let Err(e) = open::that_detached(&target) {
                error!("Failed to open \"{}\": {e}", target.to_string_lossy());
            }
        });
    }

    pub(super) fn copy_row_path(&self, row: usize) {
        if let Some(path) = self.row_path(row) {
            set_clipboard(path.to_string_lossy().into_owned());
        }
    }

    /// Fills the text of the shared delete or trash confirmation popup with what the selection covers.
    pub(super) fn prepare_confirmation(&self, app: &MainWindow, request: PopupRequest) {
        let Some(table) = self.model.table() else {
            return;
        };
        let plan = table
            .read()
            .expect("Table lock poisoned")
            .removal_plan(&self.model.visible_checked());
        let summary = flk!(
            "file_search_confirm_summary",
            files = plan.files,
            directories = plan.directories,
            size = format_size(plan.bytes, BINARY)
        );
        let translations = app.global::<Translations>();
        match request {
            PopupRequest::Trash => {
                translations
                    .set_trash_confirmation_text(format!("{}\n\n{summary}", flk!("rust_trash_confirmation")).into());
            }
            _ => translations
                .set_delete_confirmation_text(format!("{}\n\n{summary}", flk!("rust_delete_confirmation")).into()),
        }
    }

    pub(super) fn delete_selected(&self, app: &MainWindow, remove_to_trash: bool) {
        let state = app.global::<FileSearchState>();
        if state.get_busy() {
            return;
        }
        let Some(table) = self.model.table() else {
            return;
        };
        let targets = {
            let table = table.read().expect("Table lock poisoned");
            table
                .removal_plan(&self.model.visible_checked())
                .top_level
                .iter()
                .filter_map(|&index| {
                    Some(Target {
                        index,
                        path: table.path(index),
                        is_directory: table.get(index)?.is_directory(),
                    })
                })
                .collect::<Vec<_>>()
        };
        if targets.is_empty() {
            return;
        }
        state.set_busy(true);
        let weak = app.as_weak();
        let spawned = thread::Builder::new().name("file-search-delete".into()).spawn(move || {
            let outcome = delete_targets(&targets, remove_to_trash);
            let shown = weak.upgrade_in_event_loop(move |app| {
                super::with_view(|view| view.finish_delete(&app, outcome));
            });
            if let Err(e) = shown {
                error!("Failed to update the file search results after deleting: {e}");
            }
        });
        if let Err(e) = spawned {
            error!("Failed to start the file search delete thread: {e}");
            state.set_busy(false);
        }
    }

    fn finish_delete(&self, app: &MainWindow, outcome: DeleteOutcome) {
        if let Some(table) = self.model.table() {
            table.write().expect("Table lock poisoned").remove(&outcome.removed);
        }
        self.recount_entries();
        let state = app.global::<FileSearchState>();
        state.set_busy(false);
        if let Some(reason) = outcome.first_error {
            app.global::<GuiState>()
                .set_info_text(flk!("file_search_delete_failed", count = outcome.failed, reason = reason).into());
        }
        self.refilter(app);
    }
}

fn delete_targets(targets: &[Target], remove_to_trash: bool) -> DeleteOutcome {
    let mut outcome = DeleteOutcome {
        removed: Vec::new(),
        failed: 0,
        first_error: None,
    };
    for target in targets {
        let result = if target.is_directory {
            remove_single_folder(&target.path.to_string_lossy(), remove_to_trash)
        } else {
            remove_single_file(&target.path, remove_to_trash)
        };
        match result {
            Ok(()) => outcome.removed.push(target.index),
            Err(e) => {
                outcome.failed += 1;
                outcome.first_error.get_or_insert(e);
            }
        }
    }
    outcome
}
