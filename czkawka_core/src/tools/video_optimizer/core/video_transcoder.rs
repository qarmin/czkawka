use std::{
    path::Path,
    sync::{Arc, atomic::AtomicBool},
};

use vidia::{
    Cancel, Control, Existing, MappedFile,
    encode::NoiseFilter,
    pictures::{Crop, PictureSize},
    transcode::{Outcome, TranscodeOptions, transcode},
};

use crate::{
    flc,
    tools::video_optimizer::{NoiseReductionMethod, VideoTranscodeFixParams, quality_from_crf},
};

pub(super) enum TranscodeResult {
    Written,
    NotSmaller,
}

pub(super) fn transcode_params_to_options(
    params: &VideoTranscodeFixParams,
    stop_flag: &Arc<AtomicBool>,
) -> TranscodeOptions {
    let mut options = TranscodeOptions::new(params.codec.to_vidia());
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
    stop_flag: &Arc<AtomicBool>,
) -> TranscodeOptions {
    let mut options = TranscodeOptions::new(codec);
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
