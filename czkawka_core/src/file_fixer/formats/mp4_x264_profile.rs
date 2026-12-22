//! Parameter sets rebuilt from the options x264 states in its own stream.
//!
//! x264 derives its sequence and picture parameter sets from a handful of options in a fixed way,
//! so a recording whose index is gone can be decoded without any reference. What the options do
//! not give is the picture size and the initial quantiser (rate control chooses it), which the
//! caller searches.

use super::{
    mp4_picture_size::PictureSize,
    mp4_profile::{Profile, VideoCodec},
    mp4_scan::BitReader,
    mp4_sps::unescape,
    mp4_variants::{BitWriter, ListSizes, PictureSet, escape},
    mp4_x264::EncoderSettings,
};

const SPS_HEADER: u8 = 0x67;
const PPS_HEADER: u8 = 0x68;
const PROFILE_BASELINE: u8 = 66;
const PROFILE_MAIN: u8 = 77;
const PROFILE_HIGH: u8 = 100;
/// Level 5.1: the level only bounds buffering, which the stream's own restrictions override.
const LEVEL_IDC: u8 = 51;
const MACROBLOCK: u32 = 16;
const CHROMA_420: u32 = 1;
const MIN_LOG2_BITS: u32 = 4;
const MAX_LOG2_BITS: u32 = 16;
const HEADER_BYTES: usize = 8;
const NAL_TYPE_MASK: u8 = 0x1F;
const NAL_REF_IDC_MASK: u8 = 0x60;
const IDR_NAL_TYPE: u8 = 5;
const I_SLICE: u32 = 2;
const ALL_I_SLICES: u32 = 7;
const MIN_KEYFRAME_LENGTH: usize = 512;
const MAX_KEYFRAME_LENGTH: usize = 16 << 20;
const POC_TYPE_LSB: u32 = 0;
const POC_TYPE_FRAME_NUM: u32 = 2;
const MAX_REFERENCE_FRAMES: u32 = 16;
const PYRAMID_REFERENCE_FRAMES: u32 = 4;
const MV_LENGTH_LOG2: u32 = 15;
const WEIGHTED_BIPRED_IMPLICIT: u32 = 2;
const DEFAULT_FRAME_RATE: f64 = 30.0;
const DEFAULT_SAMPLE_CEILING: u32 = 1 << 20;
const QP_BASE: i32 = 26;
/// Crop units for 4:2:0 progressive video.
const CROP_UNIT: u32 = 2;

/// Reorder depth x264 declares for its B-frame settings.
fn reorder_frames(settings: &EncoderSettings) -> u32 {
    match (settings.b_frames.unwrap_or(0), settings.b_pyramid.unwrap_or(0)) {
        (0, _) => 0,
        (_, 0) => 1,
        _ => 2,
    }
}

fn reference_frames(settings: &EncoderSettings) -> u32 {
    let pyramid = if settings.b_pyramid.unwrap_or(0) > 0 {
        PYRAMID_REFERENCE_FRAMES
    } else {
        1
    };
    settings
        .reference_frames
        .unwrap_or(1)
        .max(1 + reorder_frames(settings))
        .max(pyramid)
        .min(MAX_REFERENCE_FRAMES)
}

/// Bits of `frame_num`, which x264 widens with the reference count, so they are read off the
/// first keyframe instead: its `frame_num` is zero and the `idr_pic_id` that follows it starts
/// with a one, so the zeros between the parameter set id and that one are the field's width.
pub fn frame_num_bits_of_first_keyframe(media: &[u8]) -> Option<u32> {
    (0..media.len().saturating_sub(HEADER_BYTES)).find_map(|offset| {
        let length = u32::from_be_bytes(media.get(offset..offset + 4)?.try_into().ok()?) as usize;
        let header = media.get(offset + 4..offset + 4 + HEADER_BYTES)?;
        let first = *header.first()?;
        let plausible = first & NAL_TYPE_MASK == IDR_NAL_TYPE
            && first & NAL_REF_IDC_MASK != 0
            && (MIN_KEYFRAME_LENGTH..=MAX_KEYFRAME_LENGTH).contains(&length)
            && offset + 4 + length <= media.len();
        plausible.then(|| idr_frame_num_bits(header)).flatten()
    })
}

fn idr_frame_num_bits(header: &[u8]) -> Option<u32> {
    let rbsp = unescape(header.get(1..)?);
    let mut reader = BitReader::new(&rbsp);
    if reader.unsigned_exp_golomb()? != 0
        || !matches!(reader.unsigned_exp_golomb()?, I_SLICE | ALL_I_SLICES)
        || reader.unsigned_exp_golomb()? != 0
    {
        return None;
    }
    let mut zeros = 0;
    while reader.bit()? == 0 {
        zeros += 1;
    }
    (MIN_LOG2_BITS..=MAX_LOG2_BITS).contains(&zeros).then_some(zeros)
}

