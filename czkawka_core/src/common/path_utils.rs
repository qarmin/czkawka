use std::{
    borrow::Cow,
    cmp::Ordering,
    ffi::OsString,
    path::{Path, PathBuf},
};

use crate::common::items::SingleExcludedItem;

pub fn split_path(path: &Path) -> (String, String) {
    match (path.parent(), path.file_name()) {
        (Some(dir), Some(file)) => (dir.to_string_lossy().to_string(), file.to_string_lossy().into_owned()),
        (Some(dir), None) => (dir.to_string_lossy().to_string(), String::new()),
        (None, _) => (String::new(), String::new()),
    }
}

/// Form of a file name or a folder to show on the screen: control characters (a carriage return or a new line in a file name
/// would push the rest of it out of its row) are replaced by `\u{FFFD}`. It must not be used to access the file.
pub fn text_for_display(text: &str) -> Cow<'_, str> {
    if text.contains(char::is_control) {
        Cow::Owned(text.replace(char::is_control, "\u{FFFD}"))
    } else {
        Cow::Borrowed(text)
    }
}

pub fn split_path_compare(path_a: &Path, path_b: &Path) -> Ordering {
    match path_a.parent().cmp(&path_b.parent()) {
        Ordering::Equal => path_a.file_name().cmp(&path_b.file_name()),
        other => other,
    }
}

#[expect(clippy::string_slice)]
#[expect(clippy::indexing_slicing)]
pub fn regex_check(expression_item: &SingleExcludedItem, directory_name: &str) -> bool {
    if expression_item.expression_splits.is_empty() {
        return true;
    }

    // Early checking if directory contains all parts needed by expression
    for split in &expression_item.unique_extensions_splits {
        if !directory_name.contains(split) {
            return false;
        }
    }

    // `git*` shouldn't be true for `/gitsfafasfs`
    if !expression_item.expression.starts_with('*')
        && directory_name
            .find(&expression_item.expression_splits[0])
            .expect("Cannot fail, because split must exists in directory_name")
            > 0
    {
        return false;
    }
    // `*home` shouldn't be true for `/homeowner`
    if !expression_item.expression.ends_with('*')
        && !directory_name.ends_with(
            expression_item
                .expression_splits
                .last()
                .expect("Cannot fail, because at least one item is available"),
        )
    {
        return false;
    }

    // At the end we check if parts between * are correctly positioned.
    // Cursor tracks the byte position immediately after the previously matched split;
    // each subsequent split must be found at or after that cursor.
    let first = &expression_item.expression_splits[0];
    let first_pos = directory_name
        .find(first)
        .expect("Cannot fail, because is checked earlier");
    let mut cursor = first_pos + first.len();
    for spl in &expression_item.expression_splits[1..] {
        let Some(rel) = directory_name[cursor..].find(spl) else {
            return false;
        };
        cursor += rel + spl.len();
    }
    true
}

/// Like `normalize_windows_path`, but keeps the case of names, for paths that end up in results and cache keys.
#[expect(clippy::string_slice)] // Is in char boundary
pub fn normalize_windows_root<P: AsRef<Path>>(path_to_change: P) -> PathBuf {
    let path = path_to_change.as_ref();

    match path.to_str() {
        Some(text) if !text.starts_with('\\') && text.is_char_boundary(1) && text[1..].starts_with(':') => {
            let replaced = text.replace('/', "\\");
            PathBuf::from(format!("{}{}", replaced[..1].to_ascii_uppercase(), &replaced[1..]))
        }
        _ => path.to_path_buf(),
    }
}

#[expect(clippy::string_slice)] // Is in char boundary
pub fn normalize_windows_path<P: AsRef<Path>>(path_to_change: P) -> PathBuf {
    let path = path_to_change.as_ref();

    // Don't do anything, because network path may be case intensive
    if path.to_string_lossy().starts_with('\\') {
        return path.to_path_buf();
    }

    match path.to_str() {
        Some(path) if path.is_char_boundary(1) => {
            let replaced = path.replace('/', "\\");
            let mut new_path = OsString::new();
            if replaced[1..].starts_with(':') {
                new_path.push(replaced[..1].to_ascii_uppercase());
                new_path.push(replaced[1..].to_ascii_lowercase());
            } else {
                new_path.push(replaced.to_ascii_lowercase());
            }
            PathBuf::from(new_path)
        }
        _ => path.to_path_buf(),
    }
}

