use std::path::PathBuf;

use crate::{common::path_utils::text_to_path, tools::disk_usage::category::FileCategory};

pub const NO_PARENT: u32 = u32::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum EntryKind {
    File,
    Directory,
    Symlink,
    /// Entry whose metadata could not be read; counted as zero bytes.
    Inaccessible,
}

#[derive(Debug, Clone)]
pub struct Entry {
    /// File name; for a root the full path as given by the user.
    pub name: Box<str>,
    /// Index of the parent entry, always lower than the index of this entry; [`NO_PARENT`] for roots.
    pub parent: u32,
    pub kind: EntryKind,
    /// [`FileCategory::Folder`] for every directory.
    pub category: FileCategory,
    /// Size of a file, or the sum of all descendants for a directory.
    pub size: u64,
    /// Seconds since the Unix epoch, 0 when unknown.
    pub modified: u64,
    pub removed: bool,
    /// A further path of a hard-linked file; its size is not added to directory totals.
    pub repeated_hardlink: bool,
}

impl Entry {
    pub const fn is_directory(&self) -> bool {
        matches!(self.kind, EntryKind::Directory)
    }

    /// Size that this entry adds to its ancestors.
    pub const fn counted_size(&self) -> u64 {
        if self.repeated_hardlink { 0 } else { self.size }
    }
}

/// Flat result of a scan. A parent always precedes its children, so sizes can be summed with one reverse pass.
#[derive(Debug, Default)]
pub struct EntryTable {
    pub(crate) entries: Vec<Entry>,
}

impl EntryTable {
    pub const fn new(entries: Vec<Entry>) -> Self {
        Self { entries }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, index: u32) -> Option<&Entry> {
        self.entries.get(index as usize)
    }

    pub fn iter(&self) -> impl Iterator<Item = (u32, &Entry)> {
        self.entries
            .iter()
            .enumerate()
            .map(|(index, entry)| (index as u32, entry))
    }

    pub fn total_size(&self) -> u64 {
        self.entries
            .iter()
            .filter(|entry| entry.parent == NO_PARENT && !entry.removed)
            .map(|entry| entry.size)
            .sum()
    }

    pub fn path(&self, index: u32) -> PathBuf {
        let mut names = Vec::new();
        let mut current = index;
        while current != NO_PARENT {
            let entry = &self.entries[current as usize];
            names.push(&*entry.name);
            current = entry.parent;
        }
        names.iter().rev().map(|name| text_to_path(name)).collect()
    }

    pub fn write_path(&self, index: u32, buffer: &mut String) {
        buffer.clear();
        let mut names = Vec::new();
        let mut current = index;
        while current != NO_PARENT {
            let entry = &self.entries[current as usize];
            names.push(&*entry.name);
            current = entry.parent;
        }
        for (position, name) in names.iter().rev().enumerate() {
            if position > 0 && !buffer.ends_with(std::path::MAIN_SEPARATOR) {
                buffer.push(std::path::MAIN_SEPARATOR);
            }
            buffer.push_str(name);
        }
    }

    pub fn parent_path(&self, index: u32) -> PathBuf {
        match self.entries[index as usize].parent {
            NO_PARENT => PathBuf::new(),
            parent => self.path(parent),
        }
    }
}
