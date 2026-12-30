use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use blake3::Hasher;
use imagia::{ColorType, Encode, Image, Subsampling};
use serde::{Deserialize, Serialize};
use vidia::{
    Cancel, Control, Limits, MappedFile,
    pictures::{Accuracy, Moments, PictureOptions, PictureSize, collect},
    probe::Probe,
};

use crate::{
    common::{consts::VIDEO_RESOLUTION_LIMIT, progress_stop_handler::check_if_stop_received},
    flc,
    helpers::long_operation_watcher::run_with_long_operation_warnings,
};

pub const VIDEO_THUMBNAILS_SUBFOLDER: &str = "video_thumbnails";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VideoMetadata {
    pub fps: Option<f64>,
    pub codec: Option<String>,
    pub bitrate: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration: Option<f64>,
}

impl VideoMetadata {
    pub fn from_path(path: &Path) -> Result<Self, String> {
        let read_error = |reason: String| flc!("core_failed_to_read_video_properties", reason = reason);
        let file = MappedFile::open(path).map_err(|e| read_error(e.to_string()))?;
        let probe =
            Probe::measure(&file, Limits::default(), &Control::default()).map_err(|e| read_error(e.to_string()))?;

        let mut metadata = Self {
            duration: probe.duration.map(|d| d.as_secs_f64()),
            ..Self::default()
        };
        let Some(video) = probe.video_properties() else {
            return Ok(metadata);
        };
        if video.width > VIDEO_RESOLUTION_LIMIT {
            return Err(flc!(
                "core_video_width_exceeds_limit",
                width = video.width,
                limit = VIDEO_RESOLUTION_LIMIT
            ));
        }
        if video.height > VIDEO_RESOLUTION_LIMIT {
            return Err(flc!(
                "core_video_height_exceeds_limit",
                height = video.height,
                limit = VIDEO_RESOLUTION_LIMIT
            ));
        }
        metadata.codec = Some(video.codec.to_string());
        metadata.bitrate = video.bitrate;
        metadata.width = Some(video.width);
        metadata.height = Some(video.height);
        metadata.fps = video.frame_rate;
        Ok(metadata)
    }
}

/// Decodes the pictures shown at `timestamps` (seconds) with a single pass over the video, in the order of the timestamps.
pub(crate) fn extract_frames(
    video_path: &Path,
    timestamps: &[f32],
    max_values: Option<(u32, u32)>,
    accuracy: Accuracy,
    stop_flag: &Arc<AtomicBool>,
) -> Result<Vec<Result<Image, String>>, String> {
    let file = MappedFile::open(video_path).map_err(|e| {
        flc!(
            "core_video_file_does_not_exist",
            path = format!("{}: {e}", video_path.to_string_lossy())
        )
    })?;
    let (max_width, max_height) = max_values.unwrap_or((u32::MAX, u32::MAX));
    let options = PictureOptions {
        size: PictureSize::Within {
            width: max_width,
            height: max_height,
        },
        accuracy,
        control: Control::from(Cancel::from_flag(Arc::clone(stop_flag))),
        ..PictureOptions::default()
    };
    let moments = Moments::At(timestamps.iter().map(|&t| Duration::from_secs_f32(t)).collect());
    let key = video_path.to_string_lossy();
    let found = run_with_long_operation_warnings("video_frame_extraction", &key, || collect(&file, &moments, &options))
        .map_err(|e| flc!("core_failed_to_load_image_frame", reason = e.to_string()))?;
    Ok(found
        .into_iter()
        .map(|picture| {
            picture
                .image
                .map_err(|e| flc!("core_failed_to_load_image_frame", reason = e.to_string()))
        })
        .collect())
}

pub(crate) fn extract_frame(
    video_path: &Path,
    timestamp: f32,
    max_values: Option<(u32, u32)>,
    accuracy: Accuracy,
    stop_flag: &Arc<AtomicBool>,
) -> Result<Image, String> {
    extract_frames(video_path, &[timestamp], max_values, accuracy, stop_flag)?
        .into_iter()
        .next()
        .unwrap_or_else(|| Err(flc!("core_failed_to_load_image_frame", reason = "no frame")))
}

fn build_thumbnail_grid(tiles: &[Image], tiles_per_side: usize) -> Result<Image, String> {
    let first = tiles.first().ok_or("No frames to build the thumbnail from")?;
    let (tile_width, tile_height) = (first.width() as usize, first.height() as usize);
    let row_bytes = tile_width * 3;
    let tile_rows = tiles
        .iter()
        .map(|tile| {
            tile.as_u8()
                .map(|samples| samples.chunks_exact(row_bytes).collect::<Vec<_>>())
                .ok_or("Frame is not an 8-bit image")
        })
        .collect::<Result<Vec<_>, _>>()?;

    let mut grid = Vec::with_capacity(row_bytes * tiles_per_side * tile_height * tiles_per_side);
    for tiles_in_row in tile_rows.chunks(tiles_per_side) {
        for y in 0..tile_height {
            for tile in tiles_in_row {
                grid.extend_from_slice(tile.get(y).ok_or("Frame has fewer rows than expected")?);
            }
        }
    }
    Image::from_u8(
        (tile_width * tiles_per_side) as u32,
        (tile_height * tiles_per_side) as u32,
        ColorType::Rgb,
        grid,
    )
    .map_err(|e| e.to_string())
}

