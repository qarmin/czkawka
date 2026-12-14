use std::{
    cell::RefCell,
    sync::{Arc, RwLock},
};

use czkawka_core::tools::{disk_usage::category::FileCategory, file_search::entry::EntryTable};
use slint::{Color, Model, ModelNotify, ModelTracker};

use crate::{FileSearchRow, scan_runner::fmt_size};

pub(super) type SharedTable = Arc<RwLock<EntryTable>>;

#[derive(Default)]
struct ModelData {
    table: Option<SharedTable>,
    /// Entries shown, in display order.
    indices: Vec<u32>,
    /// One flag per entry of the table, also for the entries the filter hides.
    selected: Vec<bool>,
}

/// Rows are built only when the list asks for them, so a scan of millions of entries costs no per-row memory.
#[derive(Default)]
pub(super) struct FileSearchModel {
    data: RefCell<ModelData>,
    notify: ModelNotify,
}

pub(super) struct SelectionSummary {
    pub count: usize,
    pub bytes: u64,
}

pub(super) fn category_color(category: FileCategory) -> Color {
    let [red, green, blue] = category.color();
    Color::from_rgb_u8(red, green, blue)
}

impl FileSearchModel {
    pub(super) fn set_table(&self, table: SharedTable) {
        {
            let mut data = self.data.borrow_mut();
            data.selected = vec![false; table.read().expect("Table lock poisoned").len()];
            data.indices = Vec::new();
            data.table = Some(table);
        }
        self.notify.reset();
    }

    pub(super) fn clear(&self) {
        *self.data.borrow_mut() = ModelData::default();
        self.notify.reset();
    }

    pub(super) fn table(&self) -> Option<SharedTable> {
        self.data.borrow().table.clone()
    }

    pub(super) fn set_indices(&self, indices: Vec<u32>) {
        self.data.borrow_mut().indices = indices;
        self.notify.reset();
    }

    pub(super) fn entry_at(&self, row: usize) -> Option<u32> {
        self.data.borrow().indices.get(row).copied()
    }

    pub(super) fn visible_selected(&self) -> Vec<u32> {
        let data = self.data.borrow();
        data.indices
            .iter()
            .copied()
            .filter(|&index| is_selected(&data, index))
            .collect()
    }

    pub(super) fn summary(&self) -> SelectionSummary {
        let data = self.data.borrow();
        let Some(table) = &data.table else {
            return SelectionSummary { count: 0, bytes: 0 };
        };
        let table = table.read().expect("Table lock poisoned");
        let selected = data.indices.iter().copied().filter(|&index| is_selected(&data, index));
        selected.fold(SelectionSummary { count: 0, bytes: 0 }, |summary, index| {
            SelectionSummary {
                count: summary.count + 1,
                bytes: summary.bytes + table.get(index).map_or(0, |entry| entry.size),
            }
        })
    }

    pub(super) fn toggle(&self, row: usize) {
        self.change_selection(|data| {
            if let Some(&index) = data.indices.get(row) {
                let state = !is_selected(data, index);
                set_selected(data, index, state);
            }
        });
    }

    pub(super) fn select_all(&self) {
        self.change_selection(|data| {
            let indices = std::mem::take(&mut data.indices);
            for &index in &indices {
                set_selected(data, index, true);
            }
            data.indices = indices;
        });
    }

    pub(super) fn unselect_all(&self) {
        self.change_selection(|data| data.selected.fill(false));
    }

    fn change_selection(&self, change: impl FnOnce(&mut ModelData)) {
        let changed_rows = {
            let mut data = self.data.borrow_mut();
            let before = data.selected.clone();
            change(&mut data);
            data.indices
                .iter()
                .enumerate()
                .filter(|&(_, &index)| before.get(index as usize) != data.selected.get(index as usize))
                .map(|(row, _)| row)
                .collect::<Vec<_>>()
        };
        // Notifying re-reads the rows, so the data must not be borrowed meanwhile
        for row in changed_rows {
            self.notify.row_changed(row);
        }
    }

    fn build_row(data: &ModelData, row: usize) -> Option<FileSearchRow> {
        let index = *data.indices.get(row)?;
        let table = data.table.as_ref()?.read().expect("Table lock poisoned");
        let entry = table.get(index)?;
        Some(FileSearchRow {
            name: entry.name.as_ref().into(),
            path: table.parent_path(index).to_string_lossy().as_ref().into(),
            size_text: fmt_size(entry.size).into(),
            color: category_color(entry.category),
            category: entry.category as i32,
            is_directory: entry.is_directory(),
            selected: is_selected(data, index),
        })
    }
}

fn is_selected(data: &ModelData, index: u32) -> bool {
    data.selected.get(index as usize).copied().unwrap_or(false)
}

fn set_selected(data: &mut ModelData, index: u32, state: bool) {
    if let Some(flag) = data.selected.get_mut(index as usize) {
        *flag = state;
    }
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

    use super::FileSearchModel;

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
            })
            .collect();
        let model = FileSearchModel::default();
        model.set_table(Arc::new(RwLock::new(EntryTable::new(entries))));
        model.set_indices((0..count).collect());
        model
    }

    fn selected_rows(model: &FileSearchModel) -> Vec<usize> {
        (0..model.row_count())
            .filter(|&row| model.row_data(row).unwrap().selected)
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
    fn toggle_select_all_and_unselect_all() {
        let model = model_with_files(4);

        model.toggle(1);
        model.toggle(3);
        assert_eq!(selected_rows(&model), [1, 3]);
        model.toggle(1);
        assert_eq!(selected_rows(&model), [3]);
        model.select_all();
        assert_eq!(selected_rows(&model), [0, 1, 2, 3]);
        model.unselect_all();
        assert!(selected_rows(&model).is_empty());
    }

    #[test]
    fn selection_outside_the_filter_is_not_counted_or_deleted() {
        let model = model_with_files(4);

        model.select_all();
        model.set_indices(vec![2, 3]);

        assert_eq!(model.visible_selected(), [2, 3]);
        let summary = model.summary();
        assert_eq!((summary.count, summary.bytes), (2, 3 + 4));
    }
}
