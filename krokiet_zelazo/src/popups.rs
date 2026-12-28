//! Krokiet's popups: the menus of the Select and Sort buttons (a column of grey buttons above the button), the
//! confirmation dialog of Delete and Trash, and the context menu of a result row.

use krokiet_zelazo_widgets::menu::{self, context_item, item, menu};
use zelazo::{
    app::{Element, Task, ViewCx},
    ir::tokens::typography,
};

use crate::{
    Msg,
    selection::{self, SelectMode, SortMode},
};

const CUSTOM_LABEL: &str = "Custom Select/Unselect";
const MENU_PITCH: f32 = 30.0;
/// The room Slint's `Button` adds to its text, so the menu is as wide as its widest label.
const SELECT_PADDING: f32 = 24.0;
/// Where the centre of the menu sits, from the left edge of the Select button.
const SELECT_CENTRE: f32 = 42.0;
/// Where the centre of the Sort menu sits, from the left edge of the Sort button.
const SORT_CENTRE: f32 = 35.0;
const CONTEXT_WIDTH: f32 = 230.0;

/// Above the Select button, centred on it as in Krokiet.
pub fn select_menu(cx: &ViewCx, modes: &[SelectMode]) -> Element<Msg> {
    let width = widest_label(
        cx,
        modes
            .iter()
            .map(|mode| mode.label())
            .chain(std::iter::once(CUSTOM_LABEL)),
    );
    let mut items: Vec<Element<Msg>> = modes
        .iter()
        .enumerate()
        .map(|(index, mode)| item(format!("select-menu-{index}"), mode.label(), width, Msg::Select(*mode)))
        .collect();
    items.push(item(
        "select-menu-custom".to_owned(),
        CUSTOM_LABEL,
        width,
        Msg::Custom(crate::custom_select::CustomMsg::Open),
    ));
    let height = items.len() as f32 * MENU_PITCH - 2.0;
    menu(
        "select-menu",
        (SELECT_CENTRE - width / 2.0, -height - 6.0),
        width,
        2.0,
        items,
        Msg::ClosePopup,
    )
}

fn widest_label(cx: &ViewCx, labels: impl Iterator<Item = &'static str>) -> f32 {
    labels
        .filter_map(|label| cx.caret_offsets(label, typography::BODY))
        .filter_map(|offsets| offsets.last().copied())
        .fold(0.0_f32, f32::max)
        + SELECT_PADDING
}

pub fn sort_menu(cx: &ViewCx) -> Element<Msg> {
    let width = widest_label(cx, SortMode::ALL.iter().map(|mode| mode.label()));
    let items = SortMode::ALL
        .iter()
        .enumerate()
        .map(|(index, mode)| item(format!("sort-menu-{index}"), mode.label(), width, Msg::Sort(*mode)))
        .collect::<Vec<_>>();
    let height = items.len() as f32 * MENU_PITCH - 2.0;
    menu(
        "sort-menu",
        (SORT_CENTRE - width / 2.0, -height - 6.0),
        width,
        2.0,
        items,
        Msg::ClosePopup,
    )
}

