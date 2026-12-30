use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, atomic::AtomicBool},
};

use vidia::{
    Cancel, ContainerFormat, Control, Existing, MappedFile, Threads,
    encode::NoiseFilter,
    pictures::{Crop, PictureSize},
    transcode::{Outcome, TranscodeOptions, transcode},
};

use crate::{
    flc,
    tools::video_optimizer::{NoiseReductionMethod, VideoTranscodeFixParams, quality_from_crf},
};

const MATROSKA_EXTENSION: &str = "mkv";

// Shared by all files processed at once, so the number of encoder threads stays bounded by the global pool size.
static THREADS: LazyLock<Threads> = LazyLock::new(|| Threads::new(rayon::current_num_threads()));

pub(super) struct OutputFormat {
    pub container: ContainerFormat,
    pub extension: String,
}

impl OutputFormat {
    // vidia writes only MP4 and Matroska: an MP4 stays one with its extension, everything else becomes Matroska.
    pub fn of_file(video_path: &Path) -> Result<Self, String> {
        let file = MappedFile::open(video_path).map_err(|e| {
            flc!(
                "core_failed_to_process_video",
                file = video_path.to_string_lossy(),
                reason = e.to_string()
            )
        })?;
        Ok(match ContainerFormat::detect(&file) {
            Some(ContainerFormat::Mp4) => Self {
                container: ContainerFormat::Mp4,
                extension: video_path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .map_or_else(|| "mp4".to_string(), str::to_string),
            },
            _ => Self {
                container: ContainerFormat::Matroska,
                extension: MATROSKA_EXTENSION.to_string(),
            },
        })
    }

    pub fn temp_path(&self, video_path: &Path, marker: &str) -> PathBuf {
        video_path.with_extension(format!("{marker}.{}", self.extension))
    }

    pub fn final_path(&self, video_path: &Path) -> PathBuf {
        video_path.with_extension(&self.extension)
    }
}

// The new file may have another extension than the original, which is then removed.
pub(super) fn replace_original(
    temp_output: &Path,
    video_path: &Path,
    format: &OutputFormat,
) -> Result<PathBuf, String> {
    let final_path = format.final_path(video_path);
    let changes_name = final_path != video_path;
    if changes_name && final_path.exists() {
        let _ = fs::remove_file(temp_output);
        return Err(flc!(
            "core_optimized_target_exists",
            file = final_path.to_string_lossy()
        ));
    }
    fs::rename(temp_output, &final_path).map_err(|e| {
        let _ = fs::remove_file(temp_output);
        flc!(
            "core_failed_to_replace_with_optimized",
            file = video_path.to_string_lossy(),
            reason = e.to_string()
        )
    })?;
    if changes_name {
        fs::remove_file(video_path).map_err(|e| {
            flc!(
                "core_failed_to_replace_with_optimized",
                file = video_path.to_string_lossy(),
                reason = e.to_string()
            )
        })?;
    }
    Ok(final_path)
}

pub(super) enum TranscodeResult {
    Written,
    NotSmaller,
}

pub(super) fn transcode_params_to_options(
    params: &VideoTranscodeFixParams,
    container: ContainerFormat,
    stop_flag: &Arc<AtomicBool>,
) -> TranscodeOptions {
    let mut options = TranscodeOptions::new(params.codec.to_vidia());
    options.container = Some(container);
    options.threads = THREADS.clone();
    options.target = quality_from_crf(params.quality).into();
    options.only_smaller = params.fail_if_not_smaller;
    options.verify = params.overwrite_original;
    if let Some((width, height)) = params.max_dimensions {
        options.size = PictureSize::Within { width, height };
    }
    options.max_frame_rate = params.max_fps.map(f64::from);
    options.noise_reduction = match params.noise_reduction {
        NoiseReductionMethod::None => None,
        NoiseReductionMethod::Hqdn3d => {
            Some((params.noise_reduction_strength as f32).clamp(NoiseFilter::LOWEST, NoiseFilter::HIGHEST))
        }
    };
    options.control = Control::from(Cancel::from_flag(Arc::clone(stop_flag)));
    options
}

