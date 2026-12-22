//! The cache of `czkawka_core` (hashes of files and images): its size and clearing it, for the info tab.

use std::{fs, io, path::Path};

use czkawka_core::common::config_cache_path::get_config_cache_path;

use crate::{Msg, thumb_cache};

pub(crate) fn folder_size(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(meta) if meta.is_dir() => folder_size(&entry.path()),
            Ok(meta) => meta.len(),
            Err(_) => 0,
        })
        .sum()
}

/// The bytes the cache takes; 0 when the application has no cache folder.
pub fn size() -> u64 {
    get_config_cache_path().map_or(0, |paths| folder_size(&paths.cache_folder))
}

/// The sizes the cache screen shows, measured off the UI thread.
pub fn measure() -> Msg {
    Msg::CacheSize {
        thumbnails: thumb_cache::size(),
        app: size(),
    }
}

/// The folder the cache lives in, when the application has one.
pub fn folder() -> Option<String> {
    get_config_cache_path().map(|paths| paths.cache_folder.to_string_lossy().into_owned())
}

/// Deletes the files of the cache folder and keeps the folder.
pub fn clear() -> io::Result<()> {
    let Some(paths) = get_config_cache_path() else {
        return Ok(());
    };
    for entry in fs::read_dir(&paths.cache_folder)?.flatten() {
        let path = entry.path();
        if entry.metadata()?.is_dir() {
            fs::remove_dir_all(path)?;
        } else {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_of_a_folder_counts_its_nested_files() {
        let folder = std::env::temp_dir().join(format!("cedinia_cache_{}", std::process::id()));
        fs::create_dir_all(folder.join("nested")).unwrap();
        fs::write(folder.join("a"), [0u8; 10]).unwrap();
        fs::write(folder.join("nested").join("b"), [0u8; 5]).unwrap();
        let size = folder_size(&folder);
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(size, 15);
    }
}
