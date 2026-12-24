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
    // The walk order of a scan is not stable, so ties are settled by name and path: the same files always sort the same way.
    let tie = |a: u32, b: u32| {
        entry(a)
            .name
            .cmp(&entry(b).name)
            .then_with(|| table.path(a).cmp(&table.path(b)))
    };
    match (order.key, order.descending) {
        (SortKey::Size, false) => {
            indices.par_sort_unstable_by(|&a, &b| entry(a).size.cmp(&entry(b).size).then_with(|| tie(a, b)));
        }
        (SortKey::Size, true) => {
            indices.par_sort_unstable_by(|&a, &b| entry(b).size.cmp(&entry(a).size).then_with(|| tie(a, b)));
        }
        (SortKey::Modified, false) => {
            indices.par_sort_unstable_by(|&a, &b| entry(a).modified.cmp(&entry(b).modified).then_with(|| tie(a, b)));
        }
        (SortKey::Modified, true) => {
            indices.par_sort_unstable_by(|&a, &b| entry(b).modified.cmp(&entry(a).modified).then_with(|| tie(a, b)));
        }
        (SortKey::Category, false) => indices.par_sort_unstable_by(|&a, &b| {
            (entry(a).category as u8)
                .cmp(&(entry(b).category as u8))
                .then_with(|| tie(a, b))
        }),
        (SortKey::Category, true) => indices.par_sort_unstable_by(|&a, &b| {
            (entry(b).category as u8)
                .cmp(&(entry(a).category as u8))
                .then_with(|| tie(a, b))
        }),
        (SortKey::Name, descending) => {
            indices.par_sort_by_cached_key(|&index| entry(index).name.to_lowercase());
            if descending {
                indices.reverse();
            }
        }
        (SortKey::Path, descending) => {
            indices.par_sort_by_cached_key(|&index| {
                let folder = table
                    .parent_path(index)
                    .components()
                    .map(|component| component.as_os_str().to_string_lossy().to_lowercase())
                    .collect::<Vec<_>>();
                (folder, entry(index).name.to_lowercase())
            });
            if descending {
                indices.reverse();
            }
        }
    }
}
