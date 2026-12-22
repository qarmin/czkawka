//! Full H.264 slice header validation against the stream's own parameter sets.
//!
//! The first three fields (`first_mb_in_slice`, `slice_type`, `pic_parameter_set_id`) are not
//! enough to tell a slice from audio that happens to start the same way: measured on a 9 MB
//! recording, a dozen tiny false slices got through and every one of them made the decoder drop
//! the pictures predicted from it. The rest of the header is constrained by fields no random
//! bytes satisfy at once (`frame_num` width, reference list syntax, QP and deblocking ranges).

use super::{
    mp4_profile::Profile,
    mp4_scan::BitReader,
    mp4_sps::{H264Sequence, h264_sequence, unescape},
};

const IDR_NAL_TYPE: u8 = 5;
const MAX_HEADER_BYTES: usize = 96;
const MAX_REF_INDEX: u32 = 31;
const MAX_WEIGHT_DENOMINATOR: u32 = 7;
const MAX_LIST_OPERATIONS: usize = 66;
const MAX_MMCO_OPERATIONS: usize = 66;
const MAX_QP: i32 = 51;
const MAX_DEBLOCK_OFFSET: i32 = 6;
const MAX_DEBLOCK_IDC: u32 = 2;
const MAX_CABAC_INIT_IDC: u32 = 2;
const MAX_REDUNDANT_PIC_CNT: u32 = 127;
const MAX_IDR_PIC_ID: u32 = 65535;
const LIST_END_IDC: u32 = 3;
const MAX_LIST_IDC: u32 = 5;
const MMCO_END: u32 = 0;
const MAX_MMCO: u32 = 6;
const PRIMARY_QP_BASE: i32 = 26;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SliceKind {
    P,
    B,
    I,
    Sp,
    Si,
}

impl SliceKind {
    fn from_code(code: u32) -> Self {
        match code % 5 {
            0 => Self::P,
            1 => Self::B,
            2 => Self::I,
            3 => Self::Sp,
            _ => Self::Si,
        }
    }

    fn is_intra(self) -> bool {
        matches!(self, Self::I | Self::Si)
    }
}

struct PictureParameters {
    cabac: bool,
    bottom_field_poc_present: bool,
    weighted_prediction: bool,
    weighted_bipred_idc: u32,
    default_refs: [u32; 2],
    pic_init_qp: i32,
    deblocking_control_present: bool,
    redundant_pic_cnt_present: bool,
}

fn picture_parameters(unit: &[u8]) -> Option<(u32, u32, PictureParameters)> {
    let rbsp = unescape(unit.get(1..)?);
    let mut reader = BitReader::new(&rbsp);
    let pps_id = reader.unsigned_exp_golomb()?;
    let sps_id = reader.unsigned_exp_golomb()?;
    let cabac = reader.bit()? == 1;
    let bottom_field_poc_present = reader.bit()? == 1;
    if reader.unsigned_exp_golomb()? != 0 {
        return None;
    }
    let default_refs = [
        reader.unsigned_exp_golomb()?.checked_add(1)?,
        reader.unsigned_exp_golomb()?.checked_add(1)?,
    ];
    let weighted_pred = reader.bit()? == 1;
    let weighted_bipred = reader.bits(2)?;
    let pic_init_qp = PRIMARY_QP_BASE + reader.signed_exp_golomb()?;
    reader.signed_exp_golomb()?;
    reader.signed_exp_golomb()?;
    let deblocking_control_present = reader.bit()? == 1;
    reader.bit()?;
    let redundant_pic_cnt_present = reader.bit()? == 1;
    Some((
        pps_id,
        sps_id,
        PictureParameters {
            cabac,
            bottom_field_poc_present,
            weighted_prediction: weighted_pred,
            weighted_bipred_idc: weighted_bipred,
            default_refs,
            pic_init_qp,
            deblocking_control_present,
            redundant_pic_cnt_present,
        },
    ))
}

/// Whether an in-band H.264 PPS reads cleanly and agrees with the profile on the choices that
/// change how every slice is decoded (entropy coder, sequence set). A stray one that replaced
/// the real set would garble every picture after it.
pub fn picture_set_is_consistent(unit: &[u8], profile: &Profile) -> bool {
    let Some((_, sps_id, picture)) = picture_parameters(unit) else {
        return false;
    };
    profile
        .picture_parameter_sets
        .iter()
        .filter_map(|set| picture_parameters(set))
        .any(|(_, known_sps_id, known)| {
            known_sps_id == sps_id
                && known.cabac == picture.cabac
                && known.weighted_prediction == picture.weighted_prediction
        })
}

