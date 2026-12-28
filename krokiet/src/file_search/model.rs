use std::{
    cell::RefCell,
    sync::{Arc, RwLock},
};

use chrono::{DateTime, Local};
use czkawka_core::{
    common::text_for_display,
    tools::{disk_usage::category::FileCategory, file_search::entry::EntryTable},
};
use humansize::{BINARY, format_size};
use slint::{Model, ModelNotify, ModelTracker, SharedString};

use crate::{
    FileSearchRow,
    disk_usage::category_name,
    file_search::focus::{Focus, Repaint},
};

pub(super) type SharedTable = Arc<RwLock<EntryTable>>;

const MODIFIED_FORMAT: &str = "%Y-%m-%d %H:%M";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ClickMode {
    Replace,
    Toggle,
    Range,
}

#[derive(Default)]
struct ModelData {
    table: Option<SharedTable>,
    /// Entries shown, in display order.
    indices: Vec<u32>,
    /// Checkbox of every entry of the table, also of the entries the filter hides.
    checked: Vec<bool>,
    /// Number and size of the checked entries that are shown, kept up to date by every change instead of being counted on demand.
    checked_count: usize,
    checked_bytes: u64,
    focus: Focus,
    category_names: Vec<SharedString>,
}

/// Rows are built only when the list asks for them, so a scan of millions of entries costs no per-row memory.
/// Every action touches only the rows that changed, never the whole table (see the Performance section of `krokiet/docs/ARCHITECTURE.md`).
#[derive(Default)]
pub(super) struct FileSearchModel {
    data: RefCell<ModelData>,
    notify: ModelNotify,
}

pub(super) struct SelectionSummary {
    pub count: usize,
    pub bytes: u64,
}

impl FileSearchModel {
    pub(super) fn set_table(&self, table: SharedTable) {
        {
            let mut data = self.data.borrow_mut();
            data.checked = vec![false; table.read().expect("Table lock poisoned").len()];
            data.indices = Vec::new();
            data.checked_count = 0;
            data.checked_bytes = 0;
            data.focus.reset(0);
            data.table = Some(table);
            data.category_names = FileCategory::ALL
                .iter()
                .map(|category| category_name(*category).into())
                .collect();
        }
        self.notify.reset();
    }

    pub(super) fn table(&self) -> Option<SharedTable> {
        self.data.borrow().table.clone()
    }

    pub(super) fn set_indices(&self, indices: Vec<u32>) {
        {
            let mut data = self.data.borrow_mut();
            data.focus.reset(indices.len());
            data.indices = indices;
            data.recount_checked();
        }
        self.notify.reset();
    }

    pub(super) fn entry_at(&self, row: usize) -> Option<u32> {
        self.data.borrow().indices.get(row).copied()
    }

    pub(super) fn visible_checked(&self) -> Vec<u32> {
        let data = self.data.borrow();
        data.indices
            .iter()
            .copied()
            .filter(|&index| data.is_checked(index))
            .collect()
    }

    pub(super) fn summary(&self) -> SelectionSummary {
        let data = self.data.borrow();
        SelectionSummary {
            count: data.checked_count,
            bytes: data.checked_bytes,
        }
    }

    /// Click on a row: highlights it, with Shift the range from the anchor, with Ctrl adds it to the highlight.
    pub(super) fn click(&self, row: usize, mode: ClickMode) {
        let repaint = {
            let mut data = self.data.borrow_mut();
            match mode {
                ClickMode::Replace => data.focus.replace_with_row(row),
                ClickMode::Toggle => data.focus.toggle_row(row),
                ClickMode::Range => data.focus.replace_with_range(row),
            }
        };
        self.repaint(repaint);
    }

    pub(super) fn focus_all(&self) {
        let repaint = self.data.borrow_mut().focus.focus_all();
        self.repaint(repaint);
    }

    /// Checkbox of one row.
    pub(super) fn toggle_checked(&self, row: usize) {
        let changed = {
            let mut data = self.data.borrow_mut();
            let Some(&entry) = data.indices.get(row) else {
                return;
            };
            data.toggle_entry(entry);
            Repaint::Rows(vec![row])
        };
        self.repaint(changed);
    }

