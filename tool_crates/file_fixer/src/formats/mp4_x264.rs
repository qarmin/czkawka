//! The encoder settings x264 writes into the first SEI message of every stream it produces.
//!
//! A reference from another recording can disagree with the stream about fields that do not change
//! how slices parse, so no decoder complaint reveals them: the chroma quantiser offset wrongly set
//! gives a clean decode with wrong colours. x264 states its own settings in the stream, so for its
//! output the truth is available without any reference.

use super::{
    mp4_profile::{Profile, VideoCodec},
    mp4_variants::PictureSet,
};

const SIGNATURE: &[u8] = b"x264 - core";
const OPTIONS_MARKER: &[u8] = b"options: ";
const CABAC_KEY: &str = "cabac";
const REFERENCE_FRAMES_KEY: &str = "ref";
const WEIGHTED_PREDICTION_KEY: &str = "weightp";
const CHROMA_QP_OFFSET_KEY: &str = "chroma_qp_offset";
const TRANSFORM_8X8_KEY: &str = "8x8dct";
const B_FRAMES_KEY: &str = "bframes";
const B_PYRAMID_KEY: &str = "b_pyramid";
const WEIGHTED_BIPRED_KEY: &str = "weightb";
const INTERLACED_KEY: &str = "interlaced";
const CONSTRAINED_INTRA_KEY: &str = "constrained_intra";
const CONSTANT_RATE_FACTOR_KEY: &str = "crf";
const CONSTANT_QUANTISER_KEY: &str = "qp";

/// The settings that live in the picture parameter set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EncoderSettings {
    pub cabac: Option<bool>,
    /// Becomes the default size of the first reference list.
    pub reference_frames: Option<u32>,
    pub weighted_prediction: Option<bool>,
    pub chroma_qp_offset: Option<i32>,
    pub transform_8x8: Option<bool>,
    pub b_frames: Option<u32>,
    /// 0 none, 1 strict, 2 normal.
    pub b_pyramid: Option<u32>,
    pub weighted_bipred: Option<bool>,
    pub interlaced: Option<bool>,
    pub constrained_intra: Option<bool>,
    /// The constant rate factor or quantiser, which x264 writes as the picture parameter set's initial quantiser.
    pub quantiser: Option<i32>,
}

/// What ffmpeg's libx264 produces at its default preset, for streams that name x264 but had the
/// options string removed.
pub const fn typical_settings() -> EncoderSettings {
    EncoderSettings {
        cabac: Some(true),
        reference_frames: Some(3),
        weighted_prediction: Some(true),
        chroma_qp_offset: Some(-2),
        transform_8x8: Some(true),
        b_frames: Some(3),
        b_pyramid: Some(2),
        weighted_bipred: Some(true),
        interlaced: Some(false),
        constrained_intra: Some(false),
        quantiser: None,
    }
}

/// Whether the payload is x264's message, with or without its options.
pub fn is_x264(payload: &[u8]) -> bool {
    find(payload, SIGNATURE).is_some()
}

/// Reads the options string out of an SEI payload, `None` when it is not x264's.
pub fn parse(payload: &[u8]) -> Option<EncoderSettings> {
    let text = payload.get(find(payload, SIGNATURE)?..)?;
    let options = text.get(find(text, OPTIONS_MARKER)? + OPTIONS_MARKER.len()..)?;
    let options = options.split(|&byte| byte == 0).next()?;
    let options = String::from_utf8_lossy(options);

    let mut settings = EncoderSettings::default();
    for (key, value) in options.split_whitespace().filter_map(|pair| pair.split_once('=')) {
        match key {
            CABAC_KEY => settings.cabac = parse_flag(value),
            REFERENCE_FRAMES_KEY => settings.reference_frames = value.parse().ok().filter(|&count| count > 0),
            WEIGHTED_PREDICTION_KEY => settings.weighted_prediction = value.parse::<u32>().ok().map(|mode| mode > 0),
            CHROMA_QP_OFFSET_KEY => settings.chroma_qp_offset = value.parse().ok(),
            TRANSFORM_8X8_KEY => settings.transform_8x8 = parse_flag(value),
            B_FRAMES_KEY => settings.b_frames = value.parse().ok(),
            B_PYRAMID_KEY => settings.b_pyramid = value.parse().ok(),
            WEIGHTED_BIPRED_KEY => settings.weighted_bipred = parse_flag(value),
            INTERLACED_KEY => settings.interlaced = parse_flag(value),
            CONSTRAINED_INTRA_KEY => settings.constrained_intra = parse_flag(value),
            CONSTANT_RATE_FACTOR_KEY | CONSTANT_QUANTISER_KEY => {
                settings.quantiser = value.parse::<f32>().ok().map(|quantiser| quantiser.round() as i32);
            }
            _ => {}
        }
    }
    Some(settings)
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|window| window == needle)
}