fn parameters_for(profile: &Profile, pps_id: u32) -> Option<(H264Sequence, PictureParameters)> {
    let (sps_id, picture) = profile
        .picture_parameter_sets
        .iter()
        .filter_map(|set| picture_parameters(set))
        .find_map(|(id, sps_id, picture)| (id == pps_id).then_some((sps_id, picture)))?;
    let sequence = profile
        .sequence_parameter_sets
        .iter()
        .filter_map(|set| h264_sequence(set))
        .find(|sequence| sequence.id == sps_id)?;
    Some((sequence, picture))
}

/// `Some(false)` when the header cannot be a real one, `None` when this reader cannot tell
/// (parameter sets it does not follow, weighted prediction): the caller then keeps the unit.
pub fn header_is_valid(data: &[u8], header_at: usize, profile: &Profile) -> Option<bool> {
    let nal_header = *data.get(header_at)?;
    let nal_type = nal_header & 0x1F;
    let nal_ref_idc = (nal_header >> 5) & 0x03;
    let raw = data.get(header_at + 1..(header_at + 1 + MAX_HEADER_BYTES).min(data.len()))?;
    let rbsp = unescape(raw);
    let mut reader = BitReader::new(&rbsp);

    reader.unsigned_exp_golomb()?;
    let kind = SliceKind::from_code(reader.unsigned_exp_golomb()?);
    let (sequence, picture) = parameters_for(profile, reader.unsigned_exp_golomb()?)?;
    if sequence.separate_colour_planes {
        return None;
    }
    validate_rest(&mut reader, nal_type, nal_ref_idc, kind, &sequence, &picture)
}

/// What a slice header says about its picture's place in the decoding chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureFacts {
    pub opens_picture: bool,
    pub frame_num: u32,
    pub frame_num_modulus: u32,
    /// An IDR or any intra slice: decoding can start here without earlier pictures.
    pub is_sync_point: bool,
    pub is_reference: bool,
}

/// Reads the fields the decoding chain depends on, `None` when the parameter sets are not followed.
pub fn picture_facts(data: &[u8], header_at: usize, profile: &Profile) -> Option<PictureFacts> {
    let nal_header = *data.get(header_at)?;
    let raw = data.get(header_at + 1..(header_at + 1 + MAX_HEADER_BYTES).min(data.len()))?;
    let rbsp = unescape(raw);
    let mut reader = BitReader::new(&rbsp);
    let first_macroblock = reader.unsigned_exp_golomb()?;
    let kind = SliceKind::from_code(reader.unsigned_exp_golomb()?);
    let (sequence, _) = parameters_for(profile, reader.unsigned_exp_golomb()?)?;
    if sequence.separate_colour_planes {
        return None;
    }
    Some(PictureFacts {
        opens_picture: first_macroblock == 0,
        frame_num: reader.bits(sequence.log2_max_frame_num)?,
        frame_num_modulus: 1 << sequence.log2_max_frame_num,
        is_sync_point: nal_header & 0x1F == IDR_NAL_TYPE || kind.is_intra(),
        is_reference: (nal_header >> 5) & 0x03 != 0,
    })
}

fn validate_rest(
    reader: &mut BitReader<'_>,
    nal_type: u8,
    nal_ref_idc: u8,
    kind: SliceKind,
    sequence: &H264Sequence,
    picture: &PictureParameters,
) -> Option<bool> {
    let is_idr = nal_type == IDR_NAL_TYPE;
    let frame_num = reader.bits(sequence.log2_max_frame_num)?;
    if is_idr && (frame_num != 0 || !matches!(kind, SliceKind::I | SliceKind::Si)) {
        return Some(false);
    }
    let mut field_picture = false;
    if !sequence.frame_mbs_only {
        field_picture = reader.bit()? == 1;
        if field_picture {
            reader.bit()?;
        }
    }
    if is_idr && reader.unsigned_exp_golomb()? > MAX_IDR_PIC_ID {
        return Some(false);
    }
    if sequence.poc_lsb_bits > 0 {
        reader.bits(sequence.poc_lsb_bits)?;
        if picture.bottom_field_poc_present && !field_picture {
            reader.signed_exp_golomb()?;
        }
    }
    if picture.redundant_pic_cnt_present && reader.unsigned_exp_golomb()? > MAX_REDUNDANT_PIC_CNT {
        return Some(false);
    }
    if kind == SliceKind::B {
        reader.bit()?;
    }
    let mut ref_counts = [0, 0];
    if !kind.is_intra() {
        let Some(counts) = reference_counts(reader, kind, picture)? else {
            return Some(false);
        };
        ref_counts = counts;
        if !list_modifications_are_valid(reader, kind)? {
            return Some(false);
        }
    }
    let weighted = match kind {
        SliceKind::P | SliceKind::Sp => picture.weighted_prediction,
        SliceKind::B => picture.weighted_bipred_idc == 1,
        _ => false,
    };
    if weighted && !prediction_weights_are_valid(reader, kind, sequence, ref_counts)? {
        return Some(false);
    }
    if nal_ref_idc != 0 && !reference_marking_is_valid(reader, is_idr)? {
        return Some(false);
    }
    if picture.cabac && !kind.is_intra() && reader.unsigned_exp_golomb()? > MAX_CABAC_INIT_IDC {
        return Some(false);
    }
    let qp = picture.pic_init_qp + reader.signed_exp_golomb()?;
    let bit_depth_offset = 6 * i32::try_from(sequence.bit_depth_luma.saturating_sub(8)).ok()?;
    if qp > MAX_QP || qp < -bit_depth_offset {
        return Some(false);
    }
    if matches!(kind, SliceKind::Sp | SliceKind::Si) {
        if kind == SliceKind::Sp {
            reader.bit()?;
        }
        reader.signed_exp_golomb()?;
    }
    deblocking_is_valid(reader, picture)
}

