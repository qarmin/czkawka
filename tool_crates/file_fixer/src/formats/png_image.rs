//! Decoding rows out of a PNG and writing them back, independent of any repair strategy.

use super::{
    deflate,
    png_chunks::{self, Chunk, ChunkStatus, SIGNATURE},
    png_codec::{self, Header, MAX_FILTER},
};
use crate::error::{FixerError, Result};

/// Chunks that describe the image and are carried into a re-encoded file unchanged.
const CARRIED: [[u8; 4]; 10] = [
    *b"PLTE", *b"tRNS", *b"gAMA", *b"cHRM", *b"sRGB", *b"iCCP", *b"pHYs", *b"sBIT", *b"bKGD", *b"cICP",
];

/// One byte more than the image holds: a full output buffer is reported as unfinished even when the stream ends there.
const SPARE_OUTPUT: usize = 1;

type Carried = ([u8; 4], Vec<u8>);

/// Rows recovered from a decode attempt, plus what stopped it.
pub struct PartialDecode {
    pub header: Header,
    carried: Vec<Carried>,
    /// Concatenated raw rows in the image's own colour type and bit depth.
    pub rows: Vec<u8>,
    pub rows_recovered: u32,
    pub declared_height: u32,
    /// `Some` when decoding ended before the last row.
    pub stopped_by: Option<&'static str>,
}

impl PartialDecode {
    pub fn is_complete(&self) -> bool {
        self.stopped_by.is_none() && self.rows_recovered >= self.declared_height
    }
}

struct Parsed {
    header: Header,
    carried: Vec<Carried>,
    stream: Vec<u8>,
}

/// Reads the header, the image-describing chunks and the compressed pixel data.
///
/// Anything that is not a usable chunk is ignored rather than fatal: a malformed text chunk
/// says nothing about the pixels, and a bad checksum matters only when `ignore_crc` is off.
fn parse(data: &[u8], ignore_crc: bool) -> Option<Parsed> {
    if !data.starts_with(&SIGNATURE) {
        return None;
    }
    let chunks = png_chunks::walk(data);
    let (first, rest) = chunks.split_first()?;
    if !first.is(*b"IHDR") || !is_usable(first, ignore_crc) {
        return None;
    }
    let header = Header::parse(data.get(first.data.clone())?)?;

    let mut carried = Vec::new();
    let mut stream = Vec::new();
    for chunk in rest {
        if !ignore_crc && chunk.status == ChunkStatus::Altered {
            return None;
        }
        let payload = data.get(chunk.data.clone())?;
        if chunk.is(*b"IDAT") {
            stream.extend_from_slice(payload);
        } else if !stream.is_empty() || chunk.status == ChunkStatus::Truncated {
            break;
        } else if CARRIED.contains(&chunk.kind) {
            carried.push((chunk.kind, payload.to_vec()));
        }
    }

    let has_palette = carried.iter().any(|(kind, _)| kind == b"PLTE");
    let needs_palette = header.color_type == png_codec::ColorType::Indexed;
    (!stream.is_empty() && (has_palette || !needs_palette)).then_some(Parsed {
        header,
        carried,
        stream,
    })
}

fn is_usable(chunk: &Chunk, ignore_crc: bool) -> bool {
    match chunk.status {
        ChunkStatus::Valid => true,
        ChunkStatus::Altered => ignore_crc,
        ChunkStatus::Truncated => false,
    }
}

fn clamp_limit(allocation_limit: u64) -> usize {
    usize::try_from(allocation_limit).unwrap_or(usize::MAX)
}

/// Decodes as many rows as `data` allows. Returns `None` when even the header is unusable.
pub fn decode_rows(allocation_limit: u64, data: &[u8], ignore_crc: bool) -> Option<PartialDecode> {
    let parsed = parse(data, ignore_crc)?;
    let header = parsed.header;

    // Adam7 rows arrive in pass order and each covers a subset of the image, so a partial
    // interlaced decode cannot be laid out as a shorter progressive image. Those files are
    // left to the whole-image strategies.
    if header.interlaced {
        return None;
    }
    let expected = header
        .stream_bytes()
        .filter(|bytes| *bytes <= clamp_limit(allocation_limit))?;
    let inflated = deflate::inflate(&parsed.stream, expected.saturating_add(SPARE_OUTPUT), true);

    let row_bytes = header.row_bytes();
    let stride = row_bytes + 1;
    let distance = header.filter_distance();
    let available_rows = (inflated.data.len() / stride).min(header.height as usize);

    let mut rows: Vec<u8> = Vec::with_capacity(available_rows * row_bytes);
    let mut bad_filter = false;
    for line in inflated.data.chunks_exact(stride).take(available_rows) {
        let Some((&filter, pixels)) = line.split_first() else {
            break;
        };
        let start = rows.len();
        rows.extend_from_slice(pixels);
        let (done, row) = rows.split_at_mut(start);
        let previous = done.get(start.saturating_sub(row_bytes)..).filter(|_| start > 0);
        if !png_codec::unfilter_row(filter, distance, previous, row) {
            rows.truncate(start);
            bad_filter = true;
            break;
        }
    }
    let rows_recovered = u32::try_from(rows.len() / row_bytes.max(1)).unwrap_or(u32::MAX);

    let stopped_by = if rows_recovered >= header.height {
        None
    } else if bad_filter {
        Some("a row has an invalid filter type")
    } else if inflated.complete {
        Some("the pixel data is shorter than the header says")
    } else {
        Some("the compressed pixel data is damaged or ends early")
    };

    Some(PartialDecode {
        header,
        carried: parsed.carried,
        rows,
        rows_recovered,
        declared_height: header.height,
        stopped_by,
    })
}