#[cfg(any(test, target_family = "windows"))]
fn components_equal_ignore_case(a: std::path::Component, b: std::path::Component) -> bool {
    match (a.as_os_str().to_str(), b.as_os_str().to_str()) {
        (Some(a), Some(b)) => a
            .chars()
            .flat_map(char::to_lowercase)
            .eq(b.chars().flat_map(char::to_lowercase)),
        _ => a == b,
    }
}

/// Component-wise comparison without allocating, for exclusion checks on case-insensitive file systems.
#[cfg(any(test, target_family = "windows"))]
pub fn path_starts_with_ignore_case(path: &Path, prefix: &Path) -> bool {
    let mut path_components = path.components();
    prefix.components().all(|prefix_component| {
        path_components
            .next()
            .is_some_and(|c| components_equal_ignore_case(c, prefix_component))
    })
}

#[cfg(any(test, target_family = "windows"))]
pub fn paths_equal_ignore_case(a: &Path, b: &Path) -> bool {
    let (mut a, mut b) = (a.components(), b.components());
    loop {
        match (a.next(), b.next()) {
            (None, None) => return true,
            (Some(a), Some(b)) if components_equal_ignore_case(a, b) => {}
            _ => return false,
        }
    }
}

#[cfg(test)]
mod normalize_root_tests {
    use std::path::{Path, PathBuf};

    use super::{normalize_windows_root, path_starts_with_ignore_case, paths_equal_ignore_case};

    #[test]
    fn ignore_case_comparison_works_per_component() {
        assert!(paths_equal_ignore_case(
            Path::new("/Data/Skip Me"),
            Path::new("/data/SKIP ME")
        ));
        assert!(!paths_equal_ignore_case(Path::new("/data/a"), Path::new("/data/a/b")));
        assert!(path_starts_with_ignore_case(
            Path::new("/Data/Skip Me/x.bin"),
            Path::new("/DATA/skip me")
        ));
        assert!(!path_starts_with_ignore_case(
            Path::new("/data/skipper"),
            Path::new("/data/skip")
        ));
        assert!(path_starts_with_ignore_case(Path::new("/ÄÖ/x"), Path::new("/äö")));
    }

    #[test]
    fn root_keeps_name_case_and_unifies_drive_and_separators() {
        assert_eq!(
            PathBuf::from("C:\\Data\\Video T"),
            normalize_windows_root("c:/Data/Video T")
        );
        assert_eq!(PathBuf::from("T:\\A"), normalize_windows_root("T:\\A"));
    }

    #[test]
    fn paths_without_a_drive_letter_are_unchanged() {
        assert_eq!(
            PathBuf::from("\\\\Server\\Share"),
            normalize_windows_root("\\\\Server\\Share")
        );
        assert_eq!(PathBuf::from("a/B"), normalize_windows_root("a/B"));
        assert_eq!(PathBuf::from(""), normalize_windows_root(""));
    }
}

#[cfg(test)]
mod display_tests {
    use std::borrow::Cow;

    use super::text_for_display;

    /// Czech letters cut to the low byte of their Unicode number by an old program: č is a carriage return, ě an escape, ď U+000F.
    #[test]
    fn control_characters_are_visible_on_the_screen() {
        for (name, shown) in [
            ("\resky.txt", "\u{FFFD}esky.txt"),
            ("sout\u{1b}~e.txt", "sout\u{FFFD}~e.txt"),
            ("\u{f}abel.txt", "\u{FFFD}abel.txt"),
            ("new\nline\tand tab", "new\u{FFFD}line\u{FFFD}and tab"),
        ] {
            assert_eq!(text_for_display(name), shown);
        }
        assert!(matches!(text_for_display("soutěže 日本 😀.txt"), Cow::Borrowed(_)));
    }
}