/// Active reference counts for list 0 and list 1, or `None` (inner) when one is out of range.
fn reference_counts(
    reader: &mut BitReader<'_>,
    kind: SliceKind,
    picture: &PictureParameters,
) -> Option<Option<[u32; 2]>> {
    let mut counts = picture.default_refs;
    if reader.bit()? == 1 {
        counts[0] = reader.unsigned_exp_golomb()?.checked_add(1)?;
        if kind == SliceKind::B {
            counts[1] = reader.unsigned_exp_golomb()?.checked_add(1)?;
        }
    }
    let valid = counts.iter().all(|&count| count <= MAX_REF_INDEX + 1);
    Some(valid.then_some(counts))
}

fn prediction_weights_are_valid(
    reader: &mut BitReader<'_>,
    kind: SliceKind,
    sequence: &H264Sequence,
    ref_counts: [u32; 2],
) -> Option<bool> {
    let has_chroma = sequence.chroma_format_idc != 0;
    if reader.unsigned_exp_golomb()? > MAX_WEIGHT_DENOMINATOR {
        return Some(false);
    }
    if has_chroma && reader.unsigned_exp_golomb()? > MAX_WEIGHT_DENOMINATOR {
        return Some(false);
    }
    let lists = if kind == SliceKind::B { 2 } else { 1 };
    for &count in ref_counts.iter().take(lists) {
        for _ in 0..count {
            if reader.bit()? == 1 {
                reader.signed_exp_golomb()?;
                reader.signed_exp_golomb()?;
            }
            if has_chroma && reader.bit()? == 1 {
                for _ in 0..4 {
                    reader.signed_exp_golomb()?;
                }
            }
        }
    }
    Some(true)
}

fn list_modifications_are_valid(reader: &mut BitReader<'_>, kind: SliceKind) -> Option<bool> {
    let lists = if kind == SliceKind::B { 2 } else { 1 };
    for _ in 0..lists {
        if reader.bit()? == 0 {
            continue;
        }
        for operation in 0.. {
            if operation >= MAX_LIST_OPERATIONS {
                return Some(false);
            }
            let idc = reader.unsigned_exp_golomb()?;
            if idc == LIST_END_IDC {
                break;
            }
            if idc > MAX_LIST_IDC {
                return Some(false);
            }
            reader.unsigned_exp_golomb()?;
        }
    }
    Some(true)
}

fn reference_marking_is_valid(reader: &mut BitReader<'_>, is_idr: bool) -> Option<bool> {
    if is_idr {
        reader.bit()?;
        reader.bit()?;
        return Some(true);
    }
    if reader.bit()? == 0 {
        return Some(true);
    }
    for operation in 0.. {
        if operation >= MAX_MMCO_OPERATIONS {
            return Some(false);
        }
        let code = reader.unsigned_exp_golomb()?;
        match code {
            MMCO_END => return Some(true),
            1 | 2 | 4 | 6 => {
                reader.unsigned_exp_golomb()?;
            }
            3 => {
                reader.unsigned_exp_golomb()?;
                reader.unsigned_exp_golomb()?;
            }
            5 => {}
            _ if code > MAX_MMCO => return Some(false),
            _ => {}
        }
    }
    Some(false)
}

fn deblocking_is_valid(reader: &mut BitReader<'_>, picture: &PictureParameters) -> Option<bool> {
    if !picture.deblocking_control_present {
        return Some(true);
    }
    let idc = reader.unsigned_exp_golomb()?;
    if idc > MAX_DEBLOCK_IDC {
        return Some(false);
    }
    if idc == 1 {
        return Some(true);
    }
    let alpha = reader.signed_exp_golomb()?;
    let beta = reader.signed_exp_golomb()?;
    Some(alpha.abs() <= MAX_DEBLOCK_OFFSET && beta.abs() <= MAX_DEBLOCK_OFFSET)
}
