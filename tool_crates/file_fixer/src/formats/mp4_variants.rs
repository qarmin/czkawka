//! Alternative slice-header layouts for an H.264 sequence parameter set.
//!
//! A reference from another recording of the same device usually matches in picture size and
//! parameter set identifiers but not in how many bits `frame_num` and the picture order count
//! take, nor in the reference frame count. Those fields sit before the picture size, so they can
//! be rewritten without understanding the rest of the set: the tail is copied bit for bit.

use super::{mp4_scan::BitReader, mp4_sps::unescape};

const H264_HIGH_PROFILES: [u8; 12] = [100, 110, 122, 244, 44, 83, 86, 118, 128, 138, 139, 134];
const H264_CHROMA_444: u32 = 3;
const NAL_HEADER_LEN: usize = 1;
const PROFILE_LEVEL_LEN: usize = 3;
const POC_TYPE_LSB: u32 = 0;
const POC_TYPE_FRAME_NUM: u32 = 2;
const MIN_LOG2_BITS: u32 = 4;
const MAX_LOG2_BITS: u32 = 16;
/// Reference frame counts encoders commonly use; the rest are rare enough not to be worth a probe.
const REFERENCE_COUNTS: [u32; 8] = [1, 2, 3, 4, 5, 6, 8, 16];

/// How a picture's position in decoding order is coded in the slice header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderCoding {
    /// `pic_order_cnt_type` 0 with this many bits of `pic_order_cnt_lsb`.
    Lsb(u32),
    /// `pic_order_cnt_type` 2: nothing coded, which is what streams without B-frames use.
    FrameNumber,
}

/// The fields of an H.264 sequence parameter set that decide how slice headers are laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub frame_num_bits: u32,
    pub order: OrderCoding,
    pub max_reference_frames: u32,
}

/// Every layout with this frame number width and order coding, differing in the reference count.
pub fn reference_count_layouts(base: Layout) -> impl Iterator<Item = Layout> {
    REFERENCE_COUNTS.into_iter().map(move |max_reference_frames| Layout {
        max_reference_frames,
        ..base
    })
}

/// Every combination of frame number width and order coding, keeping the reference count.
pub fn header_layouts(base: Layout) -> impl Iterator<Item = Layout> {
    let orders = std::iter::once(OrderCoding::FrameNumber).chain((MIN_LOG2_BITS..=MAX_LOG2_BITS).map(OrderCoding::Lsb));
    orders.flat_map(move |order| {
        (MIN_LOG2_BITS..=MAX_LOG2_BITS).map(move |frame_num_bits| Layout {
            frame_num_bits,
            order,
            ..base
        })
    })
}

pub(super) struct Fields {
    pub(super) prefix_bits: usize,
    pub(super) layout: Layout,
    pub(super) tail_bits: usize,
    pub(super) chroma_format_idc: u32,
}

pub(super) fn read_fields(rbsp: &[u8]) -> Option<Fields> {
    let profile = *rbsp.first()?;
    let mut reader = BitReader::new(rbsp.get(PROFILE_LEVEL_LEN..)?);
    reader.unsigned_exp_golomb()?;
    let mut chroma_format_idc = 1;
    if H264_HIGH_PROFILES.contains(&profile) {
        chroma_format_idc = reader.unsigned_exp_golomb()?;
        if chroma_format_idc == H264_CHROMA_444 {
            reader.bit()?;
        }
        reader.unsigned_exp_golomb()?;
        reader.unsigned_exp_golomb()?;
        reader.bit()?;
        if reader.bit()? == 1 {
            return None;
        }
    }
    let prefix_bits = PROFILE_LEVEL_LEN * 8 + reader.position();
    let frame_num_bits = reader.unsigned_exp_golomb()?.checked_add(MIN_LOG2_BITS)?;
    let order = match reader.unsigned_exp_golomb()? {
        POC_TYPE_LSB => OrderCoding::Lsb(reader.unsigned_exp_golomb()?.checked_add(MIN_LOG2_BITS)?),
        POC_TYPE_FRAME_NUM => OrderCoding::FrameNumber,
        _ => return None,
    };
    let max_reference_frames = reader.unsigned_exp_golomb()?;
    Some(Fields {
        prefix_bits,
        layout: Layout {
            frame_num_bits,
            order,
            max_reference_frames,
        },
        tail_bits: PROFILE_LEVEL_LEN * 8 + reader.position(),
        chroma_format_idc,
    })
}

