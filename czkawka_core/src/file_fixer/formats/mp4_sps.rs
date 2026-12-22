//! Picture size of an H.264 or HEVC sequence parameter set, to tell a real in-band repeat from noise.

use super::{mp4_profile::VideoCodec, mp4_scan::BitReader};

/// H.264 profiles whose SPS carries the chroma and bit depth fields.
const H264_HIGH_PROFILES: [u8; 12] = [100, 110, 122, 244, 44, 83, 86, 118, 128, 138, 139, 134];
const H264_MACROBLOCK_SIZE: u32 = 16;
const HEVC_NAL_HEADER_LEN: usize = 2;
const HEVC_PROFILE_TIER_LEVEL_LEN: usize = 12;
const HEVC_CHROMA_444: u32 = 3;
const H264_CHROMA_444: u32 = 3;
const H264_POC_TYPE_LSB: u32 = 0;
const H264_POC_TYPE_ONE: u32 = 1;
const MAX_PLAUSIBLE_DIMENSION: u32 = 16384;

/// Removes the `00 00 03` emulation-prevention bytes so the bit fields can be read.
pub fn unescape(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut zeros = 0;
    for &byte in data {
        if zeros >= 2 && byte == 3 {
            zeros = 0;
            continue;
        }
        zeros = if byte == 0 { zeros + 1 } else { 0 };
        out.push(byte);
    }
    out
}

/// Coded width and height, or `None` when the set is too unusual to read (then only a byte-identical copy is trusted).
pub fn dimensions(unit: &[u8], codec: VideoCodec) -> Option<(u32, u32)> {
    let size = match codec {
        VideoCodec::H264 => h264_dimensions(unit)?,
        VideoCodec::Hevc => hevc_dimensions(&unescape(unit.get(HEVC_NAL_HEADER_LEN..)?))?,
    };
    (size.0 > 0 && size.1 > 0 && size.0 <= MAX_PLAUSIBLE_DIMENSION && size.1 <= MAX_PLAUSIBLE_DIMENSION).then_some(size)
}

/// The fields of an H.264 SPS that decide how a slice header is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct H264Sequence {
    pub id: u32,
    pub bit_depth_luma: u32,
    pub chroma_format_idc: u32,
    pub log2_max_frame_num: u32,
    pub poc_lsb_bits: u32,
    pub frame_mbs_only: bool,
    pub separate_colour_planes: bool,
    pub width: u32,
    pub height: u32,
}

/// `None` for the rare layouts the reader does not follow (scaling lists, picture order type one).
pub fn h264_sequence(unit: &[u8]) -> Option<H264Sequence> {
    let rbsp = unescape(unit.get(1..)?);
    let profile = *rbsp.first()?;
    let mut reader = BitReader::new(rbsp.get(3..)?);
    let id = reader.unsigned_exp_golomb()?;
    let mut bit_depth_luma = 8;
    let mut chroma_format_idc = 1;
    let mut separate_colour_planes = false;
    if H264_HIGH_PROFILES.contains(&profile) {
        chroma_format_idc = reader.unsigned_exp_golomb()?;
        if chroma_format_idc == H264_CHROMA_444 {
            separate_colour_planes = reader.bit()? == 1;
        }
        bit_depth_luma = reader.unsigned_exp_golomb()?.checked_add(8)?;
        reader.unsigned_exp_golomb()?;
        reader.bit()?;
        if reader.bit()? == 1 {
            return None;
        }
    }
    let log2_max_frame_num = reader.unsigned_exp_golomb()?.checked_add(4)?;
    let mut poc_lsb_bits = 0;
    match reader.unsigned_exp_golomb()? {
        H264_POC_TYPE_LSB => poc_lsb_bits = reader.unsigned_exp_golomb()?.checked_add(4)?,
        H264_POC_TYPE_ONE => return None,
        _ => {}
    }
    reader.unsigned_exp_golomb()?;
    reader.bit()?;
    let width_mbs = reader.unsigned_exp_golomb()?.checked_add(1)?;
    let height_map_units = reader.unsigned_exp_golomb()?.checked_add(1)?;
    let frame_mbs_only = reader.bit()? == 1;
    let height_mbs = height_map_units.checked_mul(if frame_mbs_only { 1 } else { 2 })?;
    Some(H264Sequence {
        id,
        bit_depth_luma,
        chroma_format_idc,
        log2_max_frame_num,
        poc_lsb_bits,
        frame_mbs_only,
        separate_colour_planes,
        width: width_mbs.checked_mul(H264_MACROBLOCK_SIZE)?,
        height: height_mbs.checked_mul(H264_MACROBLOCK_SIZE)?,
    })
}

fn h264_dimensions(unit: &[u8]) -> Option<(u32, u32)> {
    h264_sequence(unit).map(|sequence| (sequence.width, sequence.height))
}

fn hevc_dimensions(rbsp: &[u8]) -> Option<(u32, u32)> {
    let max_sub_layers_minus1 = (rbsp.first()? >> 1) & 0x07;
    if max_sub_layers_minus1 != 0 {
        return None;
    }
    let mut reader = BitReader::new(rbsp.get(1 + HEVC_PROFILE_TIER_LEVEL_LEN..)?);
    reader.unsigned_exp_golomb()?;
    if reader.unsigned_exp_golomb()? == HEVC_CHROMA_444 {
        reader.bit()?;
    }
    Some((reader.unsigned_exp_golomb()?, reader.unsigned_exp_golomb()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_hevc_set_yields_its_picture_size() {
        let sps = hex("420101016000000300b0000003000003007ba003c08010e58daee4cbf370101010400000030040000007a840");
        assert_eq!(dimensions(&sps, VideoCodec::Hevc), Some((1920, 1080)));
    }

    #[test]
    fn an_h264_high_profile_set_yields_its_picture_size() {
        let sps = hex("6764001facd9405005ba1000000300100000030300f1831960");
        assert_eq!(dimensions(&sps, VideoCodec::H264), Some((1280, 720)));
    }

    #[test]
    fn an_h264_main_profile_set_yields_its_picture_size() {
        let sps = hex("674d401feca05a050d3501010140000003004000000f03c60c6580");
        assert_eq!(dimensions(&sps, VideoCodec::H264), Some((720, 1280)));
    }

    #[test]
    fn noise_is_not_a_set() {
        assert_eq!(dimensions(&[0x67, 0x64, 0, 0, 0, 0, 0, 0], VideoCodec::H264), None);
        assert_eq!(dimensions(&[0x42], VideoCodec::Hevc), None);
    }

    fn hex(text: &str) -> Vec<u8> {
        let padded = if text.len() % 2 == 1 {
            format!("{text}0")
        } else {
            text.to_string()
        };
        padded
            .as_bytes()
            .chunks(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
    }
}
