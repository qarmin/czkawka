//! Files and folders whose names are not valid UTF-8 must be found, told apart, saved and removable in every tool.

use std::{
    ffi::OsStr,
    fs,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};

use tempfile::TempDir;

use crate::{
    common::{
        cache::{load_cache_from_file_generalized_by_path, save_cache_to_file_generalized},
        config_cache_path::set_config_cache_path_test,
        model::{CheckingMethod, HashType},
        path_to_text, remove_single_file, split_path, text_for_display, text_to_path,
        tool_data::CommonData,
        traits::{PrintResults, Search},
    },
    tools::{
        bad_names::{BadNames, BadNamesParameters, NameFixerParams, NameIssues},
        disk_usage::{ContentDetection, DiskUsage, DiskUsageParameters},
        duplicate::{DuplicateEntry, DuplicateFinder, DuplicateFinderParameters},
        empty_folder::EmptyFolder,
        file_search::{FileSearch, FileSearchParameters},
    },
};

const REGISTERED: &[u8] = b"Program\xA8 1.0 Update";
const COPYRIGHT: &[u8] = b"Program\xA9 1.0 Update";

/// Synthetic names with the kinds of damage seen on real disks with old Central European data.
const BROKEN_NAMES: [&[u8]; 13] = [
    // Czech pangram in CP1250 and ISO-8859-2
    b"P\xF8\xEDli\x9A \x9Elu\x9Dou\xE8k\xFD k\xF9\xF2 \xFAp\xECl \xEF\xE1belsk\xE9 \xF3dy.txt",
    b"P\xF8\xEDli\xB9 \xBElu\xBBou\xE8k\xFD k\xF9\xF2 \xFAp\xECl \xEF\xE1belsk\xE9 \xF3dy.txt",
    // The same cut to the low bytes of the Unicode numbers, which gives also control characters
    b"PY\xEDlia ~lueou\rk\xFD koH \xFAp\x1Bl \x0F\xE1belsk\xE9 \xF3dy.txt",
    b"\resk\xE9 \rten\xED.txt",
    b"X\xCD`E sout\x1B~e.txt",
    // Mac Roman with the registered and trademark signs, Latin-1
    b"Program\xA8 Tool\xAA 1.0",
    b"Stra\xDFe \xBB f\xFCr.htm",
    // Names that differ only in a broken byte, also from a real replacement character
    b"same \xE1.txt",
    b"same \xE9.txt",
    b"same \xEF\xBF\xBD.txt",
    // Cut in the middle of a character, and valid UTF-8 mixed with a broken byte
    b"cut \xC5",
    b"slo\xC5\xBEka \xF8.txt",
    b"new\nline \xE8.txt",
];

fn name(bytes: &[u8]) -> &Path {
    Path::new(OsStr::from_bytes(bytes))
}

fn scan<T: CommonData + Search>(mut tool: T, root: &Path) -> T {
    tool.set_included_paths(vec![root.to_path_buf()]);
    tool.set_recursive_search(true);
    tool.set_minimal_file_size(0);
    tool.set_use_cache(false);
    tool.search(&Arc::new(AtomicBool::new(false)), None);
    tool
}

fn duplicates(method: CheckingMethod, root: &Path) -> DuplicateFinder {
    let params = DuplicateFinderParameters::new(method, HashType::Blake3, false, 0, 0, true);
    scan(DuplicateFinder::new(params), root)
}

#[test]
fn duplicates_are_found_exported_and_removed_through_their_text() {
    let temp_dir = TempDir::new().unwrap();
    let folder = temp_dir.path().join(name(b"slo\xBEka"));
    fs::create_dir(&folder).unwrap();
    let files = [folder.join(name(REGISTERED)), folder.join(name(COPYRIGHT))];
    for file in &files {
        fs::write(file, "same").unwrap();
    }

    let finder = duplicates(CheckingMethod::Hash, temp_dir.path());
    let mut found: Vec<PathBuf> = finder
        .get_files_sorted_by_hash()
        .values()
        .flatten()
        .flatten()
        .map(|entry| entry.path.clone())
        .collect();
    found.sort();
    assert_eq!(found, files);

    let output = TempDir::new().unwrap();
    finder
        .save_all_in_one(output.path().to_str().unwrap(), "results")
        .unwrap();
    let json = fs::read_to_string(output.path().join("results_compact.json")).unwrap();
    assert!(json.contains(path_to_text(&files[0]).as_ref()));

    // The same way as in the GUI, which keeps only texts of the folder and of the file name
    let (folder_text, file_text) = split_path(&found[0]);
    remove_single_file(text_to_path(&format!("{folder_text}/{file_text}")), false).unwrap();
    assert!(!files[0].exists());
    assert!(files[1].exists());
}

