//! Removing and repairing the checked rows.

use std::sync::atomic::{AtomicBool, Ordering};

use czkawka_core::{
    common::path_utils::{text_for_display, text_to_path},
    tools::exif_remover::core::{clean_exif_tags, extract_exif_tags_public},
};

use crate::data::{Fix, Row};

/// What a removal did: the paths gone and a line for each one that could not be removed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Removed {
    pub done: Vec<String>,
    pub errors: Vec<String>,
}

/// Called after every item with the count of items handled so far and the total.
pub type Progress<'a> = &'a (dyn Fn(usize, usize) + Sync);

/// Moves the paths to the trash on a desktop; Android has no trash that every file manager shares, so there they are deleted for good. Stops before the next item once `stop` is set.
pub fn remove(paths: &[String], stop: &AtomicBool, progress: Progress) -> Removed {
    let mut removed = Removed::default();
    for (index, path) in paths.iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        match remove_one(path) {
            Ok(()) => removed.done.push(path.clone()),
            Err(error) => {
                log::warn!("remove {path}: {error}");
                removed.errors.push(format!("{}\n  {error}", text_for_display(path)));
            }
        }
        progress(index + 1, paths.len());
    }
    removed
}

#[cfg(not(target_os = "android"))]
fn remove_one(path: &str) -> Result<(), String> {
    trash::delete(text_to_path(path)).map_err(|error| error.to_string())
}

#[cfg(target_os = "android")]
fn remove_one(path: &str) -> Result<(), String> {
    let path = &text_to_path(path);
    let is_folder = std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir());
    let result = if is_folder {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    };
    result.map_err(|error| error.to_string())
}

/// Repairs the files instead of deleting them; a repaired file leaves the list (a renamed one is no longer a finding).
pub fn fix(kind: Fix, rows: &[Row], stop: &AtomicBool, progress: Progress) -> Removed {
    let mut fixed = Removed::default();
    for (index, row) in rows.iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if row.fix.is_empty() && matches!(kind, Fix::Extension | Fix::Name) {
            progress(index + 1, rows.len());
            continue;
        }
        match fix_one(kind, row) {
            Ok(()) => fixed.done.push(row.path.clone()),
            Err(error) => fixed.errors.push(format!("{}\n  {error}", text_for_display(&row.path))),
        }
        progress(index + 1, rows.len());
    }
    fixed
}

fn fix_one(kind: Fix, row: &Row) -> Result<(), String> {
    let path = &text_to_path(&row.path);
    match kind {
        Fix::Extension => {
            let stem = path.file_stem().ok_or("the file has no name")?;
            let target = path.with_file_name({
                let mut name = stem.to_os_string();
                name.push(".");
                name.push(&row.fix);
                name
            });
            std::fs::rename(path, target).map_err(|error| error.to_string())
        }
        Fix::Name => std::fs::rename(path, path.with_file_name(text_to_path(&row.fix).as_ref()))
            .map_err(|error| error.to_string()),
        Fix::ExifTags => {
            let tags = extract_exif_tags_public(path)?;
            clean_exif_tags(path, &tags, true).map(|_| ())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[test]
    fn a_stopped_removal_touches_nothing_and_reports_every_handled_item() {
        let paths = vec!["/nonexistent/cedinia_a".to_owned(), "/nonexistent/cedinia_b".to_owned()];
        let seen = Mutex::new(Vec::new());
        let report = |done, total| seen.lock().unwrap().push((done, total));
        let removed = remove(&paths, &AtomicBool::new(false), &report);
        assert_eq!(removed.errors.len(), 2);
        assert_eq!(*seen.lock().unwrap(), vec![(1, 2), (2, 2)]);
        let stopped = remove(&paths, &AtomicBool::new(true), &report);
        assert_eq!(stopped, Removed::default());
        assert_eq!(seen.lock().unwrap().len(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_with_a_broken_name_is_renamed_and_repaired() {
        use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

        use czkawka_core::common::path_to_text;

        let folder = std::env::temp_dir().join(format!("cedinia_broken_name_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = |name: &[u8]| folder.join(OsStr::from_bytes(name));
        std::fs::write(path(b"p\xF8iloha.JPG"), "x").unwrap();
        let text = path_to_text(&path(b"p\xF8iloha.JPG")).into_owned();
        let mut row = Row::file(text, String::new(), String::new());
        row.fix = "png".to_owned();
        let fixed = fix(Fix::Extension, &[row], &AtomicBool::new(false), &|_, _| {});
        assert_eq!(fixed.errors, Vec::<String>::new());
        assert!(path(b"p\xF8iloha.png").exists());

        let text = path_to_text(&path(b"p\xF8iloha.png")).into_owned();
        let renamed = crate::rename::renamed_path(&text, "příloha.png").unwrap();
        assert_eq!(text_to_path(&renamed), path("příloha.png".as_bytes()));
        crate::rename::renamed_path(&text, "p\u{FFFD}iloha 2.png").unwrap_err();
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