fn parse_flag(value: &str) -> Option<bool> {
    value.parse::<u32>().ok().map(|flag| flag != 0)
}

/// The profile with its first picture parameter set corrected to what the encoder declared,
/// `None` when nothing differs or the set cannot be rewritten.
pub fn aligned(profile: &Profile, settings: EncoderSettings) -> Option<Profile> {
    if profile.codec != VideoCodec::H264 {
        return None;
    }
    let unit = profile.picture_parameter_sets.first()?;
    let declared = PictureSet::parse(unit)?;
    let mut set = declared;
    set.cabac = settings.cabac.unwrap_or(set.cabac);
    set.weighted_prediction = settings.weighted_prediction.unwrap_or(set.weighted_prediction);
    set.lists.list0 = settings.reference_frames.unwrap_or(set.lists.list0);
    if let Some(offset) = settings.chroma_qp_offset {
        set.chroma_qp_offset = offset;
        set.high_profile = set.high_profile.map(|(transform_8x8, _)| (transform_8x8, offset));
    }
    if let (Some(transform_8x8), Some((_, second))) = (settings.transform_8x8, set.high_profile) {
        set.high_profile = Some((transform_8x8, second));
    }
    if set == declared {
        return None;
    }
    let mut adjusted = profile.clone();
    *adjusted.picture_parameter_sets.first_mut()? = set.to_unit(*unit.first()?);
    Some(adjusted)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPTIONS: &[u8] = b"\x05\xff\xffx264 - core 165 - H.264/MPEG-4 AVC codec - options: cabac=1 ref=4 8x8dct=1 chroma_qp_offset=-2 weightp=2 keyint=250\0\x80";

    #[test]
    fn the_options_string_yields_the_picture_level_settings() {
        let settings = parse(OPTIONS).expect("x264 options");
        assert_eq!(settings.cabac, Some(true));
        assert_eq!(settings.reference_frames, Some(4));
        assert_eq!(settings.chroma_qp_offset, Some(-2));
        assert_eq!(settings.weighted_prediction, Some(true));
        assert_eq!(settings.transform_8x8, Some(true));
    }

    #[test]
    fn another_encoders_message_is_ignored() {
        assert_eq!(parse(b"some other vendor's user data options: cabac=1"), None);
    }

    #[test]
    fn the_offset_is_applied_to_both_chroma_fields() {
        let profile = Profile {
            codec: VideoCodec::H264,
            video_parameter_sets: Vec::new(),
            sequence_parameter_sets: Vec::new(),
            picture_parameter_sets: vec![vec![0x68, 0xef, 0xbc, 0xb0]],
            picture_parameter_set_ids: vec![0],
            max_sample_size: 1 << 16,
            frame_rate: 30.0,
        };
        let settings = EncoderSettings {
            chroma_qp_offset: Some(-2),
            ..EncoderSettings::default()
        };
        let adjusted = aligned(&profile, settings).expect("the offset differs");
        let set = PictureSet::parse(&adjusted.picture_parameter_sets[0]).expect("readable");

        assert_eq!((set.chroma_qp_offset, set.high_profile), (-2, Some((true, -2))));
        assert!(aligned(&adjusted, settings).is_none());
    }
}
