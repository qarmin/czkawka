//! The PNG cache of thumbnails on disk, the file is named after the path, the modification time and the size.

use std::{
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use czkawka_core::common::{
    config_cache_path::get_config_cache_path,
    image::{ImgResizeOptions, LoadedImage, decode_png_as_rgba, encode_rgba_as_png, load_image_from_path},
    path_utils::text_to_path,
};
use xxhash_rust::xxh3::Xxh3;

/// The longer side of a cached thumbnail, in pixels.
pub const SIDE: u32 = 256;
const FOLDER: &str = "img_thumbnails";
const MAX_AGE: Duration = Duration::from_hours(720);

/// A decoded thumbnail: RGBA bytes with the size.
pub type Pixels = (Vec<u8>, u32, u32);

pub fn folder() -> Option<PathBuf> {
    get_config_cache_path().map(|paths| paths.cache_folder.join(FOLDER))
}

fn key(path: &str, modified_secs: u64, size: u64) -> String {
    let mut hasher = Xxh3::new();
    path.hash(&mut hasher);
    modified_secs.hash(&mut hasher);
    size.hash(&mut hasher);
    format!("{:016x}.png", hasher.finish())
}

fn file_key(path: &str) -> String {
    let (modified, size) = fs::metadata(text_to_path(path)).map_or((0, 0), |meta| {
        let secs = meta
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |since| since.as_secs());
        (secs, meta.len())
    });
    key(path, modified, size)
}

/// The thumbnail of `path` of at most [`SIDE`] pixels: read from the cache folder or decoded and stored there when the picture is big enough to be worth it.
pub fn load(path: &str) -> Option<Pixels> {
    let cached = folder().map(|folder| folder.join(file_key(path)));
    if let Some(file) = &cached
        && let Ok(bytes) = fs::read(file)
        && let Ok(pixels) = decode_png_as_rgba(&bytes)
    {
        let _ = fs::File::options()
            .write(true)
            .open(file)
            .and_then(|handle| handle.set_modified(SystemTime::now()));
        return Some(pixels);
    }
    let LoadedImage {
        image,
        original_width,
        original_height,
    } = load_image_from_path(
        text_to_path(path),
        Some(ImgResizeOptions {
            max_width: SIDE,
            max_height: SIDE,
        }),
    )
    .ok()?;
    let (width, height) = (image.width(), image.height());
    let rgba = image.into_rgba8();
    if let Some(file) = cached
        && (original_width >= SIDE || original_height >= SIDE)
    {
        store(&file, &rgba, width, height);
    }
    Some((rgba, width, height))
}

fn store(file: &Path, rgba: &[u8], width: u32, height: u32) {
    let Some(parent) = file.parent() else {
        return;
    };
    let temporary = file.with_extension("tmp");
    let written = fs::create_dir_all(parent)
        .map_err(|error| error.to_string())
        .and_then(|()| encode_rgba_as_png(rgba.to_vec(), width, height))
        .and_then(|png| fs::write(&temporary, png).map_err(|error| error.to_string()));
    if written.is_ok() {
        let _ = fs::rename(&temporary, file);
    } else {
        let _ = fs::remove_file(&temporary);
    }
}

/// The bytes the cached thumbnails take.
pub fn size() -> u64 {
    folder().map_or(0, |folder| crate::cache::folder_size(&folder))
}

/// Deletes every cached thumbnail.
pub fn clear() {
    if let Some(folder) = folder() {
        let _ = fs::remove_dir_all(folder);
    }
}

/// Deletes the thumbnails that were not used for 30 days.
pub fn remove_old() {
    let Some(entries) = folder().and_then(|folder| fs::read_dir(folder).ok()) else {
        return;
    };
    let cutoff = SystemTime::now().checked_sub(MAX_AGE).unwrap_or(UNIX_EPOCH);
    for entry in entries.flatten() {
        if entry
            .metadata()
            .and_then(|meta| meta.modified())
            .is_ok_and(|time| time < cutoff)
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_depends_on_path_time_and_size() {
        let base = key("/a.jpg", 1, 2);
        assert_eq!(base, key("/a.jpg", 1, 2));
        assert_ne!(base, key("/b.jpg", 1, 2));
        assert_ne!(base, key("/a.jpg", 2, 2));
        assert_ne!(base, key("/a.jpg", 1, 3));
        assert_eq!(base.len(), 16 + ".png".len());
    }

    #[test]
    fn a_stored_thumbnail_reads_back() {
        let folder = std::env::temp_dir().join(format!("cedinia_thumb_cache_{}", std::process::id()));
        let file = folder.join("x.png");
        store(&file, &[7u8; 4 * 3 * 2], 3, 2);
        let (rgba, width, height) = decode_png_as_rgba(&fs::read(&file).unwrap()).unwrap();
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!((width, height, rgba.len()), (3, 2, 24));
    }
}
