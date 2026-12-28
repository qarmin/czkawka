//! The item picked in the Disk Usage chart: the line under the chart, the path to open and the zoom of the wheel.

use std::path::{Path, PathBuf};

use czkawka_core::common::path_utils::text_to_path;

use crate::{
    disk_tree::{Category, Node, format_size},
    disk_usage::DiskState,
};

const KIND_FOLDER: &str = "Folder";
const KIND_FILE: &str = "File";

impl Category {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Folder => "Folders",
            Self::Audio => "Audio",
            Self::Video => "Video",
            Self::Image => "Images",
            Self::Archive => "Archives",
            Self::Document => "Documents",
            Self::Code => "Code and data",
            Self::DiskImage => "Disk images",
            Self::Binary => "Programs and libraries",
            Self::Other | Self::Faded => "Other",
        }
    }
}

/// What the line under the chart says about the picked item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionInfo {
    pub path: PathBuf,
    pub meta: String,
}

impl SelectionInfo {
    pub fn line(&self) -> String {
        format!("{}  -  {}", self.path.display(), self.meta)
    }
}

pub(crate) fn share(size: u64, total: u64) -> String {
    let percent = if total == 0 {
        0.0
    } else {
        size as f64 * 100.0 / total as f64
    };
    if percent > 0.0 && percent < 0.1 {
        "<0.1%".to_owned()
    } else {
        format!("{percent:.1}%")
    }
}

pub(crate) fn exact<'a>(root: &'a Node, path: &[String]) -> Option<&'a Node> {
    path.iter().try_fold(root, |node, name| {
        node.children.iter().find(|child| &child.name == name)
    })
}

impl DiskState {
    /// Picks the item at `path` (from the scanned root); what is not in the tree (the block of small entries) is ignored.
    pub fn select(&mut self, path: Vec<String>) {
        if self.tree.as_ref().and_then(|tree| exact(tree, &path)).is_some() {
            self.selected = Some(path);
        }
    }

    pub fn selected_node(&self) -> Option<&Node> {
        let path = self.selected.as_ref()?;
        self.tree.as_ref().and_then(|tree| exact(tree, path))
    }

    /// The place on the disk of the item at `path`: the scanned root's name is the path it was given.
    pub fn disk_path(&self, path: &[String]) -> Option<PathBuf> {
        let tree = self.tree.as_ref()?;
        exact(tree, path)?;
        let mut full = text_to_path(&tree.name).into_owned();
        full.extend(path.iter().map(|name| text_to_path(name)));
        Some(full)
    }

    pub fn selection_info(&self) -> Option<SelectionInfo> {
        let node = self.selected_node()?;
        let path = self.disk_path(self.selected.as_deref()?)?;
        let total = self.tree.as_ref().map_or(0, |tree| tree.size);
        let kind = if node.is_folder() {
            KIND_FOLDER.to_owned()
        } else {
            format!("{KIND_FILE} - {}", node.category.label())
        };
        Some(SelectionInfo {
            path,
            meta: format!("{kind} - {} ({})", format_size(node.size), share(node.size, total)),
        })
    }

    /// One folder deeper along the path of `target` (the picked item, as Krokiet's wheel does); stays when the item is not below the folder shown or is a file there.
    pub fn zoom_towards(&mut self, target: Option<&[String]>) {
        let Some(selected) = target else {
            return;
        };
        if selected.len() <= self.zoom.len() || !selected.starts_with(&self.zoom) {
            return;
        }
        let Some(next) = selected.get(..=self.zoom.len()).map(<[String]>::to_vec) else {
            return;
        };
        if self
            .tree
            .as_ref()
            .and_then(|tree| exact(tree, &next))
            .is_some_and(Node::is_folder)
        {
            self.zoom = next;
        }
    }

    /// What the toolbar says of the folder shown: its whole path, as Krokiet does.
    pub fn zoom_text(&self) -> String {
        self.disk_path(&self.zoom)
            .filter(|path| !path.as_os_str().is_empty())
            .map_or_else(
                || krokiet_zelazo_widgets::i18n::tr(crate::disk_usage::WHOLE_SCAN).into_owned(),
                |path| path.display().to_string(),
            )
    }

    pub fn parent_disk_path(&self, path: &[String]) -> Option<PathBuf> {
        self.disk_path(path)?.parent().map(Path::to_path_buf)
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
    fn picking_a_file_gives_its_path_kind_and_share() {
        let mut state = state();
        let folder = state.tree.as_ref().unwrap().children[0].clone();
        state.select(vec![folder.name.clone()]);
        let info = state.selection_info().unwrap();
        assert!(info.path.ends_with(&folder.name));
        assert!(info.meta.starts_with("Folder - "));
        assert!(info.meta.ends_with("%)"));
    }

    #[test]
    fn something_that_is_not_in_the_tree_is_not_picked() {
        let mut state = state();
        state.select(vec!["Small entries".to_owned()]);
        assert!(state.selected.is_none());
    }

    #[test]
    fn the_wheel_goes_one_folder_deeper_towards_the_pick() {
        let mut state = state();
        state.select(vec!["Documents".to_owned(), "old".to_owned()]);
        state.zoom_towards(state.selected.clone().as_deref());
        assert_eq!(state.zoom, ["Documents"]);
        state.zoom_towards(state.selected.clone().as_deref());
        assert_eq!(state.zoom, ["Documents", "old"]);
        state.zoom_towards(state.selected.clone().as_deref());
        assert_eq!(state.zoom, ["Documents", "old"]);
    }

    #[test]
    fn the_folder_shown_is_named_by_its_whole_path_but_titled_by_its_last_part() {
        let mut state = DiskState {
            tree: Some(crate::disk_tree::Node::folder(
                "/home/user/data",
                vec![crate::disk_tree::Node::folder("bottles", Vec::new())],
            )),
            ..DiskState::default()
        };
        assert_eq!(state.zoom_text(), "/home/user/data");
        state.zoom = vec!["bottles".to_owned()];
        assert_eq!(state.zoom_text(), "/home/user/data/bottles");
        assert_eq!(state.item_info(&[]).unwrap().title, "data");
        assert_eq!(state.item_info(&[]).unwrap().path, "/home/user/data");
    }
}
