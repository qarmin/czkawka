//! Export of the log files of the app to the downloads folder, for the info tab.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use czkawka_core::common::config_cache_path::get_config_cache_path;

const LOG_PREFIX: &str = "cedinia.log";
const EXPORT_FOLDER: &str = "cedinia_logs";

fn downloads_dir() -> Option<PathBuf> {
    if cfg!(target_os = "android") {
        return Some(PathBuf::from("/sdcard/Download"));
    }
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let downloads = home.join("Downloads");
    Some(if downloads.is_dir() { downloads } else { home })
}

/// Copies the non-empty files whose name starts with the log prefix; returns how many were copied.
fn copy_logs(from: &Path, to: &Path) -> io::Result<usize> {
    fs::create_dir_all(to)?;
    let mut copied = 0;
    for entry in fs::read_dir(from)?.flatten() {
        let is_log = entry.file_name().to_string_lossy().starts_with(LOG_PREFIX);
        if is_log
            && entry.metadata().is_ok_and(|meta| meta.len() > 0)
            && fs::copy(entry.path(), to.join(entry.file_name())).is_ok()
        {
            copied += 1;
        }
    }
    Ok(copied)
}

#[cfg(target_os = "android")]
fn dump_logcat(to: &Path) -> bool {
    let Ok(output) = std::process::Command::new("/system/bin/logcat")
        .args(["-d", "-v", "threadtime"])
        .output()
    else {
        return false;
    };
    !output.stdout.is_empty() && fs::write(to.join("cedinia-logcat.txt"), &output.stdout).is_ok()
}

#[cfg(not(target_os = "android"))]
fn dump_logcat(_to: &Path) -> bool {
    false
}

/// Copies the logs to `Downloads/cedinia_logs` and returns that folder.
pub fn export() -> io::Result<String> {
    let not_found = |text: &str| io::Error::new(io::ErrorKind::NotFound, text.to_owned());
    let to = downloads_dir()
        .ok_or_else(|| not_found("no downloads directory"))?
        .join(EXPORT_FOLDER);
    let from = get_config_cache_path().map(|paths| paths.cache_folder);
    let copied = match &from {
        Some(from) => copy_logs(from, &to)?,
        None => 0,
    };
    let exported = copied + usize::from(dump_logcat(&to));
    if exported == 0 {
        return Err(not_found("no log content to export"));
    }
    Ok(to.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_non_empty_log_files_are_copied() {
        let root = std::env::temp_dir().join(format!("cedinia_logs_{}", std::process::id()));
        let from = root.join("from");
        fs::create_dir_all(&from).unwrap();
        fs::write(from.join("cedinia.log"), "line").unwrap();
        fs::write(from.join("cedinia.log.2026"), "line").unwrap();
        fs::write(from.join("cedinia.log.empty"), "").unwrap();
        fs::write(from.join("other.txt"), "line").unwrap();
        let copied = copy_logs(&from, &root.join("to")).unwrap();
        let exists = root.join("to").join("cedinia.log.2026").exists();
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(copied, 2);
        assert!(exists);
    }
}