/// Checks the whole image in one go, returning its height.
///
/// Used for the health check rather than the row-by-row path, because interlaced images arrive
/// as Adam7 passes there and a healthy one would look unreadable. Pixels are not reconstructed:
/// a complete stream with a valid filter byte on every row is what a healthy file looks like.
pub fn decode_whole(allocation_limit: u64, data: &[u8], ignore_crc: bool) -> Option<u32> {
    let parsed = parse(data, ignore_crc)?;
    let header = parsed.header;
    let expected = header
        .stream_bytes()
        .filter(|bytes| *bytes <= clamp_limit(allocation_limit))?;
    let inflated = deflate::inflate(&parsed.stream, expected.saturating_add(SPARE_OUTPUT), true);
    if !inflated.complete || inflated.data.len() < expected {
        return None;
    }

    let mut offset = 0;
    for pass in header.passes() {
        for _ in 0..pass.rows {
            if *inflated.data.get(offset)? > MAX_FILTER {
                return None;
            }
            offset += pass.row_bytes + 1;
        }
    }
    Some(header.height)
}

/// Writes the recovered rows back out as a standalone PNG of `height` rows, carrying over the
/// palette, transparency and colour metadata of the original.
pub fn encode(decoded: &PartialDecode, height: u32) -> Result<Vec<u8>> {
    let header = Header {
        height,
        interlaced: false,
        ..decoded.header
    };
    let expected = (height as usize).saturating_mul(header.row_bytes());
    let rows = decoded
        .rows
        .get(..expected)
        .ok_or_else(|| FixerError::malformed("<png>", "recovered rows are shorter than the requested height"))?;
    Ok(png_codec::encode(&header, &decoded.carried, rows))
}

#[cfg(test)]
const TEST_LIMIT: u64 = 1 << 28;

/// Pixels of a whole, non-interlaced image, for tests to compare.
#[cfg(test)]
pub fn decode_pixels(data: &[u8]) -> Option<(Header, Vec<u8>)> {
    let decoded = decode_rows(TEST_LIMIT, data, false).filter(PartialDecode::is_complete)?;
    Some((decoded.header, decoded.rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::png_codec::{BitDepth, ColorType};

    fn image(width: u32, height: u32, color_type: ColorType, bit_depth: BitDepth) -> (Header, Vec<u8>) {
        let header = Header {
            width,
            height,
            color_type,
            bit_depth,
            interlaced: false,
        };
        let rows = (0..header.row_bytes() * height as usize)
            .map(|index| (index * 7 % 251) as u8)
            .collect();
        (header, rows)
    }

    #[test]
    fn every_layout_survives_an_encode_and_decode() {
        for (color, depth) in [
            (ColorType::Rgba, BitDepth::Eight),
            (ColorType::Rgb, BitDepth::Sixteen),
            (ColorType::Grayscale, BitDepth::One),
            (ColorType::GrayscaleAlpha, BitDepth::Eight),
        ] {
            let (header, rows) = image(13, 9, color, depth);
            let encoded = png_codec::encode(&header, &[], &rows);
            let (decoded_header, decoded_rows) = decode_pixels(&encoded).expect("decodes");
            assert_eq!(decoded_header, header);
            assert_eq!(decoded_rows, rows, "{color:?} {depth:?}");
        }
    }

    #[test]
    fn a_palette_is_carried_and_required() {
        let (header, rows) = image(8, 4, ColorType::Indexed, BitDepth::Four);
        let palette = (*b"PLTE", vec![10u8; 48]);

        let with = png_codec::encode(&header, std::slice::from_ref(&palette), &rows);
        assert!(decode_pixels(&with).is_some());
        assert!(decode_pixels(&png_codec::encode(&header, &[], &rows)).is_none());

        let decoded = decode_rows(TEST_LIMIT, &with, false).expect("decodes");
        let again = encode(&decoded, header.height).expect("encodes");
        assert_eq!(decode_pixels(&again).map(|(_, pixels)| pixels), Some(rows));
        assert!(png_chunks::walk(&again).iter().any(|chunk| chunk.is(*b"PLTE")));
    }

    #[test]
    fn a_bad_checksum_matters_only_when_asked_for() {
        let (header, rows) = image(8, 8, ColorType::Rgb, BitDepth::Eight);
        let mut data = png_codec::encode(&header, &[], &rows);
        let last_idat = png_chunks::walk(&data).into_iter().rfind(|c| c.is(*b"IDAT")).unwrap();
        data[last_idat.data.end] ^= 0xFF;

        assert!(decode_whole(TEST_LIMIT, &data, false).is_none());
        assert_eq!(decode_whole(TEST_LIMIT, &data, true), Some(8));
    }
}
