use std::{
    fs, io,
    io::{Error, ErrorKind},
    path::Path,
    sync::{Mutex, PoisonError},
};

use crate::flc;

const MAX_SYMLINK_HARDLINK_ATTEMPTS: u8 = 5;

pub fn check_if_folder_contains_only_empty_folders<P: AsRef<Path>>(path: P) -> Result<(), String> {
    let path = path.as_ref();
    if !path.is_dir() {
        return Err(flc!("core_not_directory_remove", path = path.to_string_lossy()));
    }

    let mut entries_to_check = Vec::new();
    let Ok(initial_entry) = path.read_dir() else {
        return Err(flc!("core_cannot_read_directory", path = path.to_string_lossy()));
    };
    for entry in initial_entry {
        if let Ok(entry) = entry {
            entries_to_check.push(entry);
        } else {
            return Err(flc!(
                "core_cannot_read_entry_from_directory",
                path = path.to_string_lossy()
            ));
        }
    }
    while let Some(entry) = entries_to_check.pop() {
        let Some(file_type) = entry.file_type().ok() else {
            return Err(flc!(
                "core_unknown_directory_entry",
                entry = entry.path().to_string_lossy().to_string(),
                path = path.to_string_lossy()
            ));
        };

        if !file_type.is_dir() {
            return Err(flc!(
                "core_folder_contains_file_inside",
                entry = entry.path().to_string_lossy().to_string(),
                folder = path.to_string_lossy()
            ));
        }
        let Ok(internal_read_dir) = entry.path().read_dir() else {
            return Err(flc!(
                "core_cannot_read_directory",
                path = path.to_string_lossy().to_string()
            ));
        };
        for internal_elements in internal_read_dir {
            if let Ok(internal_element) = internal_elements {
                entries_to_check.push(internal_element);
            } else {
                return Err(flc!(
                    "core_cannot_read_entry_from_directory",
                    path = path.to_string_lossy().to_string()
                ));
            }
        }
    }

    Ok(())
}

/// A wrapper around `trash::delete`. Note that for platforms that do not have native trash support
/// (Android, iOS), this function will always return an [`Error`]. When the `xdg_portal_trash` feature is
/// enabled, the portal-based implementation will only be used on Linux; on other desktop OSes the
/// regular `trash::delete` fallback will be used instead.
pub fn trash_delete<P: AsRef<Path>>(path: P) -> Result<(), String> {
    let path = path.as_ref();

    #[cfg(not(any(
        target_os = "android",
        target_os = "ios",
        all(feature = "xdg_portal_trash", target_os = "linux")
    )))]
    {
        trash::delete(path).map_err(|err| err.to_string())
    }

    #[cfg(all(feature = "xdg_portal_trash", target_os = "linux"))]
    {
        use std::os::fd::AsFd;
        let file = std::fs::OpenOptions::new()
            .write(true)
            .read(true)
            .open(path)
            .map_err(|err| err.to_string())?;

        async_io::block_on(async move {
            ashpd::desktop::trash::trash_file(&file.as_fd())
                .await
                .map_err(|e| e.to_string())
        })?;

        Ok(())
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let _path = path;
        Err("trash is not supported on this platform".to_string())
    }
}

/// Remove the folder if it only contains empty folders/is empty. If `remove_to_trash` is set, the folder
/// will instead be sent to the system's recycle bin/trash equivalent rather than being deleted.
///
/// Note: if used on Android or iOS platforms, ensure `remove_to_trash` is false, as trash is not supported
/// and will always return an [`Error`].
pub fn remove_folder_if_contains_only_empty_folders<P: AsRef<Path>>(
    path: P,
    remove_to_trash: bool,
) -> Result<(), String> {
    check_if_folder_contains_only_empty_folders(&path)?;

    let path = path.as_ref();

    if remove_to_trash {
        trash_delete(path)
            .map_err(|e| format!("Cannot move folder \"{}\" to trash, reason {e}", path.to_string_lossy()))
    } else {
        fs::remove_dir_all(path)
            .map_err(|e| format!("Cannot remove directory \"{}\", reason {e}", path.to_string_lossy()))
    }
}

