use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::Ordering,
    time::UNIX_EPOCH,
};

use rayon::prelude::*;

use crate::{
    common::{path_utils::path_to_text, progress_stop_handler::check_if_stop_received},
    tools::{
        disk_usage::{
            category::FileCategory,
            scan::{
                ScanContext,
                portable::{file_category, is_excluded},
            },
        },
        file_search::entry::{Entry, EntryKind, EntryTable, NO_PARENT},
    },
};

struct PendingDirectory {
    index: u32,
    path: PathBuf,
}

struct ScannedDirectory {
    parent: u32,
    entries: Vec<ScannedEntry>,
}

struct ScannedEntry {
    entry: Entry,
    path: PathBuf,
    link_id: Option<LinkId>,
}

/// Device and inode of a file with more than one hard link.
type LinkId = (u64, u64);

pub(crate) fn scan(roots: &[PathBuf], context: &ScanContext, recursive: bool) -> EntryTable {
    let mut entries = Vec::new();
    let mut hardlinks: Vec<(LinkId, u32)> = Vec::new();
    let mut level = Vec::new();

    for root in roots {
        let index = entries.len() as u32;
        let entry = root_entry(root, context);
        if entry.is_directory() {
            level.push(PendingDirectory {
                index,
                path: root.clone(),
            });
        }
        entries.push(entry);
    }

    while !level.is_empty() && !check_if_stop_received(context.stop_flag) {
        let scanned: Vec<ScannedDirectory> = level
            .par_iter()
            .map(|directory| read_directory(directory, context))
            .collect();
        level = Vec::new();
        for directory in scanned {
            for scanned_entry in directory.entries {
                let index = entries.len() as u32;
                if recursive && scanned_entry.entry.is_directory() {
                    level.push(PendingDirectory {
                        index,
                        path: scanned_entry.path,
                    });
                }
                if let Some(link_id) = scanned_entry.link_id {
                    hardlinks.push((link_id, index));
                }
                let mut entry = scanned_entry.entry;
                entry.parent = directory.parent;
                entries.push(entry);
            }
        }
    }

    exclude_repeated_hardlinks(&mut hardlinks, &mut entries);
    sum_directory_sizes(&mut entries);
    EntryTable::new(entries)
}

fn root_entry(root: &Path, context: &ScanContext) -> Entry {
    let name = path_to_text(root);
    match fs::metadata(root) {
        Ok(metadata) if metadata.is_dir() => directory_entry(&name, modified_seconds(&metadata)),
        Ok(metadata) => file_entry(
            &name,
            metadata.len(),
            modified_seconds(&metadata),
            file_category(root, metadata.len(), context),
        ),
        Err(_) => leaf_entry(&name, EntryKind::Inaccessible, 0),
    }
}

fn read_directory(directory: &PendingDirectory, context: &ScanContext) -> ScannedDirectory {
    let mut entries = Vec::new();
    if let Ok(read_dir) = fs::read_dir(&directory.path) {
        for dir_entry in read_dir.flatten() {
            let Ok(file_type) = dir_entry.file_type() else {
                continue;
            };
            let path = dir_entry.path();
            if is_excluded(&path, file_type.is_dir(), context) {
                continue;
            }
            context.entries_counter.fetch_add(1, Ordering::Relaxed);
            let name = path_to_text(&dir_entry.file_name()).into_owned();
            entries.push(read_entry(&dir_entry, &name, path, file_type, context));
        }
    }
    ScannedDirectory {
        parent: directory.index,
        entries,
    }
}

fn read_entry(
    dir_entry: &fs::DirEntry,
    name: &str,
    path: PathBuf,
    file_type: fs::FileType,
    context: &ScanContext,
) -> ScannedEntry {
    let metadata = dir_entry.metadata();
    let modified = metadata.as_ref().map_or(0, modified_seconds);
    let (entry, link_id) = if file_type.is_dir() {
        (directory_entry(name, modified), None)
    } else if file_type.is_symlink() {
        (leaf_entry(name, EntryKind::Symlink, modified), None)
    } else {
        match &metadata {
            Ok(metadata) => (
                file_entry(
                    name,
                    metadata.len(),
                    modified,
                    file_category(&path, metadata.len(), context),
                ),
                link_id(metadata),
            ),
            Err(_) => (leaf_entry(name, EntryKind::Inaccessible, 0), None),
        }
    };
    ScannedEntry { entry, path, link_id }
}

/// Only the first path of a hard-linked file contributes to directory totals, so the data is not counted twice; every path keeps its real size.
fn exclude_repeated_hardlinks(hardlinks: &mut [(LinkId, u32)], entries: &mut [Entry]) {
    hardlinks.sort_unstable();
    let mut previous: Option<LinkId> = None;
    for &(link_id, index) in hardlinks.iter() {
        if previous == Some(link_id) {
            entries[index as usize].repeated_hardlink = true;
        }
        previous = Some(link_id);
    }
}

fn sum_directory_sizes(entries: &mut [Entry]) {
    for index in (0..entries.len()).rev() {
        let parent = entries[index].parent;
        if parent != NO_PARENT {
            let size = entries[index].counted_size();
            entries[parent as usize].size += size;
        }
    }
}

fn directory_entry(name: &str, modified: u64) -> Entry {
    Entry {
        name: name.into(),
        parent: NO_PARENT,
        kind: EntryKind::Directory,
        category: FileCategory::Folder,
        size: 0,
        modified,
        removed: false,
        repeated_hardlink: false,
    }
}

fn file_entry(name: &str, size: u64, modified: u64, category: FileCategory) -> Entry {
    Entry {
        name: name.into(),
        parent: NO_PARENT,
        kind: EntryKind::File,
        category,
        size,
        modified,
        removed: false,
        repeated_hardlink: false,
    }
}

fn leaf_entry(name: &str, kind: EntryKind, modified: u64) -> Entry {
    Entry {
        name: name.into(),
        parent: NO_PARENT,
        kind,
        category: FileCategory::Other,
        size: 0,
        modified,
        removed: false,
        repeated_hardlink: false,
    }
}

fn modified_seconds(metadata: &fs::Metadata) -> u64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |duration| duration.as_secs())
}

#[cfg(target_family = "unix")]
fn link_id(metadata: &fs::Metadata) -> Option<LinkId> {
    use std::os::unix::fs::MetadataExt;
    (metadata.nlink() > 1).then(|| (metadata.dev(), metadata.ino()))
}

#[cfg(not(target_family = "unix"))]
fn link_id(_metadata: &fs::Metadata) -> Option<LinkId> {
    None
}
