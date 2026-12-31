//! The part of the PNG format the repair needs: the header, the filter chain and a writer.
//!
//! The repair works on chunks and rows rather than on pictures and needs a partial decode that keeps the original palette and
//! bit depth, which no image crate offers (see `docs/EXTERNAL_DEPS.md`), so it carries this small codec instead of a PNG crate.
//! Decompression is [`super::deflate`].

use miniz_oxide::deflate::compress_to_vec_zlib;

use super::png_chunks::SIGNATURE;

pub const MAX_FILTER: u8 = 4;

const IHDR_LEN: usize = 13;
const COMPRESSION_LEVEL: u8 = 6;
const FILTER_NONE: u8 = 0;
const FILTER_SUB: u8 = 1;
const FILTER_UP: u8 = 2;
const FILTER_AVERAGE: u8 = 3;
const FILTER_PAETH: u8 = 4;
const BITS_PER_BYTE: usize = 8;

/// Adam7 passes as (first column, first row, column step, row step).
const ADAM7: [(u32, u32, u32, u32); 7] = [
    (0, 0, 8, 8),
    (4, 0, 8, 8),
    (0, 4, 4, 8),
    (2, 0, 4, 4),
    (0, 2, 2, 4),
    (1, 0, 2, 2),
    (0, 1, 1, 2),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ColorType {
    Grayscale = 0,
    Rgb = 2,
    Indexed = 3,
    GrayscaleAlpha = 4,
    Rgba = 6,
}

impl ColorType {
    pub const fn samples(self) -> usize {
        match self {
            Self::Grayscale | Self::Indexed => 1,
            Self::GrayscaleAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BitDepth {
    One = 1,
    Two = 2,
    Four = 4,
    Eight = 8,
    Sixteen = 16,
}

/// Rows of one pass: how many bytes a row has and how many rows there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pass {
    pub row_bytes: usize,
    pub rows: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub width: u32,
    pub height: u32,
    pub color_type: ColorType,
    pub bit_depth: BitDepth,
    pub interlaced: bool,
}

impl Header {
    /// Reads an `IHDR` payload, refusing what the specification does not allow.
    pub fn parse(payload: &[u8]) -> Option<Self> {
        let payload: &[u8; IHDR_LEN] = payload.try_into().ok()?;
        let width = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
        let height = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
        let bit_depth = [
            BitDepth::One,
            BitDepth::Two,
            BitDepth::Four,
            BitDepth::Eight,
            BitDepth::Sixteen,
        ]
        .into_iter()
        .find(|depth| *depth as u8 == payload[8])?;
        let color_type = [
            ColorType::Grayscale,
            ColorType::Rgb,
            ColorType::Indexed,
            ColorType::GrayscaleAlpha,
            ColorType::Rgba,
        ]
        .into_iter()
        .find(|color| *color as u8 == payload[9])?;
        let [compression, filter, interlace] = [payload[10], payload[11], payload[12]];
        if compression != 0 || filter != 0 || interlace > 1 || width == 0 || height == 0 {
            return None;
        }
        let header = Self {
            width,
            height,
            color_type,
            bit_depth,
            interlaced: interlace == 1,
        };
        header.has_allowed_depth().then_some(header)
    }

    fn has_allowed_depth(&self) -> bool {
        match self.color_type {
            ColorType::Grayscale => true,
            ColorType::Indexed => self.bit_depth != BitDepth::Sixteen,
            ColorType::Rgb | ColorType::GrayscaleAlpha | ColorType::Rgba => {
                matches!(self.bit_depth, BitDepth::Eight | BitDepth::Sixteen)
            }
        }
    }

    pub fn bits_per_pixel(&self) -> usize {
        self.color_type.samples() * usize::from(self.bit_depth as u8)
    }

    /// Distance to the pixel on the left, which filtering works from; at least one byte.
    pub fn filter_distance(&self) -> usize {
        self.bits_per_pixel().div_ceil(BITS_PER_BYTE)
    }

    pub fn row_bytes(&self) -> usize {
        row_bytes_for(self.width, self.bits_per_pixel())
    }

    /// The row groups the compressed data holds, in stream order.
    pub fn passes(&self) -> Vec<Pass> {
        if !self.interlaced {
            return vec![Pass {
                row_bytes: self.row_bytes(),
                rows: self.height as usize,
            }];
        }
        ADAM7
            .into_iter()
            .filter_map(|(x0, y0, dx, dy)| {
                let columns = self.width.saturating_sub(x0).div_ceil(dx);
                let rows = self.height.saturating_sub(y0).div_ceil(dy);
                (columns > 0 && rows > 0).then(|| Pass {
                    row_bytes: row_bytes_for(columns, self.bits_per_pixel()),
                    rows: rows as usize,
                })
            })
            .collect()
    }

    /// Size of the data once decompressed, every row with its filter byte.
    pub fn stream_bytes(&self) -> Option<usize> {
        self.passes().iter().try_fold(0usize, |total, pass| {
            total.checked_add(pass.rows.checked_mul(pass.row_bytes.checked_add(1)?)?)
        })
    }
}

fn row_bytes_for(width: u32, bits_per_pixel: usize) -> usize {
    (width as usize * bits_per_pixel).div_ceil(BITS_PER_BYTE)
}

/// Undoes one filter in place; `previous` is the row above, already restored.
pub fn unfilter_row(filter: u8, distance: usize, previous: Option<&[u8]>, row: &mut [u8]) -> bool {
    if filter > MAX_FILTER {
        return false;
    }
    for index in 0..row.len() {
        let behind = index.checked_sub(distance);
        let left = behind.and_then(|at| row.get(at)).copied().unwrap_or(0);
        let above = previous.and_then(|line| line.get(index)).copied().unwrap_or(0);
        let upper_left = behind
            .and_then(|at| previous.and_then(|line| line.get(at)))
            .copied()
            .unwrap_or(0);
        let predicted = match filter {
            FILTER_NONE => 0,
            FILTER_SUB => left,
            FILTER_UP => above,
            FILTER_AVERAGE => u8::midpoint(left, above),
            FILTER_PAETH => paeth(left, above, upper_left),
            _ => return false,
        };
        if let Some(byte) = row.get_mut(index) {
            *byte = byte.wrapping_add(predicted);
        }
    }
    true
}

fn paeth(left: u8, above: u8, upper_left: u8) -> u8 {
    let (a, b, c) = (i16::from(left), i16::from(above), i16::from(upper_left));
    let estimate = a + b - c;
    let (da, db, dc) = ((estimate - a).abs(), (estimate - b).abs(), (estimate - c).abs());
    if da <= db && da <= dc {
        left
    } else if db <= dc {
        above
    } else {
        upper_left
    }
}

pub fn write_chunk(out: &mut Vec<u8>, kind: [u8; 4], payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(&kind);
    out.extend_from_slice(payload);

    let mut hasher = crc32fast::Hasher::new();
    hasher.update(&kind);
    hasher.update(payload);
    out.extend_from_slice(&hasher.finalize().to_be_bytes());
}

/// A standalone, non-interlaced PNG of `header` around `rows` (unfiltered, `row_bytes` each),
/// with `carried` chunks (palette, transparency, colour data) written in front of the pixels.
pub fn encode(header: &Header, carried: &[([u8; 4], Vec<u8>)], rows: &[u8]) -> Vec<u8> {
    let row_bytes = header.row_bytes();
    let distance = header.filter_distance();

    let mut filtered = Vec::with_capacity(rows.len() + rows.len() / row_bytes.max(1));
    for row in rows.chunks_exact(row_bytes.max(1)) {
        filtered.push(FILTER_SUB);
        for (index, byte) in row.iter().enumerate() {
            let left = index
                .checked_sub(distance)
                .and_then(|at| row.get(at))
                .copied()
                .unwrap_or(0);
            filtered.push(byte.wrapping_sub(left));
        }
    }

    let mut out = Vec::from(SIGNATURE);
    let mut ihdr = Vec::with_capacity(IHDR_LEN);
    ihdr.extend_from_slice(&header.width.to_be_bytes());
    ihdr.extend_from_slice(&header.height.to_be_bytes());
    ihdr.extend_from_slice(&[header.bit_depth as u8, header.color_type as u8, 0, 0, 0]);
    write_chunk(&mut out, *b"IHDR", &ihdr);
    for (kind, payload) in carried {
        write_chunk(&mut out, *kind, payload);
    }
    write_chunk(&mut out, *b"IDAT", &compress_to_vec_zlib(&filtered, COMPRESSION_LEVEL));
    write_chunk(&mut out, *b"IEND", &[]);
    out
}

/// A non-interlaced image without metadata, for tests.
#[cfg(test)]
pub fn encode_plain(width: u32, height: u32, color_type: ColorType, bit_depth: BitDepth, pixels: &[u8]) -> Vec<u8> {
    let header = Header {
        width,
        height,
        color_type,
        bit_depth,
        interlaced: false,
    };
    encode(&header, &[], pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(width: u32, height: u32, color_type: ColorType, bit_depth: BitDepth) -> Header {
        Header {
            width,
            height,
            color_type,
            bit_depth,
            interlaced: false,
        }
    }

    #[test]
    fn row_length_accounts_for_sub_byte_depths() {
        assert_eq!(header(10, 1, ColorType::Grayscale, BitDepth::One).row_bytes(), 2);
        assert_eq!(header(10, 1, ColorType::Rgba, BitDepth::Eight).row_bytes(), 40);
        assert_eq!(header(3, 1, ColorType::Rgb, BitDepth::Sixteen).row_bytes(), 18);
    }

    #[test]
    fn filtering_works_from_whole_bytes_even_for_small_pixels() {
        assert_eq!(header(8, 1, ColorType::Grayscale, BitDepth::One).filter_distance(), 1);
        assert_eq!(header(8, 1, ColorType::Rgb, BitDepth::Sixteen).filter_distance(), 6);
    }

    #[test]
    fn a_depth_the_specification_does_not_allow_is_refused() {
        let mut payload = [0u8; IHDR_LEN];
        payload[3] = 4;
        payload[7] = 4;
        payload[8] = 4;
        payload[9] = ColorType::Rgb as u8;
        assert!(Header::parse(&payload).is_none());
        payload[8] = 8;
        assert!(Header::parse(&payload).is_some());
        payload[3] = 0;
        assert!(Header::parse(&payload).is_none());
    }

    #[test]
    fn interlaced_passes_cover_every_pixel_once() {
        let mut interlaced = header(13, 11, ColorType::Rgb, BitDepth::Eight);
        interlaced.interlaced = true;
        let pixels: usize = interlaced
            .passes()
            .iter()
            .map(|pass| pass.rows * pass.row_bytes / ColorType::Rgb.samples())
            .sum();
        assert_eq!(pixels, 13 * 11);
    }

    #[test]
    fn every_filter_is_undone() {
        let original: Vec<u8> = (0..32u32).map(|index| (index * 37 % 251) as u8).collect();
        let previous: Vec<u8> = (0..32u32).map(|index| (index * 11 % 241) as u8).collect();
        let distance = 3;
        for filter in 0..=MAX_FILTER {
            let filtered: Vec<u8> = (0..original.len())
                .map(|index| {
                    let left = if index >= distance {
                        original[index - distance]
                    } else {
                        0
                    };
                    let upper_left = if index >= distance {
                        previous[index - distance]
                    } else {
                        0
                    };
                    let predicted = match filter {
                        FILTER_NONE => 0,
                        FILTER_SUB => left,
                        FILTER_UP => previous[index],
                        FILTER_AVERAGE => u8::midpoint(left, previous[index]),
                        _ => paeth(left, previous[index], upper_left),
                    };
                    original[index].wrapping_sub(predicted)
                })
                .collect();
            let mut row = filtered;
            assert!(unfilter_row(filter, distance, Some(&previous), &mut row));
            assert_eq!(row, original, "filter {filter}");
        }
        assert!(!unfilter_row(MAX_FILTER + 1, distance, None, &mut [0u8; 4]));
    }
}
