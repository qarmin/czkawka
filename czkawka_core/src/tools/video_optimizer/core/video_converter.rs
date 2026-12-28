use std::{
    ffi::OsStr,
    fs,
    path::Path,
    process::Command,
    sync::{Arc, atomic::AtomicBool},
};

use log::{error, warn};

use crate::{
    common::{ffmpeg_utils::find_vaapi_device, process_utils::run_command_interruptible, video_utils::VideoMetadata},
    flc,
    tools::video_optimizer::{HardwareEncoder, VideoTranscodeEntry, VideoTranscodeFixParams},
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

pub fn process_video<P: AsRef<Path>>(
    stop_flag: &Arc<AtomicBool>,
    video_path: P,
    original_size: u64,
    params: &VideoTranscodeFixParams,
) -> Result<(), String> {
    let video_path = video_path.as_ref();
    let temp_output = video_path.with_extension("czkawka_optimized.mp4");

    if let Some(ref cmd) = params.custom_ffmpeg_command {
        run_custom_command(cmd, video_path, &temp_output, stop_flag)?;
    } else {
        run_standard_command(params, video_path, &temp_output, stop_flag)?;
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
            original = video_path.to_string_lossy(),
            original_size = original_size
        ));
    }

    if params.overwrite_original {
        fs::rename(&temp_output, video_path).map_err(|e| {
            let _ = fs::remove_file(&temp_output);
            flc!(
                "core_failed_to_replace_with_optimized",
                file = video_path.to_string_lossy(),
                reason = e.to_string()
            )
        })?;
    }

    Ok(())
}

fn run_standard_command(
    params: &VideoTranscodeFixParams,
    video_path: &Path,
    temp_output: &Path,
    stop_flag: &Arc<AtomicBool>,
) -> Result<(), String> {
    let mut command = Command::new("ffmpeg");

    // Determine whether to use a hardware encoder or the software codec.
    let hw = params.hardware_encoder;
    let hw_encoder_name = if hw == HardwareEncoder::None {
        None
    } else {
        hw.encoder_name_for_codec(params.codec)
    };

    if hw != HardwareEncoder::None && hw_encoder_name.is_none() {
        warn!(
            "Hardware encoder '{}' does not support codec '{}', falling back to software encoder",
            hw.as_config_name(),
            params.codec.as_ffprobe_codec_name()
        );
    }

    // VAAPI requires the render device to be declared before the input file.
    let using_vaapi = hw == HardwareEncoder::Vaapi && hw_encoder_name.is_some();
    if using_vaapi {
        let device = find_vaapi_device().ok_or_else(|| "No VAAPI render device found in /dev/dri/".to_string())?;
        command.arg("-vaapi_device").arg(device);
    }

    command.arg("-i").arg(video_path).arg("-nostdin");

    if let Some(hw_name) = hw_encoder_name {
        command.arg("-c:v").arg(hw_name);
        command.args(hw.quality_args(params.quality));
    } else {
        command
            .arg("-c:v")
            .arg(params.codec.as_str())
            .arg("-crf")
            .arg(params.quality.to_string());
    }

    let mut filters: Vec<String> = Vec::new();

    let needs_probe = params.max_dimensions.is_some() || params.max_fps.is_some();
    let source_metadata = needs_probe.then(|| VideoMetadata::from_path(video_path).ok()).flatten();

    if let Some((max_width, max_height)) = params.max_dimensions {
        let exceeds_limit = source_metadata
            .as_ref()
            .is_none_or(|m| m.width.is_none_or(|w| w > max_width) || m.height.is_none_or(|h| h > max_height));
        if exceeds_limit {
            filters.push(format!(
                "scale='min({max_width},iw):min({max_height},ih):force_original_aspect_ratio=decrease'"
            ));
        }
    }
    if let Some(nr_filter) = params.noise_reduction.to_ffmpeg_filter(params.noise_reduction_strength) {
        filters.push(nr_filter);
    }
    if let Some(max_fps) = params.max_fps {
        let exceeds_limit = source_metadata
            .as_ref()
            .is_none_or(|m| m.fps.is_none_or(|fps| fps > f64::from(max_fps)));
        if exceeds_limit {
            filters.push(format!("fps={max_fps}"));
        }
    }
    if using_vaapi {
        // Align dimensions to multiples of 16 before hwupload. VAAPI encoders pad
        // the coded picture to 16-aligned boundaries; players that ignore the
        // conformance-window crop signal show the padding as green pixels.
        // Scaling by at most 15 px per axis is imperceptible at typical resolutions.
        filters.push("scale=trunc(iw/16)*16:trunc(ih/16)*16".to_string());
        filters.push("format=nv12,hwupload".to_string());
    }
    if !filters.is_empty() {
        command.arg("-vf").arg(filters.join(","));
    }

    command.arg("-c:a").arg("copy").arg("-y").arg(temp_output);

    let codec_label = hw_encoder_name.unwrap_or_else(|| params.codec.as_ffprobe_codec_name());
    run_ffmpeg_command(command, video_path, codec_label, stop_flag, temp_output)
}

fn run_custom_command(
    cmd: &str,
    video_path: &Path,
    temp_output: &Path,
    stop_flag: &Arc<AtomicBool>,
) -> Result<(), String> {
    if !cmd.split_whitespace().any(|t| t == "{PATH}") {
        return Err(flc!("core_custom_command_missing_path_placeholder"));
    }

    let args: Vec<&OsStr> = cmd
        .split_whitespace()
        .map(|t| {
            if t == "{PATH}" {
                video_path.as_os_str()
            } else {
                OsStr::new(t)
            }
        })
        .collect();

    let Some(first_arg) = args.first() else {
        return Err(flc!("core_custom_command_empty"));
    };
    let Some(next_args) = args.get(1..) else {
        return Err(flc!("core_custom_command_empty"));
    };

    let mut command = Command::new(first_arg);
    command.args(next_args).arg("-y").arg(temp_output);

    run_ffmpeg_command(command, video_path, "custom", stop_flag, temp_output)
}

fn run_ffmpeg_command(
    command: Command,
    video_path: &Path,
    codec_name: &str,
    stop_flag: &Arc<AtomicBool>,
    temp_output: &Path,
) -> Result<(), String> {
    match run_command_interruptible(command, stop_flag) {
        None => {
            let _ = fs::remove_file(temp_output);
            Err(flc!("core_video_processing_stopped_by_user"))
        }
        Some(Err(e)) => {
            let _ = fs::remove_file(temp_output);
            Err(flc!(
                "core_failed_to_process_video",
                file = video_path.to_string_lossy(),
                reason = e
            ))
        }
        Some(Ok(output)) => {
            if !output.status.success() {
                let connected = format!("{} - {}", output.stdout, output.stderr);
                if connected.to_lowercase().contains("unknown encoder") {
                    return Err(flc!(
                        "core_ffmpeg_unknown_encoder",
                        file = video_path.to_string_lossy(),
                        encoder = codec_name
                    ));
                }
                error!(
                    "FFmpeg failed to transcode video \"{}\" with status {}. Stdout: {}, Stderr: {}",
                    video_path.to_string_lossy(),
                    output.status,
                    output.stdout,
                    output.stderr
                );
                let _ = fs::remove_file(temp_output);
                return Err(flc!(
                    "core_ffmpeg_error",
                    file = video_path.to_string_lossy(),
                    code = output.status.to_string(),
                    reason = output.stderr
                ));
            }
            Ok(())
        }
    }
}
