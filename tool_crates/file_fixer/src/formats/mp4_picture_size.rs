//! Rewriting the picture size of an H.264 sequence parameter set.
//!
//! A reference from a recording of another resolution matches in everything but the size, and the
//! scanner cannot tell: slices parse either way and the decoder produces full-sized garbage. The
//! size sits in the middle of the set, so it is rewritten and the rest copied bit for bit.

use super::{
    mp4_scan::BitReader,
    mp4_sps::unescape,
    mp4_variants::{BitWriter, escape, read_fields, stop_bit_of},
};

pub const MACROBLOCK: u32 = 16;
const NAL_HEADER_LEN: usize = 1;
const CHROMA_MONOCHROME: u32 = 0;
const CHROMA_444: u32 = 3;
/// Sizes recorders commonly produce, in landscape; the portrait variants are derived.
const COMMON_SIZES: [(u32, u32); 42] = [
    (128, 96),
    (176, 144),
    (320, 240),
    (352, 288),
    (426, 240),
    (480, 270),
    (480, 360),
    (640, 360),
    (640, 480),
    (720, 480),
    (720, 576),
    (800, 600),
    (854, 480),
    (960, 540),
    (960, 720),
    (1024, 576),
    (1024, 768),
    (1280, 720),
    (1280, 800),
    (1280, 960),
    (1366, 768),
    (1440, 1080),
    (1600, 900),
    (1600, 1200),
    (1680, 1050),
    (1920, 1080),
    (1920, 1200),
    (2048, 1080),
    (2560, 1080),
    (2560, 1440),
    (2560, 1600),
    (2704, 1520),
    (2880, 2160),
    (3200, 1800),
    (3440, 1440),
    (3840, 1600),
    (3840, 2160),
    (3840, 2880),
    (4000, 3000),
    (4096, 2160),
    (5120, 2880),
    (7680, 4320),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureSize {
    pub width: u32,
    pub height: u32,
}

impl PictureSize {
    pub const fn macroblock_grid(self) -> (u32, u32) {
        (self.width.div_ceil(MACROBLOCK), self.height.div_ceil(MACROBLOCK))
    }

    /// How many macroblocks a picture of this size is made of.
    pub const fn macroblocks(self) -> u32 {
        let (columns, rows) = self.macroblock_grid();
        columns * rows
    }
}

/// Sizes tried first: nearly every recording has one of these.
const LIKELY_SIZES: [(u32, u32); 8] = [
    (1920, 1080),
    (1280, 720),
    (3840, 2160),
    (640, 360),
    (640, 480),
    (2560, 1440),
    (854, 480),
    (720, 480),
];

/// Every size worth a probe, the declared one first and the likeliest ones next.
pub fn candidate_sizes(declared: PictureSize) -> impl Iterator<Item = PictureSize> {
    let size = |(width, height): (u32, u32)| PictureSize { width, height };
    let flipped = |(width, height): (u32, u32)| PictureSize {
        width: height,
        height: width,
    };
    let likely = LIKELY_SIZES
        .into_iter()
        .map(size)
        .chain(LIKELY_SIZES.into_iter().map(flipped));
    let others = COMMON_SIZES.into_iter().filter(|dims| !LIKELY_SIZES.contains(dims));
    let landscape = others.clone().map(size);
    let portrait = others.map(flipped);
    let mut seen = vec![declared];
    std::iter::once(declared).chain(likely.chain(landscape).chain(portrait).filter(move |size| {
        let fresh = !seen.contains(size);
        seen.push(*size);
        fresh
    }))
}

struct SizeFields {
    start_bits: usize,
    end_bits: usize,
    gaps_allowed: bool,
    direct_8x8_inference: bool,
    crop_unit: (u32, u32),
    size: PictureSize,
}

fn read_size(rbsp: &[u8]) -> Option<SizeFields> {
    let fields = read_fields(rbsp)?;
    let mut reader = BitReader::new(rbsp);
    for _ in 0..fields.tail_bits {
        reader.bit()?;
    }
    let gaps_allowed = reader.bit()? == 1;
    let width_mbs = reader.unsigned_exp_golomb()?.checked_add(1)?;
    let height_mbs = reader.unsigned_exp_golomb()?.checked_add(1)?;
    if reader.bit()? == 0 {
        return None;
    }
    let direct_8x8_inference = reader.bit()? == 1;
    let crop_unit = if matches!(fields.chroma_format_idc, CHROMA_MONOCHROME | CHROMA_444) {
        (1, 1)
    } else {
        (2, 2)
    };
    let mut crop = [0u32; 4];
    if reader.bit()? == 1 {
        for edge in &mut crop {
            *edge = reader.unsigned_exp_golomb()?;
        }
    }
    let width = (width_mbs * MACROBLOCK).checked_sub((crop[0] + crop[1]).checked_mul(crop_unit.0)?)?;
    let height = (height_mbs * MACROBLOCK).checked_sub((crop[2] + crop[3]).checked_mul(crop_unit.1)?)?;
    Some(SizeFields {
        start_bits: fields.tail_bits,
        end_bits: reader.position(),
        gaps_allowed,
        direct_8x8_inference,
        crop_unit,
        size: PictureSize { width, height },
    })
}

/// The size a progressive set declares, `None` for interlaced or unreadable sets.
pub fn size_of(unit: &[u8]) -> Option<PictureSize> {
    read_size(&unescape(unit.get(NAL_HEADER_LEN..)?)).map(|fields| fields.size)
}

/// The set rewritten to `size`, `None` when the crop cannot be expressed or the set is interlaced.
pub fn with_size(unit: &[u8], size: PictureSize) -> Option<Vec<u8>> {
    let rbsp = unescape(unit.get(NAL_HEADER_LEN..)?);
    let fields = read_size(&rbsp)?;
    let (width_mbs, height_mbs) = size.macroblock_grid();
    let (unit_x, unit_y) = fields.crop_unit;
    let crop_x = (width_mbs * MACROBLOCK - size.width).checked_div(unit_x)?;
    let crop_y = (height_mbs * MACROBLOCK - size.height).checked_div(unit_y)?;
    if crop_x * unit_x != width_mbs * MACROBLOCK - size.width
        || crop_y * unit_y != height_mbs * MACROBLOCK - size.height
    {
        return None;
    }

    let stop_bit = stop_bit_of(&rbsp)?;
    let mut writer = BitWriter::default();
    writer.copy_bits(&rbsp, 0..fields.start_bits);
    writer.bit(fields.gaps_allowed);
    writer.unsigned_exp_golomb(width_mbs - 1);
    writer.unsigned_exp_golomb(height_mbs - 1);
    writer.bit(true);
    writer.bit(fields.direct_8x8_inference);
    let cropped = crop_x > 0 || crop_y > 0;
    writer.bit(cropped);
    if cropped {
        for edge in [0, crop_x, 0, crop_y] {
            writer.unsigned_exp_golomb(edge);
        }
    }
    writer.copy_bits(&rbsp, fields.end_bits..stop_bit + 1);

    let mut out = vec![*unit.first()?];
    out.extend(escape(&writer.bytes));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIGH_PROFILE_SPS: [u8; 27] = [
        0x67, 0x64, 0x00, 0x28, 0xac, 0xd9, 0x40, 0x78, 0x02, 0x27, 0xe5, 0xc0, 0x44, 0x00, 0x00, 0x03, 0x00, 0x04,
        0x00, 0x00, 0x03, 0x00, 0xf0, 0x3c, 0x60, 0xc6, 0x58,
    ];

    #[test]
    fn the_declared_size_is_tried_first_then_the_likeliest() {
        let declared = PictureSize {
            width: 464,
            height: 896,
        };
        let sizes: Vec<_> = candidate_sizes(declared).collect();
        assert_eq!(sizes[0], declared);
        assert_eq!(
            sizes[1],
            PictureSize {
                width: 1920,
                height: 1080
            }
        );
        assert_eq!(
            sizes[2],
            PictureSize {
                width: 1280,
                height: 720
            }
        );
    }

    #[test]
    fn every_candidate_size_is_offered_once() {
        let sizes: Vec<_> = candidate_sizes(PictureSize {
            width: 464,
            height: 896,
        })
        .collect();
        let unique: std::collections::HashSet<_> = sizes.iter().map(|size| (size.width, size.height)).collect();
        assert_eq!(unique.len(), sizes.len());
    }

    #[test]
    fn a_full_hd_set_reports_its_cropped_size() {
        assert_eq!(
            size_of(&HIGH_PROFILE_SPS),
            Some(PictureSize {
                width: 1920,
                height: 1080
            })
        );
    }

    #[test]
    fn rewriting_to_the_declared_size_reproduces_the_set() {
        let declared = size_of(&HIGH_PROFILE_SPS).expect("readable");
        assert_eq!(
            with_size(&HIGH_PROFILE_SPS, declared).as_deref(),
            Some(&HIGH_PROFILE_SPS[..])
        );
    }

    #[test]
    fn a_rewritten_set_reports_the_new_size() {
        for size in [
            PictureSize {
                width: 1280,
                height: 720,
            },
            PictureSize {
                width: 720,
                height: 1280,
            },
            PictureSize {
                width: 854,
                height: 480,
            },
        ] {
            let rewritten = with_size(&HIGH_PROFILE_SPS, size).expect("rewritable");
            assert_eq!(size_of(&rewritten), Some(size));
        }
    }

    #[test]
    fn the_declared_size_is_tried_first_and_not_repeated() {
        let declared = PictureSize {
            width: 1920,
            height: 1080,
        };
        let all: Vec<_> = candidate_sizes(declared).collect();
        assert_eq!(all[0], declared);
        assert_eq!(all.iter().filter(|size| **size == declared).count(), 1);
    }
}