/// The groups of the row context menu, a little apart from each other.
const CONTEXT: [&[(&str, ContextAction)]; 6] = [
    &[
        ("Open Item", ContextAction::OpenItem),
        ("Open Parent Folder", ContextAction::OpenParent),
    ],
    &[
        ("Remove from Results", ContextAction::Remove),
        ("Remove All from Folder", ContextAction::RemoveFolder),
        (
            "Remove All from Folder (recursive)",
            ContextAction::RemoveFolderRecursive,
        ),
    ],
    &[
        ("Select All from Folder", ContextAction::SelectFolder),
        (
            "Select All from Folder (recursive)",
            ContextAction::SelectFolderRecursive,
        ),
    ],
    &[
        ("Exclude Parent Folder", ContextAction::ExcludeParent),
        ("Exclude Item", ContextAction::ExcludeItem),
    ],
    &[("Rename", ContextAction::Rename)],
    &[
        ("Copy File Name", ContextAction::CopyName),
        ("Copy Parent Folder", ContextAction::CopyFolder),
        ("Copy Full Path", ContextAction::CopyPath),
    ],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextAction {
    Remove,
    RemoveFolder,
    RemoveFolderRecursive,
    SelectFolder,
    SelectFolderRecursive,
    ExcludeParent,
    CopyName,
    CopyFolder,
    CopyPath,
    OpenItem,
    OpenParent,
    ExcludeItem,
    Rename,
}

/// File Search lists files without results to clean, so its menu only opens and copies, as Krokiet's.
const FILE_SEARCH_CONTEXT: [&[(&str, ContextAction)]; 2] = [
    &[
        ("Open file", ContextAction::OpenItem),
        ("Open parent folder", ContextAction::OpenParent),
    ],
    &[("Copy path", ContextAction::CopyPath)],
];

/// At the pointer, in the row's coordinates.
pub fn context_menu(tool: crate::data::Tool, row: usize, at: (f32, f32)) -> Element<Msg> {
    let shown: &[&[(&str, ContextAction)]] = if tool == crate::data::Tool::FileSearch {
        &FILE_SEARCH_CONTEXT
    } else {
        &CONTEXT
    };
    let groups = shown
        .iter()
        .enumerate()
        .map(|(group_index, group)| {
            group
                .iter()
                .enumerate()
                .map(|(index, (label, action))| {
                    context_item(
                        format!("context-{group_index}-{index}"),
                        label,
                        CONTEXT_WIDTH,
                        false,
                        Msg::Context(row, *action),
                    )
                })
                .collect()
        })
        .collect();
    menu::context_menu(
        "context-menu",
        "Row actions",
        at,
        CONTEXT_WIDTH,
        groups,
        Msg::ClosePopup,
    )
}

impl crate::Krokiet {
    /// What a context menu item does to row `index`.
    pub(crate) fn context(&mut self, index: usize, action: ContextAction) -> Task<Msg> {
        let tool = self.tool;
        let Some(row) = self.rows().get(index).cloned() else {
            return Task::none();
        };
        let folder = selection::value(&row, selection::column(tool, crate::data::Column::Path)).into_owned();
        let path_column = selection::column(tool, crate::data::Column::Path);
        let path_of = |other: &crate::data::Row| selection::value(other, path_column).into_owned();
        let grouped = tool.has_groups();
        if row.header
            && !matches!(
                action,
                ContextAction::CopyName | ContextAction::CopyFolder | ContextAction::CopyPath
            )
        {
            return Task::none();
        }
        match action {
            ContextAction::Remove => {
                if let Some(rows) = self.rows_mut() {
                    selection::remove(rows, |other| *other == row, grouped);
                }
            }
            ContextAction::RemoveFolder | ContextAction::RemoveFolderRecursive => {
                let recursive = action == ContextAction::RemoveFolderRecursive;
                if let Some(rows) = self.rows_mut() {
                    selection::remove_in_folder(rows, path_of, &folder, recursive, grouped);
                }
            }
            ContextAction::SelectFolder | ContextAction::SelectFolderRecursive => {
                let recursive = action == ContextAction::SelectFolderRecursive;
                if let Some(rows) = self.rows_mut() {
                    selection::select_in_folder(rows, path_of, &folder, recursive, grouped);
                }
            }
            ContextAction::ExcludeParent => {
                self.exclude(&folder);
                if let Some(rows) = self.rows_mut() {
                    selection::remove_in_folder(rows, path_of, &folder, false, grouped);
                }
            }
            ContextAction::CopyName => {
                return Task::copy_to_clipboard(selection::value(
                    &row,
                    selection::column(tool, crate::data::Column::FileName),
                ));
            }
            ContextAction::CopyFolder => return Task::copy_to_clipboard(folder),
            ContextAction::CopyPath => return Task::copy_to_clipboard(selection::full_path(tool, &row)),
            ContextAction::OpenItem => self.open_path(&selection::full_path(tool, &row)),
            ContextAction::OpenParent => self.open_path(&folder),
            ContextAction::ExcludeItem => {
                self.exclude(&selection::full_path(tool, &row));
                if let Some(rows) = self.rows_mut() {
                    selection::remove(rows, |other| *other == row, grouped);
                }
            }
            ContextAction::Rename => self.start_rename(index),
        }
        Task::none()
    }

    fn exclude(&mut self, path: &str) {
        if self.excluded.iter().all(|entry| entry.path != path) {
            self.excluded.push(crate::PathEntry::new(path));
            self.excluded.sort_by(|a, b| a.path.cmp(&b.path));
        }
    }
}
