//! Made-up results: the mock application never touches the disk, so every button, delete included, is safe.

use czkawka_core::tools::{
    disk_usage::{
        category::FileCategory,
        tree::{DiskNode, DiskTree},
    },
    file_search::entry::{Entry, EntryKind, EntryTable, NO_PARENT},
};
use humansize::{BINARY, format_size};

use crate::{
    backend::ScanOutput,
    data::{Row, Tool},
    disk::Disk,
    search::FileSearchData,
    volumes::Volume,
};

const MIB: u64 = 1 << 20;
const DEFAULT_GROUPS: usize = 40;
const DEFAULT_FILES: usize = 60;
const FILES_PER_FOLDER: usize = 100;
const FOLDERS_PER_FOLDER: usize = 10;
const LEAF_FILES: usize = 50;

/// How many rows a scan of `tool` makes: `count` results (0 for the small sample the pictures use); a group has
/// two or three of them.
struct Size {
    groups: usize,
    files: usize,
}

impl Size {
    fn of(tool: Tool, count: usize) -> Self {
        if count == 0 {
            return Self {
                groups: DEFAULT_GROUPS,
                files: DEFAULT_FILES,
            };
        }
        let per_group = if tool == Tool::DuplicateFiles { 3 } else { 2 };
        Self {
            groups: count.div_ceil(per_group),
            files: count,
        }
    }
}

fn file(directory: &str, name: &str, extra: &str) -> Row {
    Row::file(format!("{directory}/{name}"), name.to_owned(), directory.to_owned()).with_extra(extra)
}

