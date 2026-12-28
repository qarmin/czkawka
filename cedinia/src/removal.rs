//! Removing and repairing the checked rows.

use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use czkawka_core::{
    common::fs_ops::rename_without_overwriting,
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
                removed.errors.push(format!("{path}\n  {error}"));
            }
        }
        progress(index + 1, paths.len());
    }
    removed
}

#[cfg(not(target_os = "android"))]
fn remove_one(path: &str) -> Result<(), String> {
    trash::delete(path).map_err(|error| error.to_string())
}

#[cfg(target_os = "android")]
fn remove_one(path: &str) -> Result<(), String> {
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
            Err(error) => fixed.errors.push(format!("{}\n  {error}", row.path)),
        }
        progress(index + 1, rows.len());
    }
    fixed
}

fn fix_one(kind: Fix, row: &Row) -> Result<(), String> {
    let path = Path::new(&row.path);
    match kind {
        Fix::Extension => {
            let stem = path.file_stem().ok_or("the file has no name")?;
            let target = path.with_file_name(format!("{}.{}", stem.to_string_lossy(), row.fix));
            rename_without_overwriting(path, target).map_err(|error| error.to_string())
        }
        Fix::Name => rename_without_overwriting(path, path.with_file_name(&row.fix)).map_err(|error| error.to_string()),
        Fix::ExifTags => {
            let tags = extract_exif_tags_public(path)?;
            clean_exif_tags(&row.path, &tags, true).map(|_| ())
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

    #[test]
    fn repaired_name_never_replaces_another_file() {
        let folder = std::env::temp_dir().join(format!("cedinia_fix_name_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (old, existing) = (folder.join("photo.JPG"), folder.join("fixed.jpg"));
        std::fs::write(&old, "old").unwrap();
        std::fs::write(&existing, "existing").unwrap();
        let mut row = Row::file(
            old.to_string_lossy().into_owned(),
            "photo.JPG".to_owned(),
            String::new(),
        );
        row.fix = "fixed.jpg".to_owned();
        let fixed = fix(Fix::Name, &[row], &AtomicBool::new(false), &|_, _| {});
        let content = std::fs::read_to_string(&existing).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(fixed.errors.len(), 1);
        assert_eq!(content, "existing");
    }
}