    /// Space: flips the checkbox of every highlighted row.
    pub(super) fn toggle_checked_on_focused(&self) {
        let repaint = {
            let mut data = self.data.borrow_mut();
            if let Some(rows) = data.focus.listed_rows().map(<[usize]>::to_vec) {
                for &row in &rows {
                    if let Some(&entry) = data.indices.get(row) {
                        data.toggle_entry(entry);
                    }
                }
                Repaint::Rows(rows)
            } else {
                for row in 0..data.indices.len() {
                    if data.focus.is_focused(row) {
                        let entry = data.indices[row];
                        data.toggle_entry(entry);
                    }
                }
                Repaint::Everything
            }
        };
        self.repaint(repaint);
    }

    pub(super) fn check_all(&self) {
        self.change_all_checked(|data| {
            for position in 0..data.indices.len() {
                let entry = data.indices[position];
                data.set_checked(entry, true);
            }
        });
    }

    pub(super) fn uncheck_all(&self) {
        self.change_all_checked(|data| {
            for position in 0..data.indices.len() {
                let entry = data.indices[position];
                data.set_checked(entry, false);
            }
        });
    }

    pub(super) fn invert_checked(&self) {
        self.change_all_checked(|data| {
            for position in 0..data.indices.len() {
                let entry = data.indices[position];
                let state = !data.is_checked(entry);
                data.set_checked(entry, state);
            }
        });
    }

    /// Whole-list changes repaint once instead of notifying every row.
    fn change_all_checked(&self, change: impl FnOnce(&mut ModelData)) {
        {
            let mut data = self.data.borrow_mut();
            change(&mut data);
            data.recount_checked();
        }
        self.notify.reset();
    }

    /// Notifying re-reads the rows, so the data must not be borrowed meanwhile.
    fn repaint(&self, repaint: Repaint) {
        match repaint {
            Repaint::Rows(rows) => {
                for row in rows {
                    self.notify.row_changed(row);
                }
            }
            Repaint::Everything => self.notify.reset(),
        }
    }

    fn build_row(data: &ModelData, row: usize) -> Option<FileSearchRow> {
        let index = *data.indices.get(row)?;
        let table = data.table.as_ref()?.read().expect("Table lock poisoned");
        let entry = table.get(index)?;
        let category_text = data
            .category_names
            .get(entry.category as usize)
            .cloned()
            .unwrap_or_default();
        Some(FileSearchRow {
            name: text_for_display(&entry.name).as_ref().into(),
            path: text_for_display(&table.parent_path(index).to_string_lossy())
                .as_ref()
                .into(),
            size_text: format_size(entry.size, BINARY).into(),
            modified_text: modified_text(entry.modified).into(),
            category_text,
            category: entry.category as i32,
            is_directory: entry.is_directory(),
            focused: data.focus.is_focused(row),
            checked: data.is_checked(index),
        })
    }
}

impl ModelData {
    fn is_checked(&self, entry: u32) -> bool {
        self.checked.get(entry as usize).copied().unwrap_or(false)
    }

    fn entry_size(&self, entry: u32) -> u64 {
        self.table
            .as_ref()
            .and_then(|table| table.read().expect("Table lock poisoned").get(entry).map(|e| e.size))
            .unwrap_or(0)
    }

    /// Only for entries that are shown, so the counters of the shown entries stay exact.
    fn toggle_entry(&mut self, entry: u32) {
        let state = !self.is_checked(entry);
        self.set_checked(entry, state);
        let size = self.entry_size(entry);
        if state {
            self.checked_count += 1;
            self.checked_bytes += size;
        } else {
            self.checked_count = self.checked_count.saturating_sub(1);
            self.checked_bytes = self.checked_bytes.saturating_sub(size);
        }
    }

    fn set_checked(&mut self, entry: u32, state: bool) {
        if let Some(flag) = self.checked.get_mut(entry as usize) {
            *flag = state;
        }
    }

    fn recount_checked(&mut self) {
        let Some(table) = &self.table else {
            return;
        };
        let table = table.read().expect("Table lock poisoned");
        let (mut count, mut bytes) = (0, 0);
        for &index in &self.indices {
            if self.checked.get(index as usize).copied().unwrap_or(false) {
                count += 1;
                bytes += table.get(index).map_or(0, |entry| entry.size);
            }
        }
        drop(table);
        self.checked_count = count;
        self.checked_bytes = bytes;
    }
}

fn modified_text(seconds: u64) -> String {
    if seconds == 0 {
        return String::new();
    }
    DateTime::from_timestamp(seconds as i64, 0).map_or_else(String::new, |time| {
        time.with_timezone(&Local).format(MODIFIED_FORMAT).to_string()
    })
}