/// The layout a set declares, `None` for sets this module cannot rewrite.
pub fn layout_of(unit: &[u8]) -> Option<Layout> {
    read_fields(&unescape(unit.get(NAL_HEADER_LEN..)?)).map(|fields| fields.layout)
}

#[derive(Default)]
pub(super) struct BitWriter {
    pub(super) bytes: Vec<u8>,
    used: usize,
}

impl BitWriter {
    pub(super) fn bit(&mut self, value: bool) {
        if self.used.is_multiple_of(8) {
            self.bytes.push(0);
        }
        if value && let Some(last) = self.bytes.last_mut() {
            *last |= 0x80 >> (self.used % 8);
        }
        self.used += 1;
    }

    pub(super) fn copy_bits(&mut self, from: &[u8], range: std::ops::Range<usize>) {
        for position in range {
            self.bit(
                from.get(position / 8)
                    .is_some_and(|byte| byte & (0x80 >> (position % 8)) != 0),
            );
        }
    }

    pub(super) fn signed_exp_golomb(&mut self, value: i32) {
        let code = if value > 0 {
            value.unsigned_abs() * 2 - 1
        } else {
            value.unsigned_abs() * 2
        };
        self.unsigned_exp_golomb(code);
    }

    pub(super) fn unsigned_exp_golomb(&mut self, value: u32) {
        let shifted = u64::from(value) + 1;
        let width = 64 - shifted.leading_zeros();
        (1..width).for_each(|_| self.bit(false));
        (0..width).rev().for_each(|index| self.bit(shifted >> index & 1 == 1));
    }
}

/// Inserts the emulation-prevention bytes a payload needs inside a NAL unit.
pub(super) fn escape(rbsp: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rbsp.len() + 2);
    let mut zeros = 0;
    for &byte in rbsp {
        if zeros >= 2 && byte <= 3 {
            out.push(3);
            zeros = 0;
        }
        zeros = if byte == 0 { zeros + 1 } else { 0 };
        out.push(byte);
    }
    out
}

/// Replaces the bits `prefix_bits..tail_bits` of a set with what `middle` writes.
pub(super) fn splice(
    unit: &[u8],
    prefix_bits: usize,
    tail_bits: usize,
    middle: impl FnOnce(&mut BitWriter) -> Option<()>,
) -> Option<Vec<u8>> {
    let rbsp = unescape(unit.get(NAL_HEADER_LEN..)?);
    let stop_bit = stop_bit_of(&rbsp)?;
    if tail_bits > stop_bit + 1 {
        return None;
    }
    let mut writer = BitWriter::default();
    writer.copy_bits(&rbsp, 0..prefix_bits);
    middle(&mut writer)?;
    writer.copy_bits(&rbsp, tail_bits..stop_bit + 1);

    let mut out = vec![*unit.first()?];
    out.extend(escape(&writer.bytes));
    Some(out)
}

/// The set rewritten to `layout`, with everything after the reference frame count untouched.
pub fn with_layout(unit: &[u8], layout: Layout) -> Option<Vec<u8>> {
    let fields = read_fields(&unescape(unit.get(NAL_HEADER_LEN..)?))?;
    splice(unit, fields.prefix_bits, fields.tail_bits, |writer| {
        writer.unsigned_exp_golomb(layout.frame_num_bits.checked_sub(MIN_LOG2_BITS)?);
        match layout.order {
            OrderCoding::Lsb(bits) => {
                writer.unsigned_exp_golomb(POC_TYPE_LSB);
                writer.unsigned_exp_golomb(bits.checked_sub(MIN_LOG2_BITS)?);
            }
            OrderCoding::FrameNumber => writer.unsigned_exp_golomb(POC_TYPE_FRAME_NUM),
        }
        writer.unsigned_exp_golomb(layout.max_reference_frames);
        Some(())
    })
}

/// The reference list sizes a picture parameter set assumes when a slice does not say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListSizes {
    pub list0: u32,
    pub list1: u32,
}

const DEFAULT_LIST1_SIZES: [u32; 2] = [1, 2];

/// Every default list size combination worth a probe, the declared one first.
pub fn list_size_variants(declared: ListSizes) -> impl Iterator<Item = ListSizes> {
    let list0 = std::iter::once(declared.list0).chain(
        REFERENCE_COUNTS
            .into_iter()
            .filter(move |&count| count != declared.list0),
    );
    list0.flat_map(move |list0| {
        std::iter::once(declared.list1)
            .chain(
                DEFAULT_LIST1_SIZES
                    .into_iter()
                    .filter(move |&count| count != declared.list1),
            )
            .map(move |list1| ListSizes { list0, list1 })
    })
}

