use std::io::Cursor;

use png::{BitDepth, ColorType, Encoder};

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
const IDAT_PART: usize = 2048;
const CHUNK_OVERHEAD: usize = 12;

/// A PNG of noise whose pixel data spans several `IDAT` chunks, as real encoders write it: one chunk has no
/// partially trustworthy state to repair.
pub fn noisy_png() -> Vec<u8> {
    let (width, height) = (64u32, 200u32);
    let mut state = 12345u32;
    let pixels: Vec<u8> = (0..width * height * 3)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect();
    let mut encoded = Vec::new();
    let mut encoder = Encoder::new(Cursor::new(&mut encoded), width, height);
    encoder.set_color(ColorType::Rgb);
    encoder.set_depth(BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
    writer.finish().unwrap();
    split_idat(&encoded)
}

fn split_idat(data: &[u8]) -> Vec<u8> {
    let mut out = SIGNATURE.to_vec();
    let mut at = SIGNATURE.len();
    while let Some(header) = data.get(at..at + 8) {
        let length = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
        let kind = [header[4], header[5], header[6], header[7]];
        let Some(payload) = data.get(at + 8..at + 8 + length) else {
            break;
        };
        if kind == *b"IDAT" {
            payload
                .chunks(IDAT_PART)
                .for_each(|piece| append_chunk(&mut out, kind, piece));
        } else {
            append_chunk(&mut out, kind, payload);
        }
        at += length + CHUNK_OVERHEAD;
    }
    out
}

fn append_chunk(out: &mut Vec<u8>, kind: [u8; 4], payload: &[u8]) {
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(&kind);
    out.extend_from_slice(payload);
    let mut covered = kind.to_vec();
    covered.extend_from_slice(payload);
    out.extend_from_slice(&crc32fast::hash(&covered).to_be_bytes());
}