impl Model for FileSearchModel {
    type Data = FileSearchRow;

    fn row_count(&self) -> usize {
        self.data.borrow().indices.len()
    }

    fn row_data(&self, row: usize) -> Option<Self::Data> {
        Self::build_row(&self.data.borrow(), row)
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.notify
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, RwLock};

    use czkawka_core::tools::{
        disk_usage::category::FileCategory,
        file_search::entry::{Entry, EntryKind, EntryTable, NO_PARENT},
    };
    use slint::Model;

    use super::{ClickMode, FileSearchModel};

    fn model_with_files(count: u32) -> FileSearchModel {
        let entries = (0..count)
            .map(|index| Entry {
                name: format!("file_{index}.txt").into(),
                parent: NO_PARENT,
                kind: EntryKind::File,
                category: FileCategory::Document,
                size: u64::from(index + 1),
                modified: 0,
                removed: false,
                repeated_hardlink: false,
            })
            .collect();
        let model = FileSearchModel::default();
        model.set_table(Arc::new(RwLock::new(EntryTable::new(entries))));
        model.set_indices((0..count).collect());
        model
    }

    fn focused_rows(model: &FileSearchModel) -> Vec<usize> {
        (0..model.row_count())
            .filter(|&row| model.row_data(row).unwrap().focused)
            .collect()
    }

    fn checked_rows(model: &FileSearchModel) -> Vec<usize> {
        (0..model.row_count())
            .filter(|&row| model.row_data(row).unwrap().checked)
            .collect()
    }

    #[test]
    fn rows_are_built_from_the_table_and_the_filtered_indices() {
        let model = model_with_files(5);
        model.set_indices(vec![3, 1]);

        assert_eq!(model.row_count(), 2);
        assert_eq!(model.row_data(0).unwrap().name, "file_3.txt");
        assert_eq!(model.row_data(1).unwrap().name, "file_1.txt");
        assert!(model.row_data(2).is_none());
    }

    #[test]
    fn highlight_and_checkboxes_are_independent() {
        let model = model_with_files(6);

        model.click(1, ClickMode::Replace);
        model.click(3, ClickMode::Range);
        assert_eq!(focused_rows(&model), [1, 2, 3]);
        assert!(checked_rows(&model).is_empty());

        model.toggle_checked(5);
        assert_eq!(checked_rows(&model), [5]);
        assert_eq!(focused_rows(&model), [1, 2, 3]);

        model.toggle_checked_on_focused();
        assert_eq!(checked_rows(&model), [1, 2, 3, 5]);
        model.click(0, ClickMode::Replace);
        assert_eq!(focused_rows(&model), [0]);
        assert_eq!(checked_rows(&model), [1, 2, 3, 5]);
    }

    #[test]
    fn counters_follow_every_change_of_the_checkboxes() {
        let model = model_with_files(4);

        model.toggle_checked(0);
        model.toggle_checked(3);
        let summary = model.summary();
        assert_eq!((summary.count, summary.bytes), (2, 1 + 4));
        model.toggle_checked(0);
        let summary = model.summary();
        assert_eq!((summary.count, summary.bytes), (1, 4));
        model.check_all();
        let summary = model.summary();
        assert_eq!((summary.count, summary.bytes), (4, 1 + 2 + 3 + 4));
        model.invert_checked();
        assert_eq!(model.summary().count, 0);
        model.check_all();
        model.uncheck_all();
        assert_eq!(model.summary().count, 0);
    }

    #[test]
    fn checked_entries_outside_the_filter_are_not_counted_or_deleted() {
        let model = model_with_files(4);

        model.check_all();
        model.set_indices(vec![2, 3]);

        assert_eq!(model.visible_checked(), [2, 3]);
        let summary = model.summary();
        assert_eq!((summary.count, summary.bytes), (2, 3 + 4));
    }

    #[test]
    fn uncheck_all_keeps_the_checkboxes_of_hidden_entries() {
        let model = model_with_files(4);

        model.check_all();
        model.set_indices(vec![2, 3]);
        model.uncheck_all();
        assert_eq!(model.summary().count, 0);

        model.set_indices(vec![0, 1, 2, 3]);
        assert_eq!(checked_rows(&model), [0, 1]);
    }
}