pub fn scan(tool: Tool, count: usize) -> ScanOutput {
    let Size { groups, files } = Size::of(tool, count);
    let rows: Vec<Row> = match tool {
        Tool::DuplicateFiles => (0..groups)
            .flat_map(|group| {
                let size = 1 + group % 7;
                std::iter::once(Row::header(crate::i18n::tr_with(
                    crate::i18n::ids::DUPLICATES_GROUP_HEADER,
                    &[
                        ("count", 3usize.into()),
                        ("per_file", format_size(size as u64 * MIB, BINARY).into()),
                        ("total", format_size(size as u64 * MIB * 3, BINARY).into()),
                    ],
                )))
                .chain((0..3).map(move |copy| {
                    let row = file(&format!("/mock/Pictures/{copy}"), &format!("IMG_{group:04}.jpg"), "")
                        .with_size(size as u64 * MIB);
                    if copy == 0 && group % 2 == 0 {
                        row.with_reference()
                    } else {
                        row
                    }
                }))
            })
            .collect(),
        Tool::EmptyFolders => (0..files)
            .map(|index| file("/mock/Android/data", &format!("cache_{index}"), ""))
            .collect(),
        Tool::EmptyFiles => (0..files)
            .map(|index| file("/mock/Download", &format!("empty_{index}.txt"), ""))
            .collect(),
        Tool::BigFiles => (0..files)
            .map(|index| {
                file("/mock/Movies", &format!("clip_{index}.mp4"), "").with_size((900 - index as u64 * 10) * MIB)
            })
            .collect(),
        Tool::TemporaryFiles => (0..files)
            .map(|index| file("/mock/Download", &format!("part_{index}.tmp"), "").with_size(4096))
            .collect(),
        Tool::SimilarImages => (0..groups)
            .flat_map(|group| {
                std::iter::once(Row::header(crate::i18n::tr_with(
                    crate::i18n::ids::SIMILAR_IMAGES_GROUP_HEADER,
                    &[("count", 2usize.into())],
                )))
                .chain((0..2).map(move |copy| {
                    file(
                        &format!("/mock/Camera/{copy}"),
                        &format!("PXL_{group:04}.jpg"),
                        &format!("{}x{}  Δ{copy}", 4000 - copy * 400, 3000 - copy * 300),
                    )
                    .with_size(5_000_000 - copy * 1_000_000)
                    .with_pixels(4000 - copy as u32 * 400, 3000 - copy as u32 * 300)
                }))
            })
            .collect(),
        Tool::BrokenFiles => (0..files)
            .map(|index| {
                file(
                    "/mock/Download",
                    &format!("broken_{index}.pdf"),
                    "Cannot parse the file",
                )
            })
            .collect(),
        Tool::BadExtensions => (0..files)
            .map(|index| file("/mock/Download", &format!("photo_{index}.txt"), ".txt \u{2192} .jpg"))
            .collect(),
        Tool::BadNames => (0..files)
            .map(|index| {
                file(
                    "/mock/Download",
                    &format!("My  Photo {index}.JPG "),
                    &format!("My Photo {index}.jpg"),
                )
            })
            .collect(),
        Tool::SimilarVideos => (0..groups)
            .flat_map(|group| {
                std::iter::once(Row::header(crate::i18n::tr_with(
                    crate::i18n::ids::SIMILAR_VIDEOS_GROUP_HEADER,
                    &[("count", 2usize.into())],
                )))
                .chain((0..2).map(move |copy| {
                    file(
                        &format!("/mock/Movies/{copy}"),
                        &format!("VID_{group:04}.mp4"),
                        &format!("{}:{:02}", 3 + copy, 10 + group % 40),
                    )
                    .with_size((200 - copy as u64 * 20) << 20)
                }))
            })
            .collect(),
        Tool::ExifRemover => (0..files)
            .map(|index| file("/mock/DCIM", &format!("IMG_{index:04}.jpg"), "12 tags"))
            .collect(),
        Tool::DiskUsage | Tool::FileSearch => Vec::new(),
        Tool::SameMusic => (0..groups)
            .flat_map(|group| {
                std::iter::once(Row::header("2 tracks".to_owned())).chain((0..2).map(move |copy| {
                    file(
                        &format!("/mock/Music/{copy}"),
                        &format!("track_{group:02}.mp3"),
                        &format!("Artist {group} - Song {group}"),
                    )
                }))
            })
            .collect(),
    };
    let found = rows.iter().filter(|row| !row.header).count();
    let disk = (tool == Tool::DiskUsage).then(|| {
        let mut disk = if count > 0 { many_disk(count) } else { disk_tree() };
        disk.refresh_summary();
        disk
    });
    let summary = match (&disk, tool) {
        (Some(_), _) => crate::i18n::found_text(7, false),
        (None, Tool::FileSearch) => crate::i18n::found_text(files, false),
        _ => crate::i18n::found_text(found, false),
    };
    ScanOutput {
        summary,
        rows,
        stopped: false,
        found: Some(found),
        disk,
        search: (tool == Tool::FileSearch).then(|| search_table(count)),
    }
}

fn search_table(count: usize) -> FileSearchData {
    let entry = |name: String, parent, kind, category, size| Entry {
        name: name.into(),
        parent,
        kind,
        category,
        size,
        modified: 0,
        removed: false,
        repeated_hardlink: false,
    };
    let mut entries = vec![entry(
        "/mock/storage".to_owned(),
        NO_PARENT,
        EntryKind::Directory,
        FileCategory::Folder,
        0,
    )];
    if count > 0 {
        return FileSearchData::new(EntryTable::new(many_entries(count)));
    }
    for index in 0..DEFAULT_FILES as u32 {
        let (name, category) = if index % 2 == 0 {
            (format!("IMG_{index:04}.jpg"), FileCategory::Image)
        } else {
            (format!("report_{index}.pdf"), FileCategory::Document)
        };
        entries.push(entry(name, 0, EntryKind::File, category, u64::from(index + 1) << 16));
    }
    FileSearchData::new(EntryTable::new(entries))
}

