use std::{
    fs,
    hint::black_box,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};

use criterion::{Criterion, criterion_group, criterion_main};
use czkawka_core::{
    common::{tool_data::CommonData, traits::Search},
    tools::{
        disk_usage::{ContentDetection, category::FileCategory},
        file_search::{
            FileSearch, FileSearchParameters,
            entry::{Entry, EntryKind, EntryTable, NO_PARENT},
            filter::{Filter, FilterParams, TextMode},
            sort::{SortOrder, sort_indices},
        },
    },
};

const BENCH_PATH_VARIABLE: &str = "FILE_SEARCH_BENCH_PATH";
const SYNTHETIC_DIRECTORIES: u32 = 10_000;
const SYNTHETIC_FILES_PER_DIRECTORY: u32 = 100;

/// Directory to scan: the one from `FILE_SEARCH_BENCH_PATH`, or a generated tree of about 10 000 tiny files.
fn prepare_directory() -> (PathBuf, Option<PathBuf>) {
    if let Some(path) = std::env::var_os(BENCH_PATH_VARIABLE) {
        return (PathBuf::from(path), None);
    }
    let root = std::env::temp_dir().join("czkawka_file_search_bench");
    if root.exists() {
        fs::remove_dir_all(&root).expect("Failed to remove old benchmark directory");
    }
    for first in 0..20 {
        for second in 0..20 {
            let directory = root.join(format!("dir_{first}")).join(format!("sub_{second}"));
            fs::create_dir_all(&directory).expect("Failed to create benchmark directory");
            for file in 0..25 {
                fs::write(directory.join(format!("file_{file}.dat")), vec![0u8; 1 + file * 7])
                    .expect("Failed to create benchmark file");
            }
        }
    }
    (root.clone(), Some(root))
}

fn scan(path: &Path) -> FileSearch {
    let mut tool = FileSearch::new(FileSearchParameters::new(ContentDetection::ExtensionOnly));
    tool.set_included_paths(vec![path.to_path_buf()]);
    tool.search(&Arc::new(AtomicBool::new(false)), None);
    tool
}

/// About a million entries without touching the disk.
fn synthetic_table() -> EntryTable {
    let mut entries = vec![entry(
        "/root".into(),
        NO_PARENT,
        EntryKind::Directory,
        FileCategory::Folder,
        0,
    )];
    for directory in 0..SYNTHETIC_DIRECTORIES {
        let directory_index = entries.len() as u32;
        entries.push(entry(
            format!("dir_{directory}"),
            0,
            EntryKind::Directory,
            FileCategory::Folder,
            0,
        ));
        for file in 0..SYNTHETIC_FILES_PER_DIRECTORY {
            let category = FileCategory::ALL
                .get(1 + (file as usize) % (FileCategory::ALL.len() - 1))
                .copied()
                .unwrap_or_default();
            entries.push(entry(
                format!("file_{directory}_{file}.dat"),
                directory_index,
                EntryKind::File,
                category,
                u64::from(file) * 31,
            ));
        }
    }
    EntryTable::new(entries)
}

fn entry(name: String, parent: u32, kind: EntryKind, category: FileCategory, size: u64) -> Entry {
    Entry {
        name: name.into(),
        parent,
        kind,
        category,
        size,
        modified: size,
        removed: false,
        repeated_hardlink: false,
    }
}

#[expect(clippy::print_stdout, reason = "benchmark reports the size of the synthetic table")]
fn benchmark_file_search(c: &mut Criterion) {
    let (path, generated) = prepare_directory();

    let mut group = c.benchmark_group("file_search");
    group.sample_size(20);
    group.bench_function("scan", |b| b.iter(|| black_box(scan(black_box(&path)))));

    let table = synthetic_table();
    println!("synthetic table of {} entries", table.len());
    let plain = Filter::new(&FilterParams {
        text: "file_99".to_owned(),
        ..FilterParams::default()
    })
    .expect("valid filter");
    group.bench_function("filter_plain_name", |b| {
        b.iter(|| black_box(plain.apply(black_box(&table))));
    });
    let regex = Filter::new(&FilterParams {
        text: r"file_\d+_5\d\.dat$".to_owned(),
        text_mode: TextMode::Regex,
        ..FilterParams::default()
    })
    .expect("valid filter");
    group.bench_function("filter_regex_name", |b| {
        b.iter(|| black_box(regex.apply(black_box(&table))));
    });
    let full_path = Filter::new(&FilterParams {
        text: "dir_5/file_5".to_owned(),
        match_full_path: true,
        ..FilterParams::default()
    })
    .expect("valid filter");
    group.bench_function("filter_full_path", |b| {
        b.iter(|| black_box(full_path.apply(black_box(&table))));
    });

    let all = Filter::new(&FilterParams::default())
        .expect("valid filter")
        .apply(&table)
        .indices;
    group.bench_function("sort_by_size", |b| {
        b.iter(|| {
            let mut indices = all.clone();
            sort_indices(&table, &mut indices, SortOrder::default());
            black_box(indices)
        });
    });
    group.finish();

    if let Some(generated) = generated {
        fs::remove_dir_all(generated).expect("Failed to remove benchmark directory");
    }
}

criterion_group!(benches, benchmark_file_search);
criterion_main!(benches);