/// Remove a single file. If `remove_to_trash` is set, the file will instead be sent to the system's
/// recycle bin/trash equivalent rather than being deleted.
///
/// Note: if used on Android or iOS platforms, ensure `remove_to_trash` is false, as trash is not supported
/// and will always return an [`Error`].
pub fn remove_single_file<P: AsRef<Path>>(full_path: P, remove_to_trash: bool) -> Result<(), String> {
    if remove_to_trash {
        if let Err(e) = trash_delete(&full_path) {
            return Err(flc!(
                "core_error_moving_to_trash",
                file = full_path.as_ref().to_string_lossy().to_string(),
                error = e
            ));
        }
    } else {
        if let Err(e) = fs::remove_file(&full_path) {
            return Err(flc!(
                "core_error_removing",
                file = full_path.as_ref().to_string_lossy().to_string(),
                error = e.to_string()
            ));
        }
    }
    Ok(())
}

/// Remove a single folder recursively. If `remove_to_trash` is set, the folder will instead be sent to the system's
/// recycle bin/trash equivalent rather than being deleted.
///
/// Note: if used on Android or iOS platforms, ensure `remove_to_trash` is false, as trash is not supported
/// and will always return an [`Error`].
pub fn remove_single_folder(full_path: &str, remove_to_trash: bool) -> Result<(), String> {
    if remove_to_trash {
        if let Err(e) = trash_delete(full_path) {
            return Err(flc!("core_error_moving_to_trash", file = full_path, error = e));
        }
    } else {
        if let Err(e) = fs::remove_dir_all(full_path) {
            return Err(flc!("core_error_removing", file = full_path, error = e.to_string()));
        }
    }
    Ok(())
}

static RENAME_LOCK: Mutex<()> = Mutex::new(());

/// Renames a file or a folder, but fails with [`ErrorKind::AlreadyExists`] when `dst` exists, while `fs::rename` silently
/// replaces it on Unix. Calls are serialized, so files renamed in parallel to the same name cannot replace each other either.
///
/// Changing only the case of a name works also on case-insensitive file systems.
pub fn rename_without_overwriting<P: AsRef<Path>, Q: AsRef<Path>>(src: P, dst: Q) -> io::Result<()> {
    let (src, dst) = (src.as_ref(), dst.as_ref());
    let _guard = RENAME_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    // Not `exists`, which follows links and so does not see a broken one
    if fs::symlink_metadata(dst).is_ok() && !is_same_entry_in_other_case(src, dst) {
        return Err(Error::new(ErrorKind::AlreadyExists, "target file already exists"));
    }
    fs::rename(src, dst)
}

/// On a case-insensitive file system `dst` "exists" when it is `src` itself, but the folder has no entry spelled like that.
fn is_same_entry_in_other_case(src: &Path, dst: &Path) -> bool {
    let (Some(src_name), Some(dst_name), Some(folder)) = (src.file_name(), dst.file_name(), dst.parent()) else {
        return false;
    };
    src.parent() == Some(folder)
        && src_name.to_string_lossy().to_lowercase() == dst_name.to_string_lossy().to_lowercase()
        && fs::read_dir(folder)
            .is_ok_and(|mut entries| !entries.any(|entry| entry.is_ok_and(|entry| entry.file_name() == dst_name)))
}

// Function to create hardlink, when destination exists
// This is always true in this app, because creating hardlink, to newly created file is pointless
pub fn make_hard_link<P: AsRef<Path>, Q: AsRef<Path>>(src: P, dst: Q) -> io::Result<()> {
    let src = src.as_ref();
    let dst = dst.as_ref();
    let dst_dir = dst.parent().ok_or_else(|| Error::other("No parent"))?;
    let mut temp;
    let mut attempts = MAX_SYMLINK_HARDLINK_ATTEMPTS;
    loop {
        temp = dst_dir.join(format!("{}.czkawka_tmp", rand::random::<u128>()));
        if !temp.exists() {
            break;
        }
        attempts -= 1;
        if attempts == 0 {
            return Err(Error::other("Cannot choose temporary file for hardlink creation"));
        }
    }
    fs::rename(dst, temp.as_path())?;
    match fs::hard_link(src, dst) {
        Ok(()) => {
            fs::remove_file(&temp)?;
            Ok(())
        }
        Err(e) => Err(recover_from_failed_link(&temp, dst, describe_hardlink_error(e, dst))),
    }
}

