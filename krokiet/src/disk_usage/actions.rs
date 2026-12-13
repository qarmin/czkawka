use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, OnceLock,
        atomic::Ordering,
        mpsc::{Sender, channel},
    },
    thread,
};

use czkawka_core::common::fs_ops::trash_delete;
use log::error;
use slint::ComponentHandle;

use crate::{
    GuiState, MainWindow,
    connect_row_selection::clipboard::set_clipboard,
    disk_usage::view::{ChartContext, refresh_after_zoom, selected_address},
    flk,
};

fn path_of(context: &ChartContext, address: &[u32]) -> Option<PathBuf> {
    let models = context.shared_models.lock().expect("Mutex poisoned");
    models.shared_disk_usage_state.as_ref()?.get_tree().path(address)
}

fn selected_path(context: &ChartContext) -> Option<PathBuf> {
    path_of(context, &selected_address(context)?)
}

pub(super) fn open_selected(context: &ChartContext, parent: bool) {
    if let Some(address) = selected_address(context) {
        open_address(context, &address, parent);
    }
}

pub(super) fn open_address(context: &ChartContext, address: &[u32], parent: bool) {
    let Some(path) = path_of(context, address) else {
        return;
    };
    let target = if parent {
        path.parent().map_or(path.clone(), Path::to_path_buf)
    } else {
        path
    };
    if let Some(queue) = open_queue()
        && let Err(e) = queue.send(target)
    {
        error!("Failed to queue opening \"{}\": worker stopped", e.0.to_string_lossy());
    }
}

fn open_queue() -> Option<&'static Sender<PathBuf>> {
    static QUEUE: OnceLock<Option<Sender<PathBuf>>> = OnceLock::new();
    QUEUE
        .get_or_init(|| {
            let (sender, receiver) = channel::<PathBuf>();
            let spawned = thread::Builder::new().name("disk-usage-open".into()).spawn(move || {
                while let Ok(target) = receiver.recv() {
                    if let Err(e) = open::that_detached(&target) {
                        error!("Failed to open \"{}\": {e}", target.to_string_lossy());
                    }
                }
            });
            match spawned {
                Ok(_) => Some(sender),
                Err(e) => {
                    error!("Failed to start the thread opening items: {e}");
                    None
                }
            }
        })
        .as_ref()
}

pub(super) fn copy_selected_path(context: &ChartContext) {
    if let Some(path) = selected_path(context) {
        set_clipboard(path.to_string_lossy().into_owned());
    }
}

pub(super) fn move_selected_to_trash(app: &MainWindow, context: &Arc<ChartContext>) {
    let Some(address) = selected_address(context) else {
        return;
    };
    let Some(path) = path_of(context, &address) else {
        return;
    };
    if context.trash_in_progress.swap(true, Ordering::AcqRel) {
        return;
    }
    let (weak, context) = (app.as_weak(), Arc::clone(context));
    let trash_flag = Arc::clone(&context);
    let spawned = thread::Builder::new().name("disk-usage-trash".into()).spawn(move || {
        let result = trash_delete(&path);
        context.trash_in_progress.store(false, Ordering::Release);
        let shown = weak.upgrade_in_event_loop(move |app| match result {
            Ok(()) => remove_from_chart(&app, &context, &path),
            Err(e) => {
                error!("Failed to move \"{}\" to the trash: {e}", path.to_string_lossy());
                app.global::<GuiState>()
                    .set_info_text(flk!("disk_usage_trash_failed", path = path.to_string_lossy(), reason = e).into());
            }
        });
        if let Err(e) = shown {
            error!("Failed to update the disk usage chart: {e}");
        }
    });
    if let Err(e) = spawned {
        error!("Failed to start the thread moving an item to the trash: {e}");
        trash_flag.trash_in_progress.store(false, Ordering::Release);
    }
}

fn remove_from_chart(app: &MainWindow, context: &Arc<ChartContext>, path: &Path) {
    let address = {
        let mut models = context.shared_models.lock().expect("Mutex poisoned");
        let Some(tool) = models.shared_disk_usage_state.as_mut() else {
            return;
        };
        let Some(address) = tool.get_tree().address_of_path(path) else {
            return;
        };
        tool.get_tree_mut().remove(&address);
        address
    };
    context.tree_version.fetch_add(1, Ordering::Relaxed);
    {
        let mut view = context.view.lock().expect("View mutex poisoned");
        shift_address_after_removal(&mut view.zoom, &address);
        view.selected = None;
    }
    refresh_after_zoom(app, context);
}

/// Keeps `address` pointing at the same node after the node at `removed` was cut out of the tree.
/// If `address` was inside the removed node, it moves up to the parent of the removed node.
fn shift_address_after_removal(address: &mut Vec<u32>, removed: &[u32]) {
    let Some((&removed_index, removed_parent)) = removed.split_last() else {
        return;
    };
    let Some(&at_level) = address.get(removed_parent.len()) else {
        return;
    };
    if !address.starts_with(removed_parent) {
        return;
    }
    if at_level == removed_index {
        address.truncate(removed_parent.len());
    } else if at_level > removed_index
        && let Some(slot) = address.get_mut(removed_parent.len())
    {
        *slot -= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::shift_address_after_removal;

    fn shifted(address: &[u32], removed: &[u32]) -> Vec<u32> {
        let mut address = address.to_vec();
        shift_address_after_removal(&mut address, removed);
        address
    }

    #[test]
    fn later_sibling_moves_down_by_one() {
        assert_eq!(shifted(&[0, 3, 1], &[0, 1]), [0, 2, 1]);
    }

    #[test]
    fn earlier_sibling_stays() {
        assert_eq!(shifted(&[0, 0, 5], &[0, 1]), [0, 0, 5]);
    }

    #[test]
    fn address_inside_removed_node_moves_to_its_parent() {
        assert_eq!(shifted(&[0, 1, 4, 2], &[0, 1]), [0]);
    }

    #[test]
    fn unrelated_branch_stays() {
        assert_eq!(shifted(&[1, 5], &[0, 1]), [1, 5]);
    }

    #[test]
    fn removing_root_shifts_later_roots() {
        assert_eq!(shifted(&[2, 1], &[0]), [1, 1]);
    }
}
