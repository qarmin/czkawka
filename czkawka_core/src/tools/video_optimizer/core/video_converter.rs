use std::{
    fs,
    path::Path,
    sync::{Arc, atomic::AtomicBool},
};

use super::video_transcoder::{TranscodeResult, run_transcode, transcode_params_to_options};
use crate::{
    common::video_utils::VideoMetadata,
    flc,
    tools::video_optimizer::{VideoTranscodeEntry, VideoTranscodeFixParams},
};

pub fn check_video(mut entry: VideoTranscodeEntry) -> VideoTranscodeEntry {
    let metadata = match VideoMetadata::from_path(&entry.path) {
        Ok(metadata) => metadata,
        Err(e) => {
            entry.error = Some(flc!(
                "core_failed_to_get_video_metadata",
                file = entry.path.to_string_lossy(),
                reason = e
            ));
            return entry;
        }
    };

    let Some(current_codec) = metadata.codec.clone() else {
        entry.error = Some(flc!(
            "core_failed_to_get_video_codec",
            file = entry.path.to_string_lossy()
        ));
        return entry;
    };

    let Some(duration) = metadata.duration else {
        entry.error = Some(flc!(
            "core_failed_to_get_video_duration",
            file = entry.path.to_string_lossy()
        ));
        return entry;
    };

    entry.codec = current_codec;
    entry.duration = duration;
    entry.bitrate = metadata.bitrate;
    if let (Some(width), Some(height)) = (metadata.width, metadata.height) {
        entry.width = width;
        entry.height = height;
    } else {
        entry.error = Some(flc!(
            "core_failed_to_get_video_dimensions",
            file = entry.path.to_string_lossy()
        ));
        return entry;
    }

    entry
}

pub fn process_video(
    stop_flag: &Arc<AtomicBool>,
    video_path: &str,
    original_size: u64,
    params: &VideoTranscodeFixParams,
) -> Result<(), String> {
    let temp_output = Path::new(video_path).with_extension("czkawka_optimized.mp4");

    let options = transcode_params_to_options(params, stop_flag);
    match run_transcode(Path::new(video_path), &temp_output, &options)? {
        TranscodeResult::Written => {}
        TranscodeResult::NotSmaller => {
            return Err(flc!("core_optimized_video_not_smaller", file = video_path));
        }
    }

    let metadata = fs::metadata(&temp_output).map_err(|e| {
        let _ = fs::remove_file(&temp_output);
        flc!(
            "core_failed_to_get_metadata_of_optimized_file",
            file = temp_output.to_string_lossy(),
            reason = e.to_string()
        )
    })?;

    let new_size = metadata.len();

    if params.fail_if_not_smaller && new_size >= original_size {
        let _ = fs::remove_file(&temp_output);
        return Err(flc!(
            "core_optimized_file_larger",
            optimized = temp_output.to_string_lossy(),
            new_size = new_size,
            original = video_path,
            original_size = original_size
        ));
    }

    if params.overwrite_original {
        fs::rename(&temp_output, video_path).map_err(|e| {
            let _ = fs::remove_file(&temp_output);
            flc!(
                "core_failed_to_replace_with_optimized",
                file = video_path,
                reason = e.to_string()
            )
        })?;
    }

    Ok(())
}