// After moving the original `dst` aside to `temp`, the hardlink/symlink creation failed. Move the
// original back. If that rollback rename also fails, the original file is now orphaned at `temp`;
// returning only the primary error would hide that (silent data loss, issue #1991), so fold the
// rollback failure and the temp location into the returned error.
fn recover_from_failed_link(temp: &Path, dst: &Path, primary_error: io::Error) -> io::Error {
    let Err(rollback_error) = fs::rename(temp, dst) else {
        return primary_error;
    };
    Error::new(
        primary_error.kind(),
        format!(
            "{primary_error}; original file could not be restored and is now left at \"{}\" (rename back to \"{}\" failed: {rollback_error})",
            temp.to_string_lossy(),
            dst.to_string_lossy()
        ),
    )
}

// rclone/network/FUSE mounts and cross-device targets can't hold a hard link; the bare
// OS error ("Function not implemented") is cryptic, so name the real cause (issue #1975).
fn describe_hardlink_error(e: io::Error, dst: &Path) -> io::Error {
    if matches!(e.kind(), io::ErrorKind::Unsupported | io::ErrorKind::CrossesDevices) {
        let kind = e.kind();
        let message = flc!(
            "core_hardlink_unsupported_filesystem",
            path = dst.to_string_lossy().to_string(),
            reason = e.to_string()
        );
        Error::new(kind, message)
    } else {
        e
    }
}

#[cfg(any(target_family = "unix", target_family = "windows"))]
pub fn make_file_symlink<P: AsRef<Path>, Q: AsRef<Path>>(src: P, dst: Q) -> io::Result<()> {
    let src = src.as_ref();
    let dst = dst.as_ref();
    let dst_dir = dst.parent().ok_or_else(|| Error::other("No parent"))?;
    let mut temp;
    let mut attempts = MAX_SYMLINK_HARDLINK_ATTEMPTS;
    loop {
        temp = dst_dir.join(format!("{}.czkawka_tmp", rand::random::<u128>()));
        if !temp.exists() {
            break;
        }
        attempts -= 1;
        if attempts == 0 {
            return Err(Error::other("Cannot choose temporary file for symlink creation"));
        }
    }
    fs::rename(dst, temp.as_path())?;
    let result: Result<_, _>;
    #[cfg(target_family = "unix")]
    {
        result = std::os::unix::fs::symlink(src, dst);
    }
    #[cfg(target_family = "windows")]
    {
        result = std::os::windows::fs::symlink_file(src, dst);
    }
    match result {
        Ok(()) => {
            fs::remove_file(&temp)?;
            Ok(())
        }
        Err(e) => Err(recover_from_failed_link(&temp, dst, e)),
    }
}

#[cfg(not(any(target_family = "unix", target_family = "windows")))]
pub fn make_file_symlink<P: AsRef<Path>, Q: AsRef<Path>>(src: P, dst: Q) -> io::Result<()> {
    Err(Error::new(
        io::ErrorKind::Other,
        "Soft links are not supported on this platform",
    ))
}

pub fn debug_save_file(path: &str, data: &str) {
    use std::io::Write;
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{data}");
    }
}

#[cfg(test)]
mod tests {
    use rayon::prelude::*;

    use super::*;

