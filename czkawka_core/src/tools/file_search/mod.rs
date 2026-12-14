#![expect(
    clippy::indexing_slicing,
    reason = "indices come from the table itself and a parent always precedes its children"
)]

mod core;
pub mod entry;
pub mod filter;
pub mod removal;
mod scan;
pub mod sort;
#[cfg(test)]
mod tests;
mod traits;

use std::time::Duration;

use crate::{
    common::tool_data::CommonToolData,
    tools::{disk_usage::ContentDetection, file_search::entry::EntryTable},
};

#[derive(Debug, Default, Clone)]
pub struct Info {
    pub number_of_files: usize,
    pub number_of_directories: usize,
    pub number_of_inaccessible_entries: usize,
    pub total_size: u64,
    pub scanning_time: Duration,
}

#[derive(Debug, Clone, Copy)]
pub struct FileSearchParameters {
    pub content_detection: ContentDetection,
    /// Skips the "excluded items" patterns, whose defaults hide hidden folders, caches and `node_modules`.
    pub ignore_excluded_items: bool,
    /// Skips the "excluded paths", so even folders like `/proc` are listed.
    pub ignore_excluded_directories: bool,
}

impl FileSearchParameters {
    pub const fn new(content_detection: ContentDetection) -> Self {
        Self {
            content_detection,
            ignore_excluded_items: true,
            ignore_excluded_directories: false,
        }
    }
}

/// Lists every file and directory below the included paths as a flat table that can be filtered and sorted.
pub struct FileSearch {
    common_data: CommonToolData,
    information: Info,
    table: EntryTable,
    params: FileSearchParameters,
}

impl FileSearch {
    pub const fn get_table(&self) -> &EntryTable {
        &self.table
    }

    pub const fn get_table_mut(&mut self) -> &mut EntryTable {
        &mut self.table
    }

    pub fn take_table(&mut self) -> EntryTable {
        std::mem::take(&mut self.table)
    }
}
