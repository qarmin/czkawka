//! The context menu's Rename: one row gets any new name, the row stays in its group (Krokiet's single file rename).

use czkawka_core::common::path_utils::{text_for_display, text_to_path};
use krokiet_zelazo_widgets::{
    controls::{accent_button, button_in, focus_line, style, text},
    tokens,
};
use zelazo::{
    app::{Element, Task, ViewCx},
    ir::{Dimension, Edges, FlexDirection, LayoutStyle, Overflow, Size},
    widgets::{ElementExt, FieldLook, text_area},
};

use crate::{
    Krokiet, Msg, Popup,
    confirm::{DIALOG_BORDER_WIDTH, frame_sized},
    data::{Column, Row, Values},
    selection,
};

const SIZE: (f32, Option<f32>) = (500.0, Some(185.0));
const INPUT_HEIGHT: f32 = 32.0;
const INPUT_PADDING: f32 = 6.0;
const INPUT_KEY: &str = "rename-file";

/// Why the draft cannot be applied, shown under the input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Empty,
    Invalid,
    Unchanged,
    Exists,
}

impl Problem {
    fn warning(self) -> &'static str {
        match self {
            Self::Empty | Self::Invalid => "New name must not be empty or contain path separators.",
            Self::Unchanged => "New name is the same as the current one.",
            Self::Exists => "A file with that name already exists in this folder.",
        }
    }
}

pub fn problem(folder: &str, old_name: &str, draft: &str) -> Option<Problem> {
    let name = draft.trim();
    if name.is_empty() {
        Some(Problem::Empty)
    } else if name.contains(['/', '\\', '\u{FFFD}']) {
        Some(Problem::Invalid)
    } else if name == text_for_display(old_name) {
        Some(Problem::Unchanged)
    } else if text_to_path(folder).join(name).exists() {
        Some(Problem::Exists)
    } else {
        None
    }
}

pub fn view(app: &Krokiet, cx: &ViewCx, row: usize) -> Element<Msg> {
    let tool = app.tool;
    let current = app.rows().get(row).cloned().unwrap_or_else(Row::header);
    let folder = selection::value(&current, selection::column(tool, Column::Path)).into_owned();
    let old_name = selection::value(&current, selection::column(tool, Column::FileName)).into_owned();
    let found = problem(&folder, &old_name, &app.manual_draft);
    let input = text_area(cx, INPUT_KEY, "New name", app.manual_draft.clone())
        .look(FieldLook {
            style: style(Some(tokens::TEXT_EDIT), None, None),
            padding: Edges::all(INPUT_PADDING),
            height: INPUT_HEIGHT,
            ..FieldLook::default()
        })
        .build()
        .on_input(Msg::ManualDraft)
        .layout(LayoutStyle {
            size: Size {
                width: Dimension::Px(SIZE.0 - 2.0 * DIALOG_BORDER_WIDTH - 20.0),
                height: Dimension::Px(INPUT_HEIGHT),
            },
            overflow_y: Overflow::ScrollHidden,
            padding: Edges::all(INPUT_PADDING),
            direction: FlexDirection::Column,
            ..LayoutStyle::default()
        });
    let mut lines = vec![focus_line(cx, INPUT_KEY, false, input)];
    if let Some(found) = found {
        lines.push(text(
            "rename-file-warning",
            found.warning(),
            tokens::SMALL,
            tokens::ERROR_TEXT,
        ));
    }
    let ok = if found.is_some() {
        button_in("dialog-ok", None, "OK", (false, true), Msg::Confirm)
    } else {
        accent_button("dialog-ok", "OK", Msg::Confirm)
    };
    frame_sized("Rename file", SIZE, lines, Some(ok))
}

impl Krokiet {
    pub(crate) fn start_rename(&mut self, index: usize) {
        let tool = self.tool;
        let Some(row) = self.rows().get(index) else {
            return;
        };
        if row.header || !matches!(row.values, Values::Text(_)) {
            self.messages.push("Rename: this row cannot be renamed".to_owned());
            return;
        }
        let old_name = selection::value(row, selection::column(tool, Column::FileName));
        self.manual_draft = text_for_display(&old_name).into_owned();
        self.popup = Some(Popup::RenameFile(index));
    }

    pub(crate) fn finish_rename(&mut self, index: usize) -> Task<Msg> {
        let tool = self.tool;
        let draft = std::mem::take(&mut self.manual_draft);
        let new_name = draft.trim().to_owned();
        let Some(row) = self.rows().get(index).cloned() else {
            return Task::none();
        };
        let folder = selection::value(&row, selection::column(tool, Column::Path)).into_owned();
        let old_name = selection::value(&row, selection::column(tool, Column::FileName)).into_owned();
        if let Some(found) = problem(&folder, &old_name, &new_name) {
            self.messages.push(found.warning().to_owned());
            return Task::none();
        }
        let (old_path, new_path) = (
            text_to_path(&folder).join(text_to_path(&old_name)),
            text_to_path(&folder).join(&new_name),
        );
        if let Err(error) = std::fs::rename(&old_path, &new_path) {
            self.messages.push(crate::backend::files::rename_failed(
                &old_path.to_string_lossy(),
                &new_path,
                &error,
            ));
            return Task::none();
        }
        if let Some(column) = selection::column(tool, Column::FileName)
            && let Some(Row {
                values: Values::Text(values),
                ..
            }) = self.rows_mut().and_then(|rows| rows.get_mut(index))
            && let Some(cell) = values.get_mut(column)
        {
            cell.clone_from(&new_name);
        }
        self.summary = format!("Renamed {} to {new_name}", text_for_display(&old_name));
        Task::none()
    }
}