    #[test]
    fn rename_never_replaces_an_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("old"), dir.path().join("new"));
        fs::write(&old, "old").unwrap();
        fs::write(&new, "new").unwrap();
        assert_eq!(
            rename_without_overwriting(&old, &new).unwrap_err().kind(),
            ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read_to_string(&old).unwrap(), "old");
        assert_eq!(fs::read_to_string(&new).unwrap(), "new");

        fs::remove_file(&new).unwrap();
        rename_without_overwriting(&old, &new).unwrap();
        assert_eq!(fs::read_to_string(&new).unwrap(), "old");
    }

    #[test]
    fn rename_changes_the_case_of_a_name_but_not_over_another_file() {
        let dir = tempfile::tempdir().unwrap();
        let (upper, lower) = (dir.path().join("photo.JPG"), dir.path().join("photo.jpg"));
        fs::write(&upper, "a").unwrap();
        rename_without_overwriting(&upper, &lower).unwrap();
        let names: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["photo.jpg"]);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn rename_keeps_other_case_broken_link_and_hard_link() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| dir.path().join(name);
        fs::write(path("photo.JPG"), "a").unwrap();
        fs::write(path("photo.jpg"), "b").unwrap();
        std::os::unix::fs::symlink("nowhere", path("link")).unwrap();
        fs::hard_link(path("photo.JPG"), path("PHOTO.JPG")).unwrap();
        for target in ["photo.jpg", "link", "PHOTO.JPG"] {
            let error = rename_without_overwriting(path("photo.JPG"), path(target)).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::AlreadyExists, "{target}");
        }
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 4);
    }

    #[test]
    fn only_one_of_files_renamed_in_parallel_to_the_same_name_wins() {
        let dir = tempfile::tempdir().unwrap();
        let sources: Vec<_> = (0..16).map(|i| dir.path().join(format!("file {i}"))).collect();
        for source in &sources {
            fs::write(source, "x").unwrap();
        }
        let target = dir.path().join("target");
        let renamed = sources
            .par_iter()
            .filter(|source| rename_without_overwriting(source, &target).is_ok())
            .count();
        assert_eq!(renamed, 1);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), sources.len());
    }

    #[test]
    fn describe_hardlink_error_explains_unsupported_filesystem() {
        let raw = Error::new(ErrorKind::Unsupported, "Function not implemented");
        let described = describe_hardlink_error(raw, Path::new("/mnt/rclone/b"));

        assert_eq!(described.kind(), ErrorKind::Unsupported);
        let message = described.to_string();
        assert!(message.contains("/mnt/rclone/b"), "missing path in: {message}");
        assert!(
            message.contains("Function not implemented"),
            "missing original reason in: {message}"
        );
    }

    #[test]
    fn describe_hardlink_error_passes_through_unrelated_errors() {
        let raw = Error::new(ErrorKind::PermissionDenied, "Permission denied");
        let described = describe_hardlink_error(raw, Path::new("/mnt/rclone/b"));

        assert_eq!(described.kind(), ErrorKind::PermissionDenied);
        assert_eq!(described.to_string(), "Permission denied");
    }

    #[test]
    fn recover_from_failed_link_returns_primary_error_when_rollback_succeeds() {
        let dir = tempfile::tempdir().expect("tempdir");
        let temp = dir.path().join("orig.czkawka_tmp");
        let dst = dir.path().join("orig");
        fs::write(&temp, b"original contents").expect("write temp");

        let returned = recover_from_failed_link(&temp, &dst, Error::new(ErrorKind::Unsupported, "hard_link failed"));

        // Rollback succeeded: the original file is back at dst, temp is gone, and the caller sees
        // the unchanged primary error.
        assert_eq!(returned.kind(), ErrorKind::Unsupported);
        assert_eq!(returned.to_string(), "hard_link failed");
        assert_eq!(fs::read(&dst).expect("dst restored"), b"original contents");
        assert!(!temp.exists(), "temp should have been renamed back to dst");
    }

    #[test]
    fn recover_from_failed_link_reports_orphaned_file_when_rollback_fails() {
        let dir = tempfile::tempdir().expect("tempdir");
        // temp does not exist, so the rollback rename fails deterministically on every platform.
        let temp = dir.path().join("orig.czkawka_tmp");
        let dst = dir.path().join("orig");

        let returned = recover_from_failed_link(&temp, &dst, Error::new(ErrorKind::Unsupported, "hard_link failed"));

        assert_eq!(returned.kind(), ErrorKind::Unsupported);
        let message = returned.to_string();
        assert!(
            message.contains("hard_link failed"),
            "missing primary error in: {message}"
        );
        assert!(
            message.contains("orig.czkawka_tmp"),
            "missing orphaned temp path in: {message}"
        );
        assert!(
            message.contains("could not be restored"),
            "missing recovery note in: {message}"
        );
        assert!(!dst.exists(), "dst must not be created when rollback fails");
    }
}
