//! The right click menu of a Disk Usage item: open it, open its parent, copy its path, move it to the trash.

use czkawka_core::common::path_utils::path_to_text;
use krokiet_zelazo_widgets::menu::{self, item};
use zelazo::app::{Element, Task};

use crate::{Msg, disk_select::exact, disk_tree::Node, disk_usage::DiskState};

const MENU_WIDTH: f32 = 200.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiskAction {
    OpenItem,
    OpenParent,
    CopyPath,
    Trash,
}

const OPEN_FILE: &str = "Open file";
const OPEN_FOLDER: &str = "Open folder";

const ACTIONS: [(&str, DiskAction); 4] = [
    (OPEN_FILE, DiskAction::OpenItem),
    ("Open parent folder", DiskAction::OpenParent),
    ("Copy path", DiskAction::CopyPath),
    ("Move to trash", DiskAction::Trash),
];

/// Where the menu is open: the item's names from the scanned root and the pointer, in the chart's coordinates or, for
/// a right click on a row of the tree list, in the coordinates of that row.
#[derive(Clone, Debug, PartialEq)]
pub struct DiskMenu {
    pub path: Vec<String>,
    pub x: f32,
    pub y: f32,
    pub in_row: bool,
}

/// `folder`: the item is a folder, so the first entry opens a folder, as Krokiet words it.
pub fn view(menu_at: &DiskMenu, folder: bool) -> Element<Msg> {
    let items = ACTIONS
        .iter()
        .enumerate()
        .map(|(index, (label, action))| {
            let label = if folder && *action == DiskAction::OpenItem {
                OPEN_FOLDER
            } else {
                label
            };
            item(
                format!("disk-menu-{index}"),
                label,
                MENU_WIDTH,
                Msg::DiskMenuAction(*action),
            )
        })
        .collect();
    menu::context_menu(
        "disk-menu",
        "Item actions",
        (menu_at.x, menu_at.y),
        MENU_WIDTH,
        vec![items],
        Msg::DiskMenuClose,
    )
}

impl Node {
    /// Takes the item at `path` out of the tree and its size out of every folder above it.
    fn remove_at(&mut self, path: &[String]) -> Option<u64> {
        let (name, rest) = path.split_first()?;
        let index = self.children.iter().position(|child| &child.name == name)?;
        let removed = if rest.is_empty() {
            self.children.remove(index).size
        } else {
            self.children.get_mut(index)?.remove_at(rest)?
        };
        self.size = self.size.saturating_sub(removed);
        self.forget_totals();
        Some(removed)
    }
}

impl DiskState {
    pub fn open_menu(&mut self, path: Vec<String>, x: f32, y: f32) {
        self.open_menu_at(path, x, y, false);
    }

    pub fn open_menu_at(&mut self, path: Vec<String>, x: f32, y: f32, in_row: bool) {
        self.select(path.clone());
        if self.selected.as_ref() == Some(&path) {
            self.menu = Some(DiskMenu { path, x, y, in_row });
        }
    }

    fn remove_item(&mut self, path: &[String]) {
        let Some(tree) = self.tree.as_mut() else {
            return;
        };
        tree.remove_at(path);
        if self
            .selected
            .as_deref()
            .is_some_and(|selected| selected.starts_with(path))
        {
            self.selected = None;
        }
        while self.shown_is_missing() {
            self.zoom.pop();
        }
    }

    fn shown_is_missing(&self) -> bool {
        !self.zoom.is_empty() && self.tree.as_ref().is_none_or(|tree| exact(tree, &self.zoom).is_none())
    }
}

impl crate::Krokiet {
    pub(crate) fn disk_menu_action(&mut self, action: DiskAction) -> Task<Msg> {
        let Some(menu_at) = self.disk.menu.take() else {
            return Task::none();
        };
        let path = menu_at.path;
        let Some(full) = self.disk.disk_path(&path) else {
            return Task::none();
        };
        match action {
            DiskAction::OpenItem => self.open_path(&path_to_text(&full)),
            DiskAction::OpenParent => {
                if let Some(parent) = self.disk.parent_disk_path(&path) {
                    self.open_path(&path_to_text(&parent));
                }
            }
            DiskAction::CopyPath => return Task::copy_to_clipboard(full.to_string_lossy().into_owned()),
            DiskAction::Trash => self.disk_trash(&path, &full),
        }
        Task::none()
    }

    fn disk_trash(&mut self, path: &[String], full: &std::path::Path) {
        if self.source == crate::DataSource::Mock {
            self.messages.push(format!(
                "Move {} to the trash: not available in the mock",
                full.display()
            ));
            return;
        }
        match czkawka_core::common::fs_ops::trash_delete(full) {
            Ok(()) => self.disk.remove_item(path),
            Err(error) => self
                .messages
                .push(format!("Failed to move \"{}\" to the trash: {error}", full.display())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk_tree;

    fn state() -> DiskState {
        DiskState {
            tree: Some(disk_tree::sample()),
            ..DiskState::default()
        }
    }

    #[test]
    fn removing_an_item_takes_its_size_out_of_every_folder_above() {
        let mut state = state();
        let path = vec!["Documents".to_owned(), "old".to_owned()];
        let (total, documents, old) = {
            let tree = state.tree.as_ref().unwrap();
            (tree.size, tree.descend(&path[..1]).size, tree.descend(&path).size)
        };
        state.select(path.clone());
        state.remove_item(&path);
        let tree = state.tree.as_ref().unwrap();
        assert_eq!(tree.size, total - old);
        assert_eq!(tree.descend(&path[..1]).size, documents - old);
        assert!(state.selected.is_none());
        assert!(
            tree.descend(&path[..1])
                .children
                .iter()
                .all(|child| child.name != "old")
        );
    }

    #[test]
    fn removing_the_folder_shown_zooms_out() {
        let mut state = state();
        let path = vec!["Documents".to_owned(), "old".to_owned()];
        state.zoom = path.clone();
        state.remove_item(&path);
        assert_eq!(state.zoom, ["Documents"]);
    }

    #[test]
    fn the_menu_opens_only_on_an_item_of_the_tree() {
        let mut state = state();
        state.open_menu(vec!["nothing".to_owned()], 1.0, 2.0);
        assert!(state.menu.is_none());
        state.open_menu(vec!["Documents".to_owned()], 1.0, 2.0);
        assert_eq!(state.menu.as_ref().map(|menu| (menu.x, menu.y)), Some((1.0, 2.0)));
        assert!(state.selected.is_some());
    }
}