#[test]
fn different_broken_names_are_not_the_same_name() {
    let temp_dir = TempDir::new().unwrap();
    fs::write(temp_dir.path().join(name(REGISTERED)), "a").unwrap();
    fs::write(temp_dir.path().join(name(COPYRIGHT)), "b").unwrap();
    let finder = duplicates(CheckingMethod::Name, temp_dir.path());
    assert_eq!(finder.get_information().number_of_groups_by_name, 0);
}

#[test]
fn empty_folder_is_not_mixed_up_with_a_similar_full_one() {
    let temp_dir = TempDir::new().unwrap();
    let (empty, full) = (
        temp_dir.path().join(name(b"d\xE8")),
        temp_dir.path().join(name(b"d\xE9")),
    );
    fs::create_dir(&empty).unwrap();
    fs::create_dir(&full).unwrap();
    fs::write(full.join("file"), "x").unwrap();
    let tool = scan(EmptyFolder::new(), temp_dir.path());
    let found: Vec<_> = tool
        .get_empty_folder_list()
        .values()
        .map(|entry| entry.path.clone())
        .collect();
    assert_eq!(found, [empty]);
}

#[test]
fn trees_give_back_real_paths() {
    let temp_dir = TempDir::new().unwrap();
    let folder = temp_dir.path().join(name(b"slo\xBEka"));
    let file = folder.join(name(REGISTERED));
    fs::create_dir(&folder).unwrap();
    fs::write(&file, "x").unwrap();

    let search = scan(
        FileSearch::new(FileSearchParameters::new(ContentDetection::ExtensionOnly)),
        temp_dir.path(),
    );
    let table = search.get_table();
    assert!(table.iter().any(|(index, _)| table.path(index) == file));

    let usage = scan(
        DiskUsage::new(DiskUsageParameters::new(ContentDetection::ExtensionOnly)),
        temp_dir.path(),
    );
    let address = usage.get_tree().address_of_path(&file).unwrap();
    assert_eq!(usage.get_tree().path(&address).unwrap(), file);
}

#[test]
fn bad_names_replaces_broken_characters() {
    let temp_dir = TempDir::new().unwrap();
    fs::write(temp_dir.path().join(name(REGISTERED)), "x").unwrap();
    let mut tool = scan(
        BadNames::new(BadNamesParameters::new(NameIssues::all())),
        temp_dir.path(),
    );
    assert_eq!(tool.get_bad_names_files().len(), 1);
    tool.fix_bad_names(NameFixerParams::default(), &Arc::new(AtomicBool::new(false)));
    let names: Vec<_> = fs::read_dir(temp_dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names.len(), 1);
    assert!(names[0].to_str().is_some_and(str::is_ascii), "{names:?}");
}

#[test]
fn cache_with_broken_names_is_saved_and_loaded() {
    // The first test that sets the folders wins and all others use them, so they must never be deleted
    let folder = TempDir::new().unwrap().keep();
    set_config_cache_path_test(folder.join("cache"), folder.join("config"));
    let entries: std::collections::BTreeMap<String, DuplicateEntry> = [(REGISTERED, "1"), (COPYRIGHT, "2")]
        .into_iter()
        .map(|(bytes, hash)| {
            let path = Path::new("/data").join(name(bytes));
            let entry = DuplicateEntry {
                path,
                modified_date: 1,
                size: 1,
                hash: hash.to_string(),
            };
            (path_to_text(&entry.path).into_owned(), entry)
        })
        .collect();
    assert_eq!(entries.len(), 2);
    let messages = save_cache_to_file_generalized("broken_encoding_test.bin", &entries, true, 0);
    assert!(messages.warnings.is_empty(), "{:?}", messages.warnings);

    let (_, loaded) = load_cache_from_file_generalized_by_path("broken_encoding_test.bin", false, &entries);
    let loaded = loaded.unwrap();
    assert_eq!(loaded.len(), 2);
    for (key, entry) in &entries {
        assert_eq!((&loaded[key].path, &loaded[key].hash), (&entry.path, &entry.hash));
    }
}

#[test]
fn every_kind_of_broken_name_is_found_readable_and_removable() {
    let temp_dir = TempDir::new().unwrap();
    let folder = temp_dir.path().join(name(b"slo\x9Eka"));
    fs::create_dir(&folder).unwrap();
    for bytes in BROKEN_NAMES {
        fs::write(folder.join(name(bytes)), "same").unwrap();
    }

    let finder = duplicates(CheckingMethod::Hash, temp_dir.path());
    let entries: Vec<_> = finder.get_files_sorted_by_hash().values().flatten().flatten().collect();
    assert_eq!(entries.len(), BROKEN_NAMES.len());
    assert!(finder.get_text_messages().warnings.is_empty());

    for entry in entries {
        let (folder_text, file_text) = split_path(&entry.path);
        assert!(!text_for_display(&file_text).contains(char::is_control));
        remove_single_file(text_to_path(&format!("{folder_text}/{file_text}")), false).unwrap();
    }
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
}
