#[cfg(target_family = "unix")]
use std::fs::File;
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use rayon::prelude::*;

use super::DiskOrderItem;

/// Ordering key: device first, then physical offset when known, then inode, then unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct LocationKey {
    device: u64,
    position: Position,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(
    not(target_family = "unix"),
    expect(dead_code, reason = "locations are only known on Unix")
)]
enum Position {
    Physical(u64),
    Inode(u64),
    Unknown,
}

const UNKNOWN_LOCATION: LocationKey = LocationKey {
    device: u64::MAX,
    position: Position::Unknown,
};

#[cfg(not(target_family = "unix"))]
pub(super) fn location_key(_path: &Path) -> LocationKey {
    UNKNOWN_LOCATION // path order is kept by the tie-breaker
}

#[cfg(target_family = "unix")]
pub(super) fn location_key(path: &Path) -> LocationKey {
    let Ok(file) = File::open(path) else {
        return UNKNOWN_LOCATION;
    };
    let (device, inode) = device_and_inode(&file);
    let position =
        physical_offset(&file).map_or_else(|| inode.map_or(Position::Unknown, Position::Inode), Position::Physical);
    LocationKey {
        device: device.unwrap_or(u64::MAX),
        position,
    }
}

#[cfg(target_family = "unix")]
fn device_and_inode(file: &File) -> (Option<u64>, Option<u64>) {
    use std::os::unix::fs::MetadataExt;
    file.metadata()
        .map_or((None, None), |meta| (Some(meta.dev()), Some(meta.ino())))
}

/// Physical address of the first extent (filesystem-logical on btrfs).
#[cfg(target_os = "linux")]
fn physical_offset(file: &File) -> Option<u64> {
    use std::os::fd::AsRawFd;

    // struct fiemap followed by exactly one struct fiemap_extent (linux/fiemap.h)
    #[repr(C)]
    #[derive(Default)]
    struct FiemapExtent {
        fe_logical: u64,
        fe_physical: u64,
        fe_length: u64,
        fe_reserved64: [u64; 2],
        fe_flags: u32,
        fe_reserved: [u32; 3],
    }
    #[repr(C)]
    #[derive(Default)]
    struct FiemapOneExtent {
        fm_start: u64,
        fm_length: u64,
        fm_flags: u32,
        fm_mapped_extents: u32,
        fm_extent_count: u32,
        fm_reserved: u32,
        extent: FiemapExtent,
    }
    const _: () = assert!(size_of::<FiemapExtent>() == 56);
    const _: () = assert!(size_of::<FiemapOneExtent>() == 32 + 56);

    // _IOWR('f', 11, struct fiemap); the request type differs between glibc and musl
    const FS_IOC_FIEMAP: u32 = 0xC020_660B;
    const FIEMAP_EXTENT_UNKNOWN: u32 = 0x0000_0002;
    const FIEMAP_EXTENT_DATA_INLINE: u32 = 0x0000_0200;

    let mut request = FiemapOneExtent {
        fm_length: u64::MAX,
        fm_extent_count: 1,
        ..Default::default()
    };
    // SAFETY: `request` is a repr(C) `struct fiemap` with room for the single extent announced in
    // fm_extent_count, it outlives the call, and the fd is valid while `file` is borrowed.
    let rc = unsafe { libc::ioctl(file.as_raw_fd(), FS_IOC_FIEMAP as _, &raw mut request) };
    let flags = request.extent.fe_flags;
    if rc != 0 || request.fm_mapped_extents == 0 || flags & (FIEMAP_EXTENT_UNKNOWN | FIEMAP_EXTENT_DATA_INLINE) != 0 {
        return None;
    }
    Some(request.extent.fe_physical)
}

#[cfg(all(target_family = "unix", not(target_os = "linux")))]
fn physical_offset(_file: &File) -> Option<u64> {
    None
}

/// Sorts by on-disk location. Returns `None` when stopped.
pub(super) fn sort_by_disk_location<T: DiskOrderItem>(items: Vec<T>, stop_flag: &AtomicBool) -> Option<Vec<T>> {
    let mut keyed: Vec<(LocationKey, T)> = items
        .into_par_iter()
        .map(|item| {
            if stop_flag.load(Ordering::Relaxed) {
                return None;
            }
            Some((location_key(item.disk_order_path()), item))
        })
        .while_some()
        .collect();
    if stop_flag.load(Ordering::Relaxed) {
        return None;
    }
    keyed.par_sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.disk_order_path().cmp(b.1.disk_order_path()))
    });
    Some(keyed.into_iter().map(|(_, item)| item).collect())
}
