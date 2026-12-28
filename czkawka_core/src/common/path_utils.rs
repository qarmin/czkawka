use std::{
    borrow::Cow,
    cmp::Ordering,
    ffi::OsString,
    path::{Path, PathBuf},
};

use crate::common::items::SingleExcludedItem;

/// Private use characters U+EF80..=U+EFFF stand for the raw bytes 0x80..=0xFF that are not valid UTF-8 (the same range as in `MirBSD`).
#[cfg(unix)]
const ESCAPED_BYTES: std::ops::RangeInclusive<char> = '\u{EF80}'..='\u{EFFF}';
#[cfg(unix)]
const ESCAPE_OFFSET: u32 = 0xEF00;

#[cfg(unix)]
fn needs_escape_handling(text: &str) -> bool {
    // 0xEE is the first UTF-8 byte of every escape character, so ordinary paths need only one byte search
    text.as_bytes().contains(&0xEE) && text.contains(|c| ESCAPED_BYTES.contains(&c))
}

#[cfg(unix)]
fn push_escaped_bytes(text: &mut String, bytes: &[u8]) {
    text.extend(
        bytes
            .iter()
            .filter_map(|byte| char::from_u32(ESCAPE_OFFSET + u32::from(*byte))),
    );
}

/// Text form of a path that [`text_to_path`] turns back into exactly the same path, so different paths never get the same text.
///
/// Valid UTF-8 is borrowed unchanged, so only names with broken encoding cost an allocation. Use it for map keys and
/// everything that is later used to access the file, and `to_string_lossy` only for messages.
/// Outside of Unix it is the same as `to_string_lossy`.
#[cfg(unix)]
pub fn path_to_text<P: AsRef<Path> + ?Sized>(path: &P) -> Cow<'_, str> {
    use std::os::unix::ffi::OsStrExt;

    let path = path.as_ref();
    if let Some(text) = path.to_str()
        && !needs_escape_handling(text)
    {
        return Cow::Borrowed(text);
    }

    let bytes = path.as_os_str().as_bytes();
    let mut text = String::with_capacity(bytes.len() + 16);
    for chunk in bytes.utf8_chunks() {
        for c in chunk.valid().chars() {
            if ESCAPED_BYTES.contains(&c) {
                // Real characters from the escape range are escaped too, otherwise they would be read back as raw bytes
                push_escaped_bytes(&mut text, c.encode_utf8(&mut [0; 4]).as_bytes());
            } else {
                text.push(c);
            }
        }
        push_escaped_bytes(&mut text, chunk.invalid());
    }
    Cow::Owned(text)
}

#[cfg(not(unix))]
pub fn path_to_text<P: AsRef<Path> + ?Sized>(path: &P) -> Cow<'_, str> {
    path.as_ref().to_string_lossy()
}

/// Path described by a text created with [`path_to_text`], also when a few such texts were joined with separators.
#[cfg(unix)]
pub fn text_to_path(text: &str) -> Cow<'_, Path> {
    use std::os::unix::ffi::OsStringExt;

    if !needs_escape_handling(text) {
        return Cow::Borrowed(Path::new(text));
    }

    let mut bytes = Vec::with_capacity(text.len());
    for c in text.chars() {
        if ESCAPED_BYTES.contains(&c) {
            bytes.push((u32::from(c) - ESCAPE_OFFSET) as u8);
        } else {
            bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
        }
    }
    Cow::Owned(PathBuf::from(OsString::from_vec(bytes)))
}

#[cfg(not(unix))]
pub fn text_to_path(text: &str) -> Cow<'_, Path> {
    Cow::Borrowed(Path::new(text))
}

/// Form of a text from [`path_to_text`] to show on the screen: control characters (a carriage return or a new line in a file name
/// would push the rest of it out of its row) and broken bytes are replaced by `\u{FFFD}`. It cannot be turned back into the path.
pub fn text_for_display(text: &str) -> Cow<'_, str> {
    #[cfg(unix)]
    let is_unprintable = |c: char| c.is_control() || ESCAPED_BYTES.contains(&c);
    #[cfg(not(unix))]
    let is_unprintable = |c: char| c.is_control();

    if text.contains(is_unprintable) {
        Cow::Owned(text.replace(is_unprintable, "\u{FFFD}"))
    } else {
        Cow::Borrowed(text)
    }
}

/// For `#[serde(with = "...")]`: serde refuses paths that are not valid UTF-8, which would fail the save of a whole cache or result file.
/// The format of all other paths is the same as the default one.
pub mod serde_path_text {
    use std::path::{Path, PathBuf};

    use serde::{Deserialize, Deserializer, Serializer};

    use super::{path_to_text, text_to_path};

    pub fn serialize<S: Serializer>(path: &Path, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&path_to_text(path))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<PathBuf, D::Error> {
        Ok(text_to_path(&String::deserialize(deserializer)?).into_owned())
    }
}

