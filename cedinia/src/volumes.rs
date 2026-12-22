//! The storage volumes the directories screen offers as one-tap choices.

use std::{fs, path::Path};

use crate::i18n::{ids, tr};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeKind {
    Internal,
    SdCard,
    Other,
}

impl VolumeKind {
    pub fn label(self) -> String {
        match self {
            Self::Internal => tr(ids::VOLUME_INTERNAL_STORAGE),
            Self::SdCard => tr(ids::VOLUME_SD_CARD),
            Self::Other => tr(ids::VOLUME_STORAGE),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Volume {
    pub path: String,
    pub kind: VolumeKind,
}

const MOUNTS: &str = "/proc/mounts";
const REMOVABLE_FILESYSTEMS: [&str; 5] = ["vfat", "exfat", "ntfs", "sdcardfs", "fuse"];
const MOUNT_PREFIXES: [&str; 3] = ["/storage/", "/sdcard", "/mnt/"];
const ANDROID_CANDIDATES: [&str; 8] = [
    "/sdcard",
    "/storage/emulated/0",
    "/storage/emulated/1",
    "/storage/self/primary",
    "/mnt/sdcard",
    "/mnt/extSdCard",
    "/mnt/external_sd",
    "/mnt/media_rw",
];
const INTERNAL_PATHS: [&str; 3] = ["/sdcard", "/storage/self/primary", "/mnt/sdcard"];
const SD_MARKERS: [&str; 5] = ["emulated/1", "extSdCard", "external_sd", "sdcard1", "sdcard2"];

pub fn classify(path: &str) -> VolumeKind {
    if path.contains("emulated/0") || INTERNAL_PATHS.contains(&path) {
        VolumeKind::Internal
    } else if SD_MARKERS.iter().any(|marker| path.contains(marker))
        || path.starts_with("/storage/")
        || path.starts_with("/mnt/media_rw/")
    {
        VolumeKind::SdCard
    } else {
        VolumeKind::Other
    }
}

fn mount_points(table: &str) -> Vec<String> {
    let mut points: Vec<String> = table
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let (device, point, filesystem) = (parts.next()?, parts.next()?, parts.next()?);
            let storage_like = MOUNT_PREFIXES.iter().any(|prefix| point.starts_with(prefix));
            let wanted = REMOVABLE_FILESYSTEMS.contains(&filesystem) || storage_like;
            let anonymous = device == "none" && !point.starts_with("/storage/") && !point.starts_with("/sdcard");
            (wanted && !anonymous).then(|| point.to_owned())
        })
        .collect();
    points.sort();
    points.dedup();
    points
}

/// The readable volumes of this machine, each once (symbolic links to the same place are dropped).
pub fn detect() -> Vec<Volume> {
    let table = fs::read_to_string(MOUNTS).unwrap_or_default();
    let candidates = cfg!(target_os = "android")
        .then_some(ANDROID_CANDIDATES.iter().map(|path| (*path).to_owned()))
        .into_iter()
        .flatten();
    let mut seen = std::collections::HashSet::new();
    mount_points(&table)
        .into_iter()
        .chain(candidates)
        .filter(|path| fs::read_dir(path).is_ok())
        .filter(|path| seen.insert(fs::canonicalize(path).unwrap_or_else(|_| Path::new(path).to_path_buf())))
        .map(|path| Volume {
            kind: classify(&path),
            path,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_paths_are_classified() {
        assert_eq!(classify("/storage/emulated/0"), VolumeKind::Internal);
        assert_eq!(classify("/sdcard"), VolumeKind::Internal);
        assert_eq!(classify("/storage/1234-ABCD"), VolumeKind::SdCard);
        assert_eq!(classify("/mnt/data"), VolumeKind::Other);
    }

    #[test]
    fn the_mount_table_keeps_storage_only() {
        let table = "/dev/sda1 / ext4 rw 0 0\n/dev/sdb1 /media/usb vfat rw 0 0\nnone /mnt/tmp tmpfs rw 0 0\n/dev/x /storage/1234-ABCD sdcardfs rw 0 0\n";
        assert_eq!(mount_points(table), ["/media/usb", "/storage/1234-ABCD"]);
    }
}
