use std::{path::PathBuf, thread};

use humansize::{BINARY, format_size};
use log::error;
use slint::{ComponentHandle, SharedString};

use crate::{AppState, FileSearchState, MainWindow, file_search::FileSearchView, flc};

pub(super) struct PendingDelete {
    top_level: Vec<u32>,
}

struct Target {
    index: u32,
    path: PathBuf,
}

struct DeleteOutcome {
    removed: Vec<u32>,
    failed: usize,
    first_error: Option<String>,
}

impl FileSearchView {
    pub(super) fn show_menu(&self, win: &MainWindow, row: usize) {
        let (Some(index), Some(table)) = (self.model.entry_at(row), self.model.table()) else {
            return;
        };
        let (path, parent) = {
            let table = table.read().expect("Table lock poisoned");
            (table.path(index), table.parent_path(index))
        };
        let state = win.global::<FileSearchState>();
        let name = path.file_name().map_or_else(
            || path.to_string_lossy().into_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
        state.set_menu_name(name.into());
        state.set_menu_path(path.to_string_lossy().as_ref().into());
        state.set_menu_parent(parent.to_string_lossy().as_ref().into());
        state.set_menu_visible(true);
    }

    pub(super) fn request_delete(&self, win: &MainWindow) {
        let Some(table) = self.model.table() else {
            return;
        };
        let plan = table
            .read()
            .expect("Table lock poisoned")
            .removal_plan(&self.model.visible_selected());
        if plan.top_level.is_empty() {
            return;
        }
        let message = flc!(
            "file_search_confirm_delete",
            files = plan.files,
            directories = plan.directories,
            size = format_size(plan.bytes, BINARY)
        );
        *self.pending_delete.borrow_mut() = Some(PendingDelete {
            top_level: plan.top_level,
        });
        let state = win.global::<FileSearchState>();
        state.set_confirm_message(message.into());
        state.set_confirm_visible(true);
    }

    pub(super) fn cancel_delete(&self, win: &MainWindow) {
        self.pending_delete.borrow_mut().take();
        win.global::<FileSearchState>().set_confirm_visible(false);
    }

    pub(super) fn confirm_delete(&self, win: &MainWindow) {
        let state = win.global::<FileSearchState>();
        state.set_confirm_visible(false);
        let (Some(pending), Some(table)) = (self.pending_delete.borrow_mut().take(), self.model.table()) else {
            return;
        };
        let targets = {
            let table = table.read().expect("Table lock poisoned");
            pending
                .top_level
                .iter()
                .map(|&index| Target {
                    index,
                    path: table.path(index),
                })
                .collect::<Vec<_>>()
        };
        state.set_busy(true);
        let weak = win.as_weak();
        let spawned = thread::Builder::new().name("file-search-delete".into()).spawn(move || {
            let outcome = delete_targets(&targets);
            let shown = weak.upgrade_in_event_loop(move |win| {
                super::with_view(|view| view.finish_delete(&win, outcome));
            });
            if let Err(e) = shown {
                error!("File search: window gone before the delete result could be shown: {e}");
            }
        });
        if let Err(e) = spawned {
            error!("File search: failed to start the delete thread: {e}");
            state.set_busy(false);
        }
    }

    fn finish_delete(&self, win: &MainWindow, outcome: DeleteOutcome) {
        if let Some(table) = self.model.table() {
            table.write().expect("Table lock poisoned").remove(&outcome.removed);
        }
        self.recount_entries();
        win.global::<FileSearchState>().set_busy(false);
        let message = match outcome.first_error {
            Some(reason) => flc!("file_search_delete_failed", count = outcome.failed, error = reason),
            None => flc!("file_search_deleted", count = outcome.removed.len()),
        };
        win.global::<AppState>().set_status_message(SharedString::from(message));
        self.refilter(win);
    }
}

fn delete_targets(targets: &[Target]) -> DeleteOutcome {
    let mut outcome = DeleteOutcome {
        removed: Vec::new(),
        failed: 0,
        first_error: None,
    };
    for target in targets {
        match crate::file_actions::delete_path(&target.path.to_string_lossy()) {
            Ok(()) => outcome.removed.push(target.index),
            Err(e) => {
                error!("File search: failed to delete {}: {e}", target.path.display());
                outcome.failed += 1;
                outcome.first_error.get_or_insert(e);
            }
        }
    }
    outcome
}