fn disk_tree() -> Disk {
    let files = |names: &[(&str, u64)], category| {
        names
            .iter()
            .map(|(name, size)| DiskNode::file(*name, *size, category))
            .collect::<Vec<_>>()
    };
    let movies = DiskNode::directory(
        "Movies",
        files(
            &[("holiday.mp4", 900 << 20), ("clip.mp4", 120 << 20)],
            FileCategory::Video,
        ),
    );
    let photos = DiskNode::directory(
        "DCIM",
        files(
            &[("IMG_0001.jpg", 6 << 20), ("IMG_0002.jpg", 5 << 20)],
            FileCategory::Image,
        ),
    );
    let mut downloads = files(&[("setup.apk", 80 << 20), ("notes.txt", 4096)], FileCategory::Other);
    downloads.push(DiskNode::directory(
        "Old",
        files(&[("backup.zip", 300 << 20)], FileCategory::Archive),
    ));
    let root = DiskNode::directory(
        "/mock/storage",
        vec![movies, photos, DiskNode::directory("Download", downloads)],
    );
    Disk::new(DiskTree::new(vec![root]))
}

pub fn volumes() -> Vec<Volume> {
    ["/storage/emulated/0", "/storage/1234-ABCD"]
        .into_iter()
        .map(|path| Volume {
            kind: crate::volumes::classify(path),
            path: path.to_owned(),
        })
        .collect()
}

/// `count` files in folders of a hundred below the root, like a phone with a full storage.
fn many_entries(count: usize) -> Vec<Entry> {
    const EXTENSIONS: [(&str, FileCategory); 4] = [
        ("jpg", FileCategory::Image),
        ("pdf", FileCategory::Document),
        ("mp4", FileCategory::Video),
        ("zip", FileCategory::Archive),
    ];
    let entry = |name: String, parent, kind, category, size| Entry {
        name: name.into(),
        parent,
        kind,
        category,
        size,
        modified: 0,
        removed: false,
        repeated_hardlink: false,
    };
    let mut entries = Vec::with_capacity(count + count / FILES_PER_FOLDER + 2);
    entries.push(entry(
        "/mock/storage".to_owned(),
        NO_PARENT,
        EntryKind::Directory,
        FileCategory::Folder,
        0,
    ));
    let mut folder = 0_u32;
    for index in 0..count {
        if index % FILES_PER_FOLDER == 0 {
            folder = u32::try_from(entries.len()).unwrap_or(0);
            entries.push(entry(
                format!("folder_{:05}", index / FILES_PER_FOLDER),
                0,
                EntryKind::Directory,
                FileCategory::Folder,
                0,
            ));
        }
        let (extension, category) = EXTENSIONS
            .get(index % EXTENSIONS.len())
            .copied()
            .unwrap_or(EXTENSIONS[0]);
        entries.push(entry(
            format!("file_{index:07}.{extension}"),
            folder,
            EntryKind::File,
            category,
            1 + (index as u64 * 104_729) % (50 * MIB),
        ));
    }
    entries
}

/// About `count` files in folders that nest: every folder holds up to ten folders or fifty files.
fn many_disk(count: usize) -> Disk {
    fn build(name: String, files: usize, made: &mut usize) -> DiskNode {
        if files <= LEAF_FILES {
            let children = (0..files)
                .map(|_| {
                    *made += 1;
                    DiskNode::file(
                        format!("file_{made}.bin"),
                        1 + (*made as u64 * 104_729) % (5 * MIB),
                        FileCategory::Other,
                    )
                })
                .collect();
            return DiskNode::directory(name, children);
        }
        let share = files.div_ceil(FOLDERS_PER_FOLDER);
        let mut left = files;
        let mut children = Vec::new();
        for index in 0..FOLDERS_PER_FOLDER {
            let take = share.min(left);
            if take == 0 {
                break;
            }
            left -= take;
            children.push(build(format!("{name}_{index}"), take, made));
        }
        DiskNode::directory(name, children)
    }
    let root = build("/mock/storage".to_owned(), count, &mut 0);
    Disk::new(DiskTree::new(vec![root]))
}