/// Every field of an H.264 picture parameter set that this tool reads or changes.
///
/// Parsed completely and written back from scratch, which is safe because a set is a few bytes
/// and has no field this tool has to carry over unseen. Sets with slice groups or scaling
/// matrices are refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureSet {
    pub id: u32,
    pub sequence_id: u32,
    pub cabac: bool,
    pub bottom_field_order_present: bool,
    pub lists: ListSizes,
    pub weighted_prediction: bool,
    pub weighted_bipred_idc: u32,
    pub init_qp_minus26: i32,
    pub init_qs_minus26: i32,
    pub chroma_qp_offset: i32,
    pub deblocking_control_present: bool,
    pub constrained_intra: bool,
    pub redundant_pic_cnt_present: bool,
    /// `transform_8x8_mode_flag` and the second chroma offset, present in High profile sets only.
    pub high_profile: Option<(bool, i32)>,
}

const WEIGHTED_BIPRED_BITS: u32 = 2;

impl PictureSet {
    pub fn parse(unit: &[u8]) -> Option<Self> {
        let rbsp = unescape(unit.get(NAL_HEADER_LEN..)?);
        let stop_bit = stop_bit_of(&rbsp)?;
        let mut reader = BitReader::new(&rbsp);
        let id = reader.unsigned_exp_golomb()?;
        let sequence_id = reader.unsigned_exp_golomb()?;
        let cabac = reader.bit()? == 1;
        let bottom_field_order_present = reader.bit()? == 1;
        if reader.unsigned_exp_golomb()? != 0 {
            return None;
        }
        let lists = ListSizes {
            list0: reader.unsigned_exp_golomb()?.checked_add(1)?,
            list1: reader.unsigned_exp_golomb()?.checked_add(1)?,
        };
        let weighted_prediction = reader.bit()? == 1;
        let weighted_bipred_idc = reader.bits(WEIGHTED_BIPRED_BITS)?;
        let init_qp_minus26 = reader.signed_exp_golomb()?;
        let init_qs_minus26 = reader.signed_exp_golomb()?;
        let chroma_qp_offset = reader.signed_exp_golomb()?;
        let deblocking_control_present = reader.bit()? == 1;
        let constrained_intra = reader.bit()? == 1;
        let redundant_pic_cnt_present = reader.bit()? == 1;
        let high_profile = if reader.position() < stop_bit {
            let transform_8x8 = reader.bit()? == 1;
            if reader.bit()? == 1 {
                return None;
            }
            Some((transform_8x8, reader.signed_exp_golomb()?))
        } else {
            None
        };
        Some(Self {
            id,
            sequence_id,
            cabac,
            bottom_field_order_present,
            lists,
            weighted_prediction,
            weighted_bipred_idc,
            init_qp_minus26,
            init_qs_minus26,
            chroma_qp_offset,
            deblocking_control_present,
            constrained_intra,
            redundant_pic_cnt_present,
            high_profile,
        })
    }

    /// The set as a NAL unit with the given header byte.
    pub fn to_unit(self, nal_header: u8) -> Vec<u8> {
        let mut writer = BitWriter::default();
        writer.unsigned_exp_golomb(self.id);
        writer.unsigned_exp_golomb(self.sequence_id);
        writer.bit(self.cabac);
        writer.bit(self.bottom_field_order_present);
        writer.unsigned_exp_golomb(0);
        writer.unsigned_exp_golomb(self.lists.list0.saturating_sub(1));
        writer.unsigned_exp_golomb(self.lists.list1.saturating_sub(1));
        writer.bit(self.weighted_prediction);
        (0..WEIGHTED_BIPRED_BITS)
            .rev()
            .for_each(|index| writer.bit(self.weighted_bipred_idc >> index & 1 == 1));
        writer.signed_exp_golomb(self.init_qp_minus26);
        writer.signed_exp_golomb(self.init_qs_minus26);
        writer.signed_exp_golomb(self.chroma_qp_offset);
        writer.bit(self.deblocking_control_present);
        writer.bit(self.constrained_intra);
        writer.bit(self.redundant_pic_cnt_present);
        if let Some((transform_8x8, second_chroma_offset)) = self.high_profile {
            writer.bit(transform_8x8);
            writer.bit(false);
            writer.signed_exp_golomb(second_chroma_offset);
        }
        writer.bit(true);
        let mut unit = vec![nal_header];
        unit.extend(escape(&writer.bytes));
        unit
    }
}

