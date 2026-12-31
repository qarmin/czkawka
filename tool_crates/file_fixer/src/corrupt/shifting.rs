//! The damage that is not a plain overwrite or a cut of the tail: scattered flips, content that moves, grows or loses
//! its start.

use std::ops::Range;

use rand::RngExt;
use rand_chacha::ChaCha8Rng;

use super::{DamageKind, DamagedFile};

pub(super) fn apply(original: &[u8], kind: DamageKind, rng: &mut ChaCha8Rng) -> DamagedFile {
    let total = original.len() as u64;
    let from = |start: u64| std::iter::once(start..total).collect::<Vec<_>>();
    let (data, damaged) = match kind {
        DamageKind::FlipBits { count } => flip_bits(original, count, rng),
        DamageKind::Scatter { count, len } => scatter(original, count, len, rng),
        DamageKind::RemoveRange { at, len } => {
            let (start, end) = range(total, at.of(total), len.resolve(total));
            let mut data = original.get(..start).unwrap_or_default().to_vec();
            data.extend_from_slice(original.get(end..).unwrap_or_default());
            (data, from(start as u64))
        }
        DamageKind::InsertGarbage { at, len } => {
            let start = at.of(total) as usize;
            let mut data = original.get(..start).unwrap_or_default().to_vec();
            data.extend((0..len.resolve(total)).map(|_| rng.random::<u8>()));
            data.extend_from_slice(original.get(start..).unwrap_or_default());
            (data, from(start as u64))
        }
        DamageKind::DuplicateRange { at, len } => {
            let (start, end) = range(total, at.of(total), len.resolve(total));
            let mut data = original.get(..end).unwrap_or_default().to_vec();
            data.extend_from_slice(original.get(start..).unwrap_or_default());
            (data, from(end as u64))
        }
        DamageKind::SwapRanges { first, second, len } => {
            let size = len.resolve(total);
            let (a, _) = range(total, first.of(total), size);
            let (b, _) = range(total, second.of(total), size);
            let (low, high) = (a.min(b), a.max(b));
            let size = (size as usize).min(high - low).min(original.len() - high);
            let mut data = original.to_vec();
            for offset in 0..size {
                data.swap(low + offset, high + offset);
            }
            (data, from(low as u64))
        }
        DamageKind::DropHead { len } => {
            let cut = len.resolve(total) as usize;
            (original.get(cut..).unwrap_or_default().to_vec(), from(0))
        }
        DamageKind::AppendGarbage { len } => {
            let mut data = original.to_vec();
            data.extend((0..len.resolve(total.max(1))).map(|_| rng.random::<u8>()));
            (data, Vec::new())
        }
        DamageKind::AppendZeros { len } => {
            let mut data = original.to_vec();
            data.resize(data.len() + len.resolve(total.max(1)) as usize, 0);
            (data, Vec::new())
        }
        DamageKind::TruncateTail { .. }
        | DamageKind::ZeroRange { .. }
        | DamageKind::RandomRange { .. }
        | DamageKind::HeaderNoise { .. } => (original.to_vec(), Vec::new()),
    };
    DamagedFile {
        damaged,
        data,
        truncated_at: None,
        original_len: total,
    }
}

/// `len` bytes from `start`, kept inside the file: (start, end).
fn range(total: u64, start: u64, len: u64) -> (usize, usize) {
    let len = len.max(1).min(total);
    let start = start.min(total.saturating_sub(len));
    (start as usize, (start + len) as usize)
}

fn flip_bits(original: &[u8], count: u32, rng: &mut ChaCha8Rng) -> (Vec<u8>, Vec<Range<u64>>) {
    let mut data = original.to_vec();
    let mut damaged = Vec::new();
    if data.is_empty() {
        return (data, damaged);
    }
    for _ in 0..count {
        let at = rng.random_range(0..data.len());
        if let Some(byte) = data.get_mut(at) {
            *byte ^= 1 << rng.random_range(0..8);
            damaged.push(at as u64..at as u64 + 1);
        }
    }
    damaged.sort_by_key(|range| range.start);
    (data, damaged)
}

fn scatter(original: &[u8], count: u32, len: u64, rng: &mut ChaCha8Rng) -> (Vec<u8>, Vec<Range<u64>>) {
    let mut data = original.to_vec();
    let mut damaged = Vec::new();
    let len = (len as usize).max(1).min(data.len());
    if len == 0 {
        return (data, damaged);
    }
    for _ in 0..count {
        let start = rng.random_range(0..=data.len() - len);
        if let Some(hole) = data.get_mut(start..start + len) {
            hole.fill(0);
            damaged.push(start as u64..(start + len) as u64);
        }
    }
    damaged.sort_by_key(|range| range.start);
    (data, damaged)
}
