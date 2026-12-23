use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};

use tempfile::TempDir;

use crate::{
    common::{tool_data::CommonData, traits::Search},
    tools::{
        disk_usage::{ContentDetection, category::FileCategory},
        file_search::{
            FileSearch, FileSearchParameters,
            entry::EntryTable,
            filter::{CategorySet, Filter, FilterParams, TextMode},
            sort::{SortKey, SortOrder, sort_indices},
        },
    },
};

fn scan(path: &Path, excluded: Vec<PathBuf>) -> FileSearch {
    let mut tool = FileSearch::new(FileSearchParameters::new(ContentDetection::ExtensionOnly));
    tool.set_included_paths(vec![path.to_path_buf()]);
    tool.set_excluded_paths(excluded);
    tool.search(&Arc::new(AtomicBool::new(false)), None);
    tool
}

fn sample_tree() -> TempDir {
    let temp_dir = TempDir::new().unwrap();
    let root = temp_dir.path();
    fs::create_dir_all(root.join("music")).unwrap();
    fs::create_dir_all(root.join("docs/nested")).unwrap();
    fs::write(root.join("music/song.mp3"), vec![0; 100]).unwrap();
    fs::write(root.join("docs/readme.txt"), vec![0; 10]).unwrap();
    fs::write(root.join("docs/nested/notes.md"), vec![0; 5]).unwrap();
    fs::write(root.join("top.bin"), vec![0; 20]).unwrap();
    temp_dir
}

fn index_of(table: &EntryTable, name: &str) -> u32 {
    table
        .iter()
        .find(|(_, entry)| &*entry.name == name)
        .unwrap_or_else(|| panic!("no entry {name}"))
        .0
}

fn names(table: &EntryTable, indices: &[u32]) -> Vec<String> {
    let mut names = indices
        .iter()
        .map(|&index| table.get(index).unwrap().name.to_string())
        .collect::<Vec<_>>();
    names.sort();
    names
}

fn filter(table: &EntryTable, params: &FilterParams) -> Vec<u32> {
    Filter::new(params).unwrap().apply(table).indices
}

#[test]
fn directory_sizes_are_sums_of_descendants() {
    let temp_dir = sample_tree();
    let tool = scan(temp_dir.path(), Vec::new());
    let table = tool.get_table();

    assert_eq!(table.get(0).unwrap().size, 135);
    assert_eq!(table.get(index_of(table, "music")).unwrap().size, 100);
    assert_eq!(table.get(index_of(table, "docs")).unwrap().size, 15);
    assert_eq!(table.get(index_of(table, "nested")).unwrap().size, 5);
    assert_eq!(tool.get_information().number_of_files, 4);
    assert_eq!(tool.get_information().number_of_directories, 3);
}

#[test]
fn parents_precede_children_and_paths_are_rebuilt() {
    let temp_dir = sample_tree();
    let tool = scan(temp_dir.path(), Vec::new());
    let table = tool.get_table();

    assert!(
        table
            .iter()
            .all(|(index, entry)| entry.parent == u32::MAX || entry.parent < index)
    );
    let notes = index_of(table, "notes.md");
    let root = table.path(0);
    assert_eq!(table.path(notes), root.join("docs").join("nested").join("notes.md"));
    assert_eq!(table.parent_path(notes), root.join("docs").join("nested"));
}

#[test]
fn excluded_directories_are_skipped() {
    let temp_dir = sample_tree();
    let tool = scan(temp_dir.path(), vec![temp_dir.path().join("music")]);
    let table = tool.get_table();

    assert_eq!(table.get(0).unwrap().size, 35);
    assert!(table.iter().all(|(_, entry)| &*entry.name != "music"));
}

#[test]
fn stopped_scan_keeps_what_was_gathered() {
    let temp_dir = sample_tree();
    let mut tool = FileSearch::new(FileSearchParameters::new(ContentDetection::ExtensionOnly));
    tool.set_included_paths(vec![temp_dir.path().to_path_buf()]);
    tool.search(&Arc::new(AtomicBool::new(true)), None);

    assert!(tool.get_table().len() <= 1);
}

#[cfg(target_family = "unix")]
#[test]
fn hardlinked_file_is_counted_once_in_directories() {
    let temp_dir = sample_tree();
    fs::hard_link(temp_dir.path().join("top.bin"), temp_dir.path().join("docs/link.bin")).unwrap();
    let tool = scan(temp_dir.path(), Vec::new());
    let table = tool.get_table();

    assert_eq!(table.get(0).unwrap().size, 135);
}

#[cfg(target_family = "unix")]
#[test]
fn repeated_hardlink_keeps_its_real_size() {
    let temp_dir = sample_tree();
    fs::hard_link(temp_dir.path().join("top.bin"), temp_dir.path().join("docs/link.bin")).unwrap();
    let tool = scan(temp_dir.path(), Vec::new());
    let table = tool.get_table();

    assert_eq!(table.get(index_of(table, "top.bin")).unwrap().size, 20);
    assert_eq!(table.get(index_of(table, "link.bin")).unwrap().size, 20);
    assert_eq!(table.get(index_of(table, "docs")).unwrap().size, 15);
}