pub(super) fn crop_options(
    codec: vidia::media::VideoCodec,
    quality: Option<u32>,
    crop: Crop,
    container: ContainerFormat,
    stop_flag: &Arc<AtomicBool>,
) -> TranscodeOptions {
    let mut options = TranscodeOptions::new(codec);
    options.container = Some(container);
    options.threads = THREADS.clone();
    if let Some(quality) = quality {
        options.target = quality_from_crf(quality).into();
    }
    options.crop = Some(crop);
    options.control = Control::from(Cancel::from_flag(Arc::clone(stop_flag)));
    options
}

pub(super) fn run_transcode(
    video_path: &Path,
    temp_output: &Path,
    options: &TranscodeOptions,
) -> Result<TranscodeResult, String> {
    let file = MappedFile::open(video_path).map_err(|e| {
        flc!(
            "core_failed_to_process_video",
            file = video_path.to_string_lossy(),
            reason = e.to_string()
        )
    })?;
    let job = transcode(&file, options).map_err(|e| {
        flc!(
            "core_failed_to_process_video",
            file = video_path.to_string_lossy(),
            reason = e.to_string()
        )
    })?;
    match job.save(temp_output, Existing::Replace, &options.control) {
        Ok(Outcome::Written(_)) => Ok(TranscodeResult::Written),
        Ok(Outcome::NotSmaller) => Ok(TranscodeResult::NotSmaller),
        Err(vidia::Error::Cancelled) => Err(flc!("core_video_processing_stopped_by_user")),
        Err(e) => Err(flc!(
            "core_failed_to_process_video",
            file = video_path.to_string_lossy(),
            reason = e.to_string()
        )),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const MP4_HEADER: &[u8] = b"\0\0\0\x18ftypisom\0\0\0\0isomiso2";
    const AVI_HEADER: &[u8] = b"RIFF\x24\0\0\0AVI LIST\x10\0\0\0hdrlavih\0\0\0\0";

    fn format_of(name: &str, content: &[u8]) -> OutputFormat {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join(name);
        fs::write(&path, content).expect("write");
        OutputFormat::of_file(&path).expect("format")
    }

    #[test]
    fn mp4_keeps_container_and_extension() {
        let format = format_of("a.mov", MP4_HEADER);
        assert_eq!(format.container, ContainerFormat::Mp4);
        assert_eq!(format.extension, "mov");
    }

    #[test]
    fn other_containers_become_matroska() {
        let format = format_of("a.avi", AVI_HEADER);
        assert_eq!(format.container, ContainerFormat::Matroska);
        assert_eq!(format.extension, "mkv");
        assert_eq!(
            format.temp_path(Path::new("dir/a.avi"), "czkawka_optimized"),
            Path::new("dir/a.czkawka_optimized.mkv")
        );
        assert_eq!(format.final_path(Path::new("dir/a.avi")), Path::new("dir/a.mkv"));
    }

    #[test]
    fn replacing_renames_original_and_refuses_existing_target() {
        let dir = tempfile::tempdir().expect("temp dir");
        let original = dir.path().join("a.avi");
        let temp = dir.path().join("a.czkawka_optimized.mkv");
        fs::write(&original, AVI_HEADER).expect("write");
        fs::write(&temp, b"new").expect("write");
        let format = OutputFormat::of_file(&original).expect("format");

        let final_path = replace_original(&temp, &original, &format).expect("replaced");
        assert_eq!(final_path, dir.path().join("a.mkv"));
        assert!(!original.exists() && !temp.exists());

        fs::write(&original, AVI_HEADER).expect("write");
        fs::write(&temp, b"new").expect("write");
        replace_original(&temp, &original, &format).unwrap_err();
        assert!(original.exists() && !temp.exists());
    }
}