fn save_thumbnail(image: &Image, path: &Path) -> Result<(), String> {
    let bytes = image
        .encode(Encode::Jpeg {
            quality: 80,
            subsampling: Subsampling::S420,
        })
        .map_err(|e| e.to_string())?;
    fs::write(path, bytes).map_err(|e| e.to_string())
}

pub fn generate_thumbnail(
    stop_flag: &Arc<AtomicBool>,
    video_path: &Path,
    size: u64,
    modified_date: u64,
    duration: Option<f64>,
    thumbnails_dir: &Path,
    thumbnail_video_percentage_from_start: u8,
    generate_grid_instead_of_single: bool,
    thumbnail_grid_tiles_per_side: u8,
    generate_thumbnails: bool,
) -> Result<Option<PathBuf>, String> {
    let mut hasher = Hasher::new();

    if generate_grid_instead_of_single {
        hasher.update(
            format!(
                "{size}___{modified_date}___{}___GRID_{thumbnail_grid_tiles_per_side}",
                video_path.to_string_lossy()
            )
            .as_bytes(),
        );
    } else {
        hasher.update(
            format!(
                "{thumbnail_video_percentage_from_start}___{size}___{modified_date}___{}___SINGLE",
                video_path.to_string_lossy()
            )
            .as_bytes(),
        );
    }
    let hash = hasher.finalize();
    let thumbnail_filename = format!("{}.jpg", hash.to_hex());
    let thumbnail_path = thumbnails_dir.join(thumbnail_filename);

    if thumbnail_path.exists() {
        let touched = std::fs::File::options()
            .write(true)
            .open(&thumbnail_path)
            .and_then(|f| f.set_modified(std::time::SystemTime::now()));
        if let Err(e) = touched {
            log::trace!("Failed to refresh mtime of {}: {e}", thumbnail_path.display());
        }
        return Ok(Some(thumbnail_path));
    }

    if !generate_thumbnails {
        return Ok(None);
    }

    let seek_time = duration.map_or(5.0, |d| d * (thumbnail_video_percentage_from_start as f64) / 100.0);
    let duration_per_tile_items = duration.map_or(0.5, |d| {
        d / (thumbnail_grid_tiles_per_side * thumbnail_grid_tiles_per_side + 2) as f64
    });

    let max_height = 1080 / thumbnail_grid_tiles_per_side as u32;
    let max_width = 1920 / thumbnail_grid_tiles_per_side as u32;

    if generate_grid_instead_of_single {
        let frame_times = (0..(thumbnail_grid_tiles_per_side * thumbnail_grid_tiles_per_side))
            .map(|i| duration_per_tile_items as f32 * (i + 1) as f32)
            .collect::<Vec<f32>>();
        if check_if_stop_received(stop_flag) {
            return Err(flc!("core_thumbnail_generation_stopped_by_user"));
        }
        let results: Vec<Result<Image, String>> = extract_frames(
            video_path,
            &frame_times,
            Some((max_width, max_height)),
            Accuracy::KeyPicture,
            stop_flag,
        )
        .inspect_err(|_| {
            let _ = fs::write(&thumbnail_path, b"");
        })?;
        let mut imgs = Vec::new();
        for (&ft, result) in frame_times.iter().zip(results) {
            match result {
                Ok(img) => imgs.push(img),
                Err(e) => {
                    let _ = fs::write(&thumbnail_path, b"");
                    return Err(flc!(
                        "core_failed_to_extract_frame",
                        time = ft,
                        file = video_path.to_string_lossy(),
                        reason = e
                    ));
                }
            }
        }
        assert_eq!(
            imgs.len(),
            (thumbnail_grid_tiles_per_side * thumbnail_grid_tiles_per_side) as usize
        );

        let first_img = &imgs
            .first()
            .expect("Cannot be empty here, because at least tiles_size^2 images are extracted");

        if imgs
            .iter()
            .any(|img| img.height() != first_img.height() || img.width() != first_img.width())
        {
            let _ = fs::write(&thumbnail_path, b"");
            return Err(flc!(
                "core_failed_to_generate_thumbnail_frames_different_dimensions",
                file = video_path.to_string_lossy()
            ));
        }
        let new_thumbnail = build_thumbnail_grid(&imgs, thumbnail_grid_tiles_per_side as usize).map_err(|e| {
            flc!(
                "core_failed_to_generate_thumbnail",
                file = video_path.to_string_lossy(),
                reason = e
            )
        })?;

        if let Err(e) = save_thumbnail(&new_thumbnail, &thumbnail_path) {
            let _ = fs::write(&thumbnail_path, b"");
            return Err(flc!(
                "core_failed_to_save_thumbnail",
                file = video_path.to_string_lossy(),
                reason = e
            ));
        }
    } else {
        match extract_frame(
            video_path,
            seek_time as f32,
            Some((max_width, max_height)),
            Accuracy::KeyPicture,
            stop_flag,
        ) {
            Ok(img) => {
                if let Err(e) = save_thumbnail(&img, &thumbnail_path) {
                    let _ = fs::write(&thumbnail_path, b"");
                    return Err(flc!(
                        "core_failed_to_save_thumbnail",
                        file = video_path.to_string_lossy(),
                        reason = e
                    ));
                }
            }
            Err(e) => {
                let _ = fs::write(&thumbnail_path, b"");
                return Err(flc!(
                    "core_failed_to_extract_frame_at_seek_time",
                    time = seek_time,
                    file = video_path.to_string_lossy(),
                    reason = e
                ));
            }
        }
    }
    Ok(Some(thumbnail_path))
}