#[test]
fn non_recursive_scan_lists_only_direct_children() {
    let temp_dir = sample_tree();
    let mut tool = FileSearch::new(FileSearchParameters::new(ContentDetection::ExtensionOnly));
    tool.set_included_paths(vec![temp_dir.path().to_path_buf()]);
    tool.set_recursive_search(false);
    tool.search(&Arc::new(AtomicBool::new(false)), None);
    let table = tool.get_table();

    assert_eq!(table.len(), 4);
    assert!(table.iter().all(|(_, entry)| &*entry.name != "song.mp3"));
}

#[test]
fn path_sort_groups_files_by_their_folder() {
    let temp_dir = TempDir::new().unwrap();
    let root = temp_dir.path();
    fs::create_dir_all(root.join("suite/middle")).unwrap();
    for file in ["suite/a-leaf.txt", "suite/middle/m-leaf.txt", "suite/z-leaf.txt"] {
        fs::write(root.join(file), b"x").unwrap();
    }
    let tool = scan(root, Vec::new());
    let table = tool.get_table();
    let mut indices = ["a-leaf.txt", "m-leaf.txt", "z-leaf.txt"]
        .map(|name| index_of(table, name))
        .to_vec();
    sort_indices(
        table,
        &mut indices,
        SortOrder {
            key: SortKey::Path,
            descending: false,
        },
    );
    let sorted = indices
        .iter()
        .map(|&index| table.get(index).unwrap().name.to_string())
        .collect::<Vec<_>>();

    assert_eq!(sorted, ["a-leaf.txt", "z-leaf.txt", "m-leaf.txt"]);
}

#[test]
fn text_filter_modes() {
    let temp_dir = sample_tree();
    let tool = scan(temp_dir.path(), Vec::new());
    let table = tool.get_table();
    let params = |text: &str| FilterParams {
        text: text.to_owned(),
        ..FilterParams::default()
    };

    assert_eq!(names(table, &filter(table, &params("NOTES"))), ["notes.md"]);
    assert_eq!(
        filter(
            table,
            &FilterParams {
                case_sensitive: true,
                ..params("NOTES")
            }
        ),
        Vec::<u32>::new()
    );
    assert_eq!(names(table, &filter(table, &params(".md"))), ["notes.md"]);
    let regex = FilterParams {
        text_mode: TextMode::Regex,
        ..params(r"\.(mp3|txt)$")
    };
    assert_eq!(names(table, &filter(table, &regex)), ["readme.txt", "song.mp3"]);
    assert!(
        Filter::new(&FilterParams {
            text_mode: TextMode::Regex,
            ..params("(")
        })
        .is_err()
    );
}

#[test]
fn full_path_filter_matches_parent_folders() {
    let temp_dir = sample_tree();
    let tool = scan(temp_dir.path(), Vec::new());
    let table = tool.get_table();
    let params = FilterParams {
        text: format!("docs{}nested", std::path::MAIN_SEPARATOR),
        match_full_path: true,
        ..FilterParams::default()
    };

    assert_eq!(names(table, &filter(table, &params)), ["nested", "notes.md"]);
    let by_name = FilterParams {
        match_full_path: false,
        ..params
    };
    assert!(filter(table, &by_name).is_empty());
}

#[test]
fn exact_match_needs_the_whole_name_and_ignores_the_full_path_option() {
    let temp_dir = sample_tree();
    let tool = scan(temp_dir.path(), Vec::new());
    let table = tool.get_table();
    let params = |text: &str| FilterParams {
        text: text.to_owned(),
        exact_match: true,
        ..FilterParams::default()
    };

    assert_eq!(names(table, &filter(table, &params("NOTES.MD"))), ["notes.md"]);
    assert!(filter(table, &params("notes")).is_empty());
    assert!(filter(table, &params(".md")).is_empty());
    let regex = FilterParams {
        text_mode: TextMode::Regex,
        ..params("notes|readme")
    };
    assert!(filter(table, &regex).is_empty());
    let regex = FilterParams {
        text_mode: TextMode::Regex,
        ..params("notes\\.md|readme\\.txt")
    };
    assert_eq!(names(table, &filter(table, &regex)), ["notes.md", "readme.txt"]);
    let full_path = FilterParams {
        match_full_path: true,
        ..params("docs/nested")
    };
    assert!(filter(table, &full_path).is_empty());
}