/// Bits of `pic_order_cnt_lsb` x264 needs, `None` when it uses picture order type 2.
fn poc_bits(settings: &EncoderSettings) -> Option<u32> {
    let b_frames = settings.b_frames.unwrap_or(0);
    if b_frames == 0 {
        return None;
    }
    let pyramid = u32::from(settings.b_pyramid.unwrap_or(0) > 0) + 1;
    let max_delta = (b_frames + 2) * pyramid * 2;
    let mut bits = MIN_LOG2_BITS;
    while (1u32 << bits) <= max_delta * 2 {
        bits += 1;
    }
    Some(bits)
}

fn profile_idc(settings: &EncoderSettings) -> u8 {
    if settings.transform_8x8 == Some(true) {
        PROFILE_HIGH
    } else if settings.cabac == Some(true)
        || settings.b_frames.unwrap_or(0) > 0
        || settings.weighted_prediction == Some(true)
    {
        PROFILE_MAIN
    } else {
        PROFILE_BASELINE
    }
}

fn sequence_set(settings: &EncoderSettings, size: PictureSize, frame_num_bits: u32) -> Option<Vec<u8>> {
    let profile = profile_idc(settings);
    let (width_mbs, height_mbs) = (size.width.div_ceil(MACROBLOCK), size.height.div_ceil(MACROBLOCK));
    let (crop_x, crop_y) = (
        width_mbs * MACROBLOCK - size.width,
        height_mbs * MACROBLOCK - size.height,
    );
    if crop_x % CROP_UNIT != 0 || crop_y % CROP_UNIT != 0 {
        return None;
    }
    let mut writer = BitWriter::default();
    for byte in [profile, 0, LEVEL_IDC] {
        (0..8).rev().for_each(|bit| writer.bit(byte >> bit & 1 == 1));
    }
    writer.unsigned_exp_golomb(0);
    if profile == PROFILE_HIGH {
        writer.unsigned_exp_golomb(CHROMA_420);
        writer.unsigned_exp_golomb(0);
        writer.unsigned_exp_golomb(0);
        writer.bit(false);
        writer.bit(false);
    }
    writer.unsigned_exp_golomb(frame_num_bits.saturating_sub(MIN_LOG2_BITS));
    match poc_bits(settings) {
        Some(bits) => {
            writer.unsigned_exp_golomb(POC_TYPE_LSB);
            writer.unsigned_exp_golomb(bits - MIN_LOG2_BITS);
        }
        None => writer.unsigned_exp_golomb(POC_TYPE_FRAME_NUM),
    }
    let references = reference_frames(settings);
    writer.unsigned_exp_golomb(references);
    writer.bit(false);
    writer.unsigned_exp_golomb(width_mbs - 1);
    writer.unsigned_exp_golomb(height_mbs - 1);
    writer.bit(true);
    writer.bit(true);
    let cropped = crop_x > 0 || crop_y > 0;
    writer.bit(cropped);
    if cropped {
        for edge in [0, crop_x / CROP_UNIT, 0, crop_y / CROP_UNIT] {
            writer.unsigned_exp_golomb(edge);
        }
    }
    writer.bit(true);
    for _ in 0..8 {
        writer.bit(false);
    }
    writer.bit(true);
    writer.bit(true);
    writer.unsigned_exp_golomb(0);
    writer.unsigned_exp_golomb(0);
    writer.unsigned_exp_golomb(MV_LENGTH_LOG2);
    writer.unsigned_exp_golomb(MV_LENGTH_LOG2);
    writer.unsigned_exp_golomb(reorder_frames(settings));
    writer.unsigned_exp_golomb(references);
    writer.bit(true);

    let mut unit = vec![SPS_HEADER];
    unit.extend(escape(&writer.bytes));
    Some(unit)
}

fn picture_set(settings: &EncoderSettings, init_qp: i32) -> PictureSet {
    let chroma_qp_offset = settings.chroma_qp_offset.unwrap_or(0);
    PictureSet {
        id: 0,
        sequence_id: 0,
        cabac: settings.cabac.unwrap_or(false),
        bottom_field_order_present: false,
        lists: ListSizes {
            list0: settings.reference_frames.unwrap_or(1).max(1),
            list1: 1,
        },
        weighted_prediction: settings.weighted_prediction.unwrap_or(false),
        weighted_bipred_idc: if settings.weighted_bipred == Some(true) {
            WEIGHTED_BIPRED_IMPLICIT
        } else {
            0
        },
        init_qp_minus26: init_qp - QP_BASE,
        init_qs_minus26: 0,
        chroma_qp_offset,
        deblocking_control_present: true,
        constrained_intra: settings.constrained_intra.unwrap_or(false),
        redundant_pic_cnt_present: false,
        high_profile: (profile_idc(settings) == PROFILE_HIGH).then_some((true, chroma_qp_offset)),
    }
}