/// The default list sizes a picture parameter set declares.
pub fn list_sizes_of(unit: &[u8]) -> Option<ListSizes> {
    PictureSet::parse(unit).map(|set| set.lists)
}

/// The picture parameter set rewritten to the given default list sizes.
pub fn with_list_sizes(unit: &[u8], sizes: ListSizes) -> Option<Vec<u8>> {
    let set = PictureSet {
        lists: sizes,
        ..PictureSet::parse(unit)?
    };
    Some(set.to_unit(*unit.first()?))
}

pub(super) fn stop_bit_of(rbsp: &[u8]) -> Option<usize> {
    let last = *rbsp.last()?;
    (last != 0).then(|| rbsp.len() * 8 - 1 - last.trailing_zeros() as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIGH_PROFILE_SPS: [u8; 27] = [
        0x67, 0x64, 0x00, 0x28, 0xac, 0xd9, 0x40, 0x78, 0x02, 0x27, 0xe5, 0xc0, 0x44, 0x00, 0x00, 0x03, 0x00, 0x04,
        0x00, 0x00, 0x03, 0x00, 0xf0, 0x3c, 0x60, 0xc6, 0x58,
    ];

    #[test]
    fn exp_golomb_matches_the_standard_table() {
        let mut writer = BitWriter::default();
        for value in [0, 1, 2, 3, 4] {
            writer.unsigned_exp_golomb(value);
        }
        assert_eq!(writer.bytes, [0b1010_0110, 0b0100_0010, 0b1000_0000]);
    }

    #[test]
    fn rewriting_to_the_same_layout_reproduces_the_set() {
        let layout = layout_of(&HIGH_PROFILE_SPS).expect("a readable set");
        let again = with_layout(&HIGH_PROFILE_SPS, layout).expect("rewritable");
        assert_eq!(layout_of(&again), Some(layout));
        assert_eq!(again, HIGH_PROFILE_SPS);
    }

    #[test]
    fn a_rewritten_set_reports_the_new_layout() {
        let wanted = Layout {
            frame_num_bits: 9,
            order: OrderCoding::Lsb(11),
            max_reference_frames: 3,
        };
        let rewritten = with_layout(&HIGH_PROFILE_SPS, wanted).expect("rewritable");
        assert_eq!(layout_of(&rewritten), Some(wanted));
        assert_eq!(
            super::super::mp4_sps::dimensions(&rewritten, super::super::mp4_profile::VideoCodec::H264)
                .map(|size| size.0 > 0),
            Some(true)
        );
    }

    const PICTURE_SET: [u8; 5] = [0x68, 0xef, 0x01, 0x5e, 0x20];

    #[test]
    fn a_picture_set_reports_and_accepts_new_default_list_sizes() {
        let declared = list_sizes_of(&PICTURE_SET).expect("a readable set");
        let wanted = ListSizes { list0: 4, list1: 2 };
        let rewritten = with_list_sizes(&PICTURE_SET, wanted).expect("rewritable");

        assert_eq!(list_sizes_of(&rewritten), Some(wanted));
        assert_eq!(with_list_sizes(&rewritten, declared).as_deref(), Some(&PICTURE_SET[..]));
    }

    #[test]
    fn a_real_picture_set_survives_a_round_trip() {
        let real = [0x68, 0xef, 0xbc, 0xb0];
        let set = PictureSet::parse(&real).expect("a readable set");
        assert!(set.cabac && set.weighted_prediction);
        assert_eq!(
            (set.weighted_bipred_idc, set.chroma_qp_offset, set.high_profile),
            (2, 0, Some((true, 0)))
        );
        assert_eq!(set.to_unit(real[0]), real);

        let shifted = PictureSet {
            chroma_qp_offset: -2,
            ..set
        };
        assert_eq!(PictureSet::parse(&shifted.to_unit(real[0])), Some(shifted));
    }

    #[test]
    fn the_declared_list_sizes_are_tried_first() {
        let declared = ListSizes { list0: 3, list1: 1 };
        assert_eq!(list_size_variants(declared).next(), Some(declared));
    }

    #[test]
    fn escaping_inserts_a_prevention_byte_after_two_zeros() {
        assert_eq!(escape(&[0, 0, 1, 0, 0, 0, 0]), [0, 0, 3, 1, 0, 0, 3, 0, 0]);
    }
}
