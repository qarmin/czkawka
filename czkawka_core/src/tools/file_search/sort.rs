use std::cmp::Reverse;

use rayon::prelude::*;

use crate::tools::file_search::entry::EntryTable;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortKey {
    Name,
    Path,
    #[default]
    Size,
    Modified,
    Category,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortOrder {
    pub key: SortKey,
    pub descending: bool,
}

impl Default for SortOrder {
    fn default() -> Self {
        Self {
            key: SortKey::Size,
            descending: true,
        }
    }
}

pub fn sort_indices(table: &EntryTable, indices: &mut [u32], order: SortOrder) {
    let entry = |index: u32| &table.entries[index as usize];
    match (order.key, order.descending) {
        (SortKey::Size, false) => indices.par_sort_unstable_by_key(|&index| entry(index).size),
        (SortKey::Size, true) => indices.par_sort_unstable_by_key(|&index| Reverse(entry(index).size)),
        (SortKey::Modified, false) => indices.par_sort_unstable_by_key(|&index| entry(index).modified),
        (SortKey::Modified, true) => indices.par_sort_unstable_by_key(|&index| Reverse(entry(index).modified)),
        (SortKey::Category, false) => indices.par_sort_by_key(|&index| entry(index).category as u8),
        (SortKey::Category, true) => indices.par_sort_by_key(|&index| Reverse(entry(index).category as u8)),
        (SortKey::Name, descending) => {
            indices.par_sort_by_cached_key(|&index| entry(index).name.to_lowercase());
            if descending {
                indices.reverse();
            }
        }
        (SortKey::Path, descending) => {
            indices.par_sort_by_cached_key(|&index| table.path(index).to_string_lossy().to_lowercase());
            if descending {
                indices.reverse();
            }
        }
    }
}