/// Folder and file name of the path, in the form described in [`path_to_text`].
pub fn split_path(path: &Path) -> (String, String) {
    match (path.parent(), path.file_name()) {
        (Some(dir), Some(file)) => (path_to_text(dir).into_owned(), path_to_text(file).into_owned()),
        (Some(dir), None) => (path_to_text(dir).into_owned(), String::new()),
        (None, _) => (String::new(), String::new()),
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

#[cfg(all(test, unix))]
mod path_text_tests {
    use std::{
        borrow::Cow,
        ffi::OsStr,
        os::unix::ffi::OsStrExt,
        path::{MAIN_SEPARATOR, Path, PathBuf},
    };

    use super::{path_to_text, serde_path_text, split_path, text_for_display, text_to_path};

    fn path(bytes: &[u8]) -> &Path {
        Path::new(OsStr::from_bytes(bytes))
    }

    #[test]
    fn valid_paths_are_borrowed_unchanged() {
        for text in ["", "/", "/home/a.txt", "/kůň/®/日本/😀", "/\u{FFFD}/\u{E000}", "a\nb"] {
            assert!(matches!(path_to_text(Path::new(text)), Cow::Borrowed(t) if t == text));
            assert!(matches!(text_to_path(text), Cow::Borrowed(p) if p == Path::new(text)));
        }
    }

    #[test]
    fn broken_paths_survive_the_round_trip() {
        let mut cases: Vec<Vec<u8>> = (0x80..=0xFF).map(|byte| vec![b'a', byte, b'b']).collect();
        cases.extend([
            b"/tools/Program\xA8 Tool\xAA 1.0".to_vec(),
            b"/dir\xE8/\xC5\x99/x\xFF\xFE".to_vec(),
            b"cut \xE2\x82".to_vec(),
            b"surrogate \xED\xA0\x80".to_vec(),
            "real \u{EF80} and \u{EFFF}".as_bytes().to_vec(),
            [b"\xEE", "\u{EFA8}".as_bytes(), b"\xBE"].concat(),
        ]);
        for bytes in cases {
            assert_eq!(text_to_path(&path_to_text(path(&bytes))).as_os_str().as_bytes(), bytes);
        }
    }

    #[test]
    fn different_paths_have_different_texts() {
        let names: [&[u8]; 5] = [
            b"a\xA8",
            b"a\xA9",
            "a\u{FFFD}".as_bytes(),
            "a\u{EFA8}".as_bytes(),
            "a®".as_bytes(),
        ];
        let texts: std::collections::HashSet<_> = names.iter().map(|name| path_to_text(path(name))).collect();
        assert_eq!(texts.len(), names.len());
    }

    #[test]
    fn unprintable_characters_are_visible_on_the_screen() {
        // Czech letters cut to the low byte of their Unicode number by an old program: č is a carriage return, ě an escape
        for (name, shown) in [
            (
                &b"\resk\xE9 \rten\xED.txt"[..],
                "\u{FFFD}esk\u{FFFD} \u{FFFD}ten\u{FFFD}.txt",
            ),
            (b"X\xCD`E sout\x1B~e.txt", "X\u{FFFD}`E sout\u{FFFD}~e.txt"),
            (b"new\nline\tand tab", "new\u{FFFD}line\u{FFFD}and tab"),
        ] {
            assert_eq!(text_for_display(&path_to_text(path(name))), shown);
        }
        assert!(matches!(text_for_display("soutěže 日本 😀.txt"), Cow::Borrowed(_)));
    }

    #[test]
    fn split_and_joined_path_points_to_the_same_file() {
        let original = path(b"/data/dir\xE8/Program\xA8 1.0");
        let (folder, name) = split_path(original);
        assert_eq!(text_to_path(&format!("{folder}{MAIN_SEPARATOR}{name}")), original);
    }

    #[test]
    fn serialized_path_is_restored_and_valid_one_has_the_default_format() {
        #[derive(serde::Serialize, serde::Deserialize)]
        struct Entry(#[serde(with = "serde_path_text")] PathBuf);

        for original in [path(b"/a/Program\xA8"), Path::new("/a/kůň")] {
            let json = serde_json::to_string(&Entry(original.to_path_buf())).unwrap();
            assert_eq!(serde_json::from_str::<Entry>(&json).unwrap().0, original);
            let binary = bincode::serialize(&Entry(original.to_path_buf())).unwrap();
            assert_eq!(bincode::deserialize::<Entry>(&binary).unwrap().0, original);
        }
        let valid = PathBuf::from("/a/kůň");
        assert_eq!(
            bincode::serialize(&Entry(valid.clone())).unwrap(),
            bincode::serialize(&valid).unwrap()
        );
    }
}