#[test]
fn categories_filter_and_count_under_text_filter() {
    let temp_dir = sample_tree();
    let tool = scan(temp_dir.path(), Vec::new());
    let table = tool.get_table();

    let folders_only = FilterParams {
        categories: CategorySet::default().with(FileCategory::Folder, true),
        ..FilterParams::default()
    };
    let result = Filter::new(&folders_only).unwrap().apply(table);
    assert_eq!(result.indices.len(), 4);
    assert!(
        result
            .indices
            .iter()
            .all(|&index| table.get(index).unwrap().is_directory())
    );
    assert_eq!(result.category_counts[FileCategory::Folder as usize], 4);
    assert_eq!(result.category_counts[FileCategory::Audio as usize], 1);

    let with_text = FilterParams {
        text: "song".to_owned(),
        categories: CategorySet::default().with(FileCategory::Folder, true),
        ..FilterParams::default()
    };
    let result = Filter::new(&with_text).unwrap().apply(table);
    assert!(result.indices.is_empty());
    assert_eq!(result.category_counts[FileCategory::Audio as usize], 1);
}

#[test]
fn sorting_by_size_name_and_modified() {
    let temp_dir = sample_tree();
    let tool = scan(temp_dir.path(), Vec::new());
    let table = tool.get_table();
    let files = filter(
        table,
        &FilterParams {
            categories: CategorySet::default()
                .with(FileCategory::Audio, true)
                .with(FileCategory::Document, true)
                .with(FileCategory::Other, true),
            ..FilterParams::default()
        },
    );

    let mut by_size = files.clone();
    sort_indices(table, &mut by_size, SortOrder::default());
    assert_eq!(table.get(by_size[0]).unwrap().name.as_ref(), "song.mp3");

    let mut by_name = files;
    sort_indices(
        table,
        &mut by_name,
        SortOrder {
            key: SortKey::Name,
            descending: false,
        },
    );
    let sorted = by_name
        .iter()
        .map(|&index| table.get(index).unwrap().name.to_string())
        .collect::<Vec<_>>();
    let mut expected = sorted.clone();
    expected.sort();
    assert_eq!(sorted, expected);
    sort_indices(
        table,
        &mut by_name,
        SortOrder {
            key: SortKey::Modified,
            descending: true,
        },
    );
}

#[test]
fn removal_plan_drops_selected_descendants_of_selected_directories() {
    let temp_dir = sample_tree();
    let tool = scan(temp_dir.path(), Vec::new());
    let table = tool.get_table();
    let docs = index_of(table, "docs");
    let notes = index_of(table, "notes.md");
    let song = index_of(table, "song.mp3");

    let plan = table.removal_plan(&[notes, docs, song]);
    assert_eq!(names(table, &plan.top_level), ["docs", "song.mp3"]);
    assert_eq!(plan.files, 3);
    assert_eq!(plan.directories, 2);
    assert_eq!(plan.bytes, 115);
}

#[test]
fn removal_shrinks_ancestors_and_hides_entries() {
    let temp_dir = sample_tree();
    let mut tool = scan(temp_dir.path(), Vec::new());
    let table = tool.get_table_mut();
    let docs = index_of(table, "docs");
    let notes = index_of(table, "notes.md");

    table.remove(&[docs, notes]);

    assert_eq!(table.get(0).unwrap().size, 120);
    assert_eq!(table.total_size(), 120);
    let visible = filter(table, &FilterParams::default());
    assert!(!visible.contains(&docs) && !visible.contains(&notes));
    assert!(!visible.contains(&index_of(table, "readme.txt")));
}

#[test]
fn apply_among_keeps_the_order_of_its_candidates_and_skips_the_rest() {
    let temp_dir = sample_tree();
    let tool = scan(temp_dir.path(), Vec::new());
    let table = tool.get_table();
    let filter = Filter::new(&FilterParams::default()).unwrap();

    let everything = filter.apply(table);
    let candidates: Vec<u32> = everything.indices.iter().rev().copied().take(3).collect();
    let among = filter.apply_among(table, &candidates);
    assert_eq!(among.indices, candidates);
    assert_eq!(among.category_counts.iter().sum::<usize>(), 3);
    assert!(filter.apply_among(table, &[u32::MAX]).indices.is_empty());
}

#[test]
fn files_of_the_same_size_sort_by_name_whatever_the_order_of_the_walk() {
    let temp_dir = TempDir::new().unwrap();
    for name in ["delta", "alpha", "charlie", "bravo"] {
        fs::write(temp_dir.path().join(name), vec![0; 7]).unwrap();
    }
    let tool = scan(temp_dir.path(), Vec::new());
    let table = tool.get_table();
    let mut files: Vec<u32> = table
        .iter()
        .filter(|(_, entry)| matches!(entry.kind, crate::tools::file_search::entry::EntryKind::File))
        .map(|(index, _)| index)
        .collect();
    files.reverse();
    for descending in [true, false] {
        let mut sorted = files.clone();
        sort_indices(
            table,
            &mut sorted,
            SortOrder {
                key: SortKey::Size,
                descending,
            },
        );
        let in_order: Vec<_> = sorted
            .iter()
            .map(|&index| table.get(index).unwrap().name.to_string())
            .collect();
        assert_eq!(in_order, ["alpha", "bravo", "charlie", "delta"]);
    }
}