/// A profile for a progressive 4:2:0 x264 stream of the given size, `None` when the options are
/// incomplete or describe interlaced video.
pub fn profile_for(
    settings: &EncoderSettings,
    size: PictureSize,
    init_qp: i32,
    frame_num_bits: u32,
) -> Option<Profile> {
    if settings.interlaced != Some(false) || settings.cabac.is_none() || settings.transform_8x8.is_none() {
        return None;
    }
    Some(Profile {
        codec: VideoCodec::H264,
        video_parameter_sets: Vec::new(),
        sequence_parameter_sets: vec![sequence_set(settings, size, frame_num_bits)?],
        picture_parameter_sets: vec![picture_set(settings, init_qp).to_unit(PPS_HEADER)],
        picture_parameter_set_ids: vec![0],
        max_sample_size: DEFAULT_SAMPLE_CEILING,
        frame_rate: DEFAULT_FRAME_RATE,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file_fixer::formats::{mp4_picture_size, mp4_sps, mp4_variants};

    const MEDIUM_PRESET: &[u8] = b"x264 - core 165 - H.264/MPEG-4 AVC codec - options: cabac=1 ref=4 8x8dct=1 chroma_qp_offset=-2 interlaced=0 bframes=3 b_pyramid=2 weightb=1 weightp=2 constrained_intra=0\0";

    fn settings() -> EncoderSettings {
        crate::file_fixer::formats::mp4_x264::parse(MEDIUM_PRESET).expect("x264 options")
    }

    #[test]
    fn the_sets_follow_what_x264_writes_for_these_options() {
        let profile = profile_for(
            &settings(),
            PictureSize {
                width: 1920,
                height: 1080,
            },
            26,
            4,
        )
        .expect("a profile");
        let sps = &profile.sequence_parameter_sets[0];
        let layout = mp4_variants::layout_of(sps).expect("readable layout");

        assert_eq!(layout.frame_num_bits, 4);
        assert_eq!(layout.order, mp4_variants::OrderCoding::Lsb(6));
        assert_eq!(layout.max_reference_frames, 4);
        assert_eq!(
            mp4_picture_size::size_of(sps),
            Some(PictureSize {
                width: 1920,
                height: 1080
            })
        );
        assert!(mp4_sps::h264_sequence(sps).is_some());
    }

    #[test]
    fn the_picture_set_carries_the_stated_options() {
        let profile = profile_for(
            &settings(),
            PictureSize {
                width: 1280,
                height: 720,
            },
            30,
            4,
        )
        .expect("a profile");
        let set = PictureSet::parse(&profile.picture_parameter_sets[0]).expect("readable");

        assert!(set.cabac && set.weighted_prediction);
        assert_eq!((set.lists.list0, set.init_qp_minus26, set.chroma_qp_offset), (4, 4, -2));
        assert_eq!(set.high_profile, Some((true, -2)));
    }

    #[test]
    fn incomplete_or_interlaced_options_give_no_profile() {
        let size = PictureSize {
            width: 640,
            height: 480,
        };
        assert!(profile_for(&EncoderSettings::default(), size, 26, 4).is_none());
        let interlaced = EncoderSettings {
            interlaced: Some(true),
            ..settings()
        };
        assert!(profile_for(&interlaced, size, 26, 4).is_none());
    }

    #[test]
    fn the_frame_num_width_is_read_from_the_first_keyframe() {
        // A 1024-byte length, then an IDR slice header: first_mb 0, slice_type 7, pps 0, six zero
        // bits of frame_num, idr_pic_id 0.
        let mut media = vec![0, 0, 0x04, 0x00, 0x65, 0x88, 0x81, 0xc0];
        media.extend(vec![0xaa; 2048]);
        assert_eq!(frame_num_bits_of_first_keyframe(&media), Some(6));
    }

    #[test]
    fn without_b_frames_the_order_is_carried_by_frame_num() {
        let plain = EncoderSettings {
            b_frames: Some(0),
            ..settings()
        };
        assert_eq!(poc_bits(&plain), None);
        assert_eq!(poc_bits(&settings()), Some(6));
    }
}
