//! Finding video NAL units in media data that has lost its index.
//!
//! Samples in an MP4 are length-prefixed, which makes video self-delimiting: a four-byte
//! length followed by a valid NAL header is a strong signal. Audio is not - AAC in an MP4 is
//! stored raw, with no sync word - so the interleaved audio chunks can only be stepped over,
//! by searching forward for the next position that looks like video.
//!
//! The signal alone is not enough. A random four bytes will occasionally read as a plausible
//! length, and accepting one swallows hundreds of kilobytes of real data. Three constraints
//! from the reference profile fix that, and each was added because a measured run needed it:
//!
//! - per-type length limits, because an access-unit delimiter is two bytes and never 94 KB;
//! - the slice header, whose first fields must say "first macroblock, sane slice type, a
//!   parameter set this stream actually has";
//! - one-step consistency: what follows a unit must be another unit, or an audio-sized gap
//!   and then a unit.
//!
//! Both H.264 and HEVC are read, and nothing about them is shared by accident: the header is
//! one byte against two, the type sits in different bits, the numbering is unrelated, and the
//! slice header opens with different fields. The codec comes from the profile rather than
//! being sniffed per unit, because every one of those differences turns a stream read as the
//! wrong codec into plausible-looking nonsense rather than an obvious failure.
//!
//! Measured on `tmp/a.mp4`: 799 of 830 sample starts found, 16 false positives.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ops::Range,
    time::Instant,
};

use super::{
    mp4_picture_size,
    mp4_profile::{MAX_VERIFIED_NAL_SIZE, Profile, VideoCodec},
    mp4_slice, mp4_sps,
};
use crate::io::read_u32_be;

/// How far to search for the next video unit when stepping over an audio chunk.
///
/// Measured on the sample, the gaps between consecutive video samples run 268 to 1135 bytes.
/// Four kilobytes leaves room for a longer audio run; sixteen was tried and made the false
/// positive rate worse.
const MAX_AUDIO_GAP: usize = 4096;
/// How many steps of the search pass between two looks at the clock.
const STEPS_PER_CLOCK_CHECK: u32 = 1024;
thread_local! {
    static DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
    static STEPS: Cell<u32> = const { Cell::new(0) };
    static EXPIRED: Cell<bool> = const { Cell::new(false) };
    static LARGE_SLICE_MEMO: RefCell<Option<HashMap<usize, bool>>> = const { RefCell::new(None) };
}

/// Keeps the verdicts on large slices of one scan, which is the only place they hold: they depend on the data, the end
/// of the region and the profile, all fixed for the scan.
///
/// Verifying a large slice looks for other large slices inside it, and those do the same, so without this the same
/// offsets were verified again for every candidate around them and a 1 MB file took minutes.
struct LargeSliceMemo;

impl LargeSliceMemo {
    fn begin() -> Self {
        LARGE_SLICE_MEMO.replace(Some(HashMap::new()));
        Self
    }
}

impl Drop for LargeSliceMemo {
    fn drop(&mut self) {
        LARGE_SLICE_MEMO.replace(None);
    }
}

fn memoized_verdict(offset: usize, compute: impl FnOnce() -> bool) -> bool {
    let known = LARGE_SLICE_MEMO.with_borrow(|memo| memo.as_ref().and_then(|memo| memo.get(&offset).copied()));
    if let Some(verdict) = known {
        return verdict;
    }
    let verdict = compute();
    LARGE_SLICE_MEMO.with_borrow_mut(|memo| {
        if let Some(memo) = memo {
            memo.insert(offset, verdict);
        }
    });
    verdict
}

/// Makes every scan on this thread give up once the deadline passes or the operation is cancelled, until dropped.
///
/// A scan is quadratic on a stream its profile does not describe (a look-alike unit is re-verified against every byte
/// it swallows), and the caller can only check its budget between scans, so one scan alone outlived a 20 s budget by
/// minutes. The result of an abandoned scan is incomplete, which is fine: the budget being gone discards it.
pub struct ScanDeadline {
    previous: Option<Instant>,
}

impl ScanDeadline {
    pub fn install(deadline: Option<Instant>) -> Self {
        EXPIRED.set(false);
        Self {
            previous: DEADLINE.replace(deadline),
        }
    }
}

impl Drop for ScanDeadline {
    fn drop(&mut self) {
        DEADLINE.set(self.previous);
        EXPIRED.set(false);
    }
}

/// Cheap enough to call per step: the clock is read once per [`STEPS_PER_CLOCK_CHECK`] calls.
fn expired() -> bool {
    if EXPIRED.get() {
        return true;
    }
    let steps = STEPS.get().wrapping_add(1);
    STEPS.set(steps);
    if !steps.is_multiple_of(STEPS_PER_CLOCK_CHECK) {
        return false;
    }
    let over = DEADLINE.get().is_some_and(|deadline| Instant::now() >= deadline) || crate::cancel::is_cancelled();
    EXPIRED.set(over);
    over
}
/// How far a slice may vouch for the sample before it when a long audio chunk sits between them.
const MAX_LONG_AUDIO_GAP: usize = 256 * 1024;

/// Minimal exponential-Golomb reader, enough for the first fields of a slice header.
pub struct BitReader<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    pub fn bit(&mut self) -> Option<u32> {
        let byte = *self.data.get(self.position / 8)?;
        let bit = u32::from((byte >> (7 - self.position % 8)) & 1);
        self.position += 1;
        Some(bit)
    }

    pub const fn position(&self) -> usize {
        self.position
    }

    pub fn bits(&mut self, count: u32) -> Option<u32> {
        (0..count).try_fold(0u32, |value, _| Some((value << 1) | self.bit()?))
    }

    /// `se(v)`: the `ue(v)` code mapped to alternating positive and negative values.
    pub fn signed_exp_golomb(&mut self) -> Option<i32> {
        let code = i64::from(self.unsigned_exp_golomb()?);
        let magnitude = i32::try_from((code + 1) / 2).ok()?;
        Some(if code % 2 == 1 { magnitude } else { -magnitude })
    }

    /// `ue(v)`: leading zeros give the width, the value follows.
    pub fn unsigned_exp_golomb(&mut self) -> Option<u32> {
        let mut leading = 0u32;
        while self.bit()? == 0 {
            leading += 1;
            if leading > 31 {
                return None;
            }
        }
        let mut value = 0u32;
        for _ in 0..leading {
            value = (value << 1) | self.bit()?;
        }
        Some((1u32 << leading) - 1 + value)
    }
}

/// An access-unit delimiter carries one or two bytes of payload; anything larger is a false
/// match. Three covers HEVC, whose header is a byte longer than H.264's.
const MAX_DELIMITER_SIZE: u32 = 3;
/// Real SEI messages (encoder settings, timecodes, captions) are well under this; the old 64 KiB
/// ceiling let one chance match swallow forty kilobytes of video.
const MAX_SUPPLEMENTAL_SIZE: u32 = 4096;
const MAX_SLICE_TYPE: u32 = 9;
/// Real parameter sets are a few dozen to a few hundred bytes; a VUI-heavy HEVC SPS stays below this.
const MAX_PARAMETER_SET_SIZE: u32 = 1024;
const MIN_PARAMETER_SET_SIZE: u32 = 4;
const MAX_SEQUENCE_PARAMETER_SET_ID: u32 = 31;
/// `profile_idc` values an H.264 SPS may legally open with.
const H264_PROFILE_IDCS: [u8; 16] = [44, 66, 77, 83, 86, 88, 100, 110, 118, 122, 128, 134, 135, 138, 139, 244];

/// What a NAL unit is for, once its codec-specific type number has been read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitKind {
    Slice {
        keyframe: bool,
    },
    SupplementalInfo,
    Delimiter,
    /// VPS, SPS or PPS sent in-band, which an encoder repeats (and sometimes changes) mid-stream.
    ParameterSet,
}

impl UnitKind {
    pub fn is_slice(self) -> bool {
        matches!(self, Self::Slice { .. })
    }

    pub fn is_keyframe(self) -> bool {
        self == Self::Slice { keyframe: true }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoUnit {
    /// The unit's payload, excluding its length prefix.
    pub payload: Range<usize>,
    pub kind: UnitKind,
}

impl VideoUnit {
    pub fn is_slice(&self) -> bool {
        self.kind.is_slice()
    }

    pub fn is_keyframe(&self) -> bool {
        self.kind.is_keyframe()
    }

    /// Whether the unit is needed to decode. Supplemental info and delimiters are not, and
    /// dropping them removes a whole class of complaint from a rebuilt stream.
    pub fn is_required(&self) -> bool {
        self.is_slice() || self.kind == UnitKind::ParameterSet
    }
}

#[derive(Debug, Clone)]
pub struct ScanReport {
    pub units: Vec<VideoUnit>,
    /// How many times the scan had to search forward past an audio chunk.
    pub resynchronizations: u32,
    /// Offset the scan stopped at, which is the end of the data when it read everything.
    pub stopped_at: usize,
}

impl ScanReport {
    pub fn slices(&self) -> usize {
        self.units.iter().filter(|unit| unit.is_slice()).count()
    }

    pub fn keyframes(&self) -> usize {
        self.units.iter().filter(|unit| unit.is_keyframe()).count()
    }
}

/// Bytes of NAL header this codec puts in front of a unit's payload.
fn header_len(codec: VideoCodec) -> usize {
    match codec {
        VideoCodec::H264 => 1,
        VideoCodec::Hevc => 2,
    }
}

/// What the unit starting at `at` is, or `None` when those bytes are not a header the scanner
/// collects.
fn classify(data: &[u8], at: usize, codec: VideoCodec) -> Option<UnitKind> {
    let header = *data.get(at)?;
    // The forbidden zero bit is exactly that; a set one means this is not a NAL header.
    if header & 0x80 != 0 {
        return None;
    }
    match codec {
        // nal_ref_idc is fixed by the standard for everything except plain slices, which alone
        // rejects three quarters of the SEI-looking bytes found in audio.
        VideoCodec::H264 => match (header & 0x1F, (header >> 5) & 0x03) {
            (1, _) => Some(UnitKind::Slice { keyframe: false }),
            (5, 1..) => Some(UnitKind::Slice { keyframe: true }),
            (6, 0) => Some(UnitKind::SupplementalInfo),
            (7 | 8, 1..) => Some(UnitKind::ParameterSet),
            (9, 0) => Some(UnitKind::Delimiter),
            _ => None,
        },
        VideoCodec::Hevc if is_base_layer(data, at) => match (header >> 1) & 0x3F {
            0..=9 => Some(UnitKind::Slice { keyframe: false }),
            16..=21 => Some(UnitKind::Slice { keyframe: true }),
            32..=34 => Some(UnitKind::ParameterSet),
            35 => Some(UnitKind::Delimiter),
            39 | 40 => Some(UnitKind::SupplementalInfo),
            _ => None,
        },
        VideoCodec::Hevc => None,
    }
}

/// Whether an HEVC header names layer zero with a legal temporal id.
///
/// The layer id spans the low bit of the first header byte and the top five of the second, and
/// the temporal id in the remaining three bits is stored plus one, so it is never zero. A
/// camera does not write scalable streams, so insisting on the base layer costs nothing and
/// leaves only seven of 65,536 two-byte values plausible.
fn is_base_layer(data: &[u8], at: usize) -> bool {
    data.get(at).is_some_and(|header| header & 0x01 == 0) && data.get(at + 1).is_some_and(|byte| (1..=7).contains(byte))
}

/// Whether these bytes can be the header of any legal NAL unit, parameter sets included.
///
/// Wider than [`classify`] on purpose: a real sample begins with a parameter set often enough
/// that a check for "does this index address NAL units at all" must accept one.
pub fn header_is_plausible(data: &[u8], at: usize, codec: VideoCodec) -> bool {
    let Some(&header) = data.get(at) else {
        return false;
    };
    if header & 0x80 != 0 {
        return false;
    }
    match codec {
        VideoCodec::H264 => (1..=12).contains(&(header & 0x1F)),
        VideoCodec::Hevc => matches!((header >> 1) & 0x3F, 0..=9 | 16..=21 | 32..=40) && is_base_layer(data, at),
    }
}

/// Whether a slice must open a picture or may continue one that is already under way.
///
/// Encoders that cut a picture into several slices (many hardware encoders do) write each as its
/// own unit. Requiring `first_mb_in_slice == 0` everywhere kept only the top band of every
/// such picture and the decoder filled the rest with grey. A continuation is only believed when
/// it starts exactly where the previous unit ended, which a stray byte pattern does not do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SliceStart {
    Picture,
    Continuation,
}

impl SliceStart {
    fn accepts_h264_first_macroblock(self, first_macroblock: u32) -> bool {
        match self {
            Self::Picture => first_macroblock == 0,
            Self::Continuation => first_macroblock <= MAX_FIRST_MACROBLOCK,
        }
    }

    fn accepts_hevc_first_in_picture(self, first_in_picture: bool) -> bool {
        self == Self::Continuation || first_in_picture
    }
}

/// A fully checked slice above this is still tested for swallowing real data: a false header
/// that parses by chance needs a long claimed length to cover the next real slice, and such a
/// length is far more likely to be wrong than a real picture of that size.
const MIN_TRUSTED_CHECKED_SLICE: u32 = 1 << 16;

/// A real picture grows with its area, so the limit does too: a 4K or tall phone P frame passes 64 KiB.
const TRUSTED_SLICE_BYTES_PER_MACROBLOCK: u32 = 24;

fn max_trusted_checked_slice(profile: &Profile) -> u32 {
    let macroblocks = profile
        .sequence_parameter_sets
        .first()
        .and_then(|sps| mp4_picture_size::size_of(sps))
        .map_or(0, mp4_picture_size::PictureSize::macroblocks);
    macroblocks
        .saturating_mul(TRUSTED_SLICE_BYTES_PER_MACROBLOCK)
        .clamp(MIN_TRUSTED_CHECKED_SLICE, MAX_VERIFIED_NAL_SIZE)
}

/// A slice shorter than this is not believed on continuity alone; audio chunks open with short
/// "slices" by chance far more often than a real picture is that small.
const MIN_UNCONFIRMED_SLICE: u32 = 24;

/// 8K video has about 130,000 macroblocks; anything larger is not an address.
const MAX_FIRST_MACROBLOCK: u32 = 1 << 17;

/// Reads the length and header at `offset`, returning the payload length when it is plausible.
fn unit_at(data: &[u8], offset: usize, end: usize, profile: &Profile, start: SliceStart) -> Option<(u32, UnitKind)> {
    if offset + 8 > end {
        return None;
    }
    let length = read_u32_be(data, offset)?;
    if length < 2 || offset as u64 + 4 + u64::from(length) > end as u64 {
        return None;
    }

    let kind = classify(data, offset + 4, profile.codec)?;
    match kind {
        UnitKind::Delimiter if length <= MAX_DELIMITER_SIZE => Some((length, kind)),
        UnitKind::SupplementalInfo if length <= MAX_SUPPLEMENTAL_SIZE => Some((length, kind)),
        UnitKind::ParameterSet
            if (MIN_PARAMETER_SET_SIZE..=MAX_PARAMETER_SET_SIZE).contains(&length)
                && parameter_set_is_plausible(
                    data,
                    offset + 4,
                    length as usize,
                    profile.codec,
                    &profile.picture_parameter_set_ids,
                )
                && data
                    .get(offset + 4..offset + 4 + length as usize)
                    .is_some_and(|unit| parameter_set_is_trusted(unit, profile)) =>
        {
            Some((length, kind))
        }
        UnitKind::Slice { .. }
            if slice_header_is_sane(data, offset, profile, start)
                && (length <= profile.max_nal_size()
                    || is_verified_large_slice(data, offset, length, end, kind, profile)) =>
        {
            Some((length, kind))
        }
        _ => None,
    }
}

/// Structural check of an in-band parameter set, so random bytes that merely carry the right type bits are refused.
fn parameter_set_is_plausible(data: &[u8], at: usize, length: usize, codec: VideoCodec, profile_ids: &[u32]) -> bool {
    let Some(unit @ &[first, second, ..]) = data.get(at..at + length) else {
        return false;
    };
    let payload = |skip: usize| unit.get(skip..).unwrap_or_default();
    match codec {
        VideoCodec::H264 => {
            if first & 0x1F == 7 {
                first & 0x60 != 0 && H264_PROFILE_IDCS.contains(&second)
            } else {
                let mut reader = BitReader::new(payload(1));
                reader.unsigned_exp_golomb().is_some_and(|id| profile_ids.contains(&id))
                    && reader
                        .unsigned_exp_golomb()
                        .is_some_and(|id| id <= MAX_SEQUENCE_PARAMETER_SET_ID)
            }
        }
        VideoCodec::Hevc => {
            if (first >> 1) & 0x3F != 34 {
                return true;
            }
            let mut reader = BitReader::new(payload(2));
            reader.unsigned_exp_golomb().is_some_and(|id| profile_ids.contains(&id))
                && reader
                    .unsigned_exp_golomb()
                    .is_some_and(|id| id <= MAX_SEQUENCE_PARAMETER_SET_ID)
        }
    }
}

/// Whether an in-band parameter set may enter the rebuilt stream.
///
/// Cameras rewrite VPS, SPS and PPS in front of every keyframe and the bytes drift between
/// them (timing fields, initial QP), so keeping only the first set garbles or drops the later
/// pictures. A sequence set decides the picture size, so a changed one must still describe the
/// same size as a set the profile carries; a stray one that passed the structure check would
/// otherwise shrink the picture to a few pixels for the rest of the file.
fn parameter_set_is_trusted(unit: &[u8], profile: &Profile) -> bool {
    if profile.codec == VideoCodec::H264 && unit.first().is_some_and(|header| header & 0x1F == 8) {
        return mp4_slice::picture_set_is_consistent(unit, profile);
    }
    let is_sequence_set = match profile.codec {
        VideoCodec::H264 => unit.first().is_some_and(|header| header & 0x1F == 7),
        VideoCodec::Hevc => unit.first().is_some_and(|header| (header >> 1) & 0x3F == 33),
    };
    if !is_sequence_set {
        return true;
    }
    if profile.sequence_parameter_sets.iter().any(|set| set == unit) {
        return true;
    }
    let Some(size) = mp4_sps::dimensions(unit, profile.codec) else {
        return false;
    };
    profile
        .sequence_parameter_sets
        .iter()
        .any(|set| mp4_sps::dimensions(set, profile.codec) == Some(size))
}

/// Checks the fields that open a slice header.
///
/// The question is the same in both codecs - is this the first slice of a picture, does it name
/// a parameter set this stream actually carries - but the fields that answer it are not. H.264
/// opens with `first_mb_in_slice`, `slice_type` and `pic_parameter_set_id`, all `ue(v)`; HEVC
/// opens with a single flag, a second flag present only on a random-access picture, and then
/// the parameter set id. Together these reject almost everything that merely looked like a
/// length.
fn slice_header_is_sane(data: &[u8], offset: usize, profile: &Profile, start: SliceStart) -> bool {
    let header_at = offset + 4;
    let body = header_at + header_len(profile.codec);
    let Some(payload) = data.get(body..(body + 8).min(data.len())) else {
        return false;
    };
    let mut reader = BitReader::new(payload);

    match profile.codec {
        VideoCodec::H264 => {
            if !reader
                .unsigned_exp_golomb()
                .is_some_and(|first_macroblock| start.accepts_h264_first_macroblock(first_macroblock))
            {
                return false;
            }
            if reader.unsigned_exp_golomb().is_none_or(|kind| kind > MAX_SLICE_TYPE) {
                return false;
            }
        }
        VideoCodec::Hevc => {
            if !reader
                .bit()
                .is_some_and(|first_in_picture| start.accepts_hevc_first_in_picture(first_in_picture == 1))
            {
                return false;
            }
            let Some(&header) = data.get(header_at) else {
                return false;
            };
            // A random-access picture carries one extra flag before the parameter set id.
            if (16..=23).contains(&((header >> 1) & 0x3F)) && reader.bit().is_none() {
                return false;
            }
        }
    }
    if !reader
        .unsigned_exp_golomb()
        .is_some_and(|id| profile.accepts_parameter_set_id(id))
    {
        return false;
    }
    profile.codec != VideoCodec::H264 || mp4_slice::header_is_valid(data, header_at, profile) != Some(false)
}

/// A unit is only accepted when what follows it also makes sense.
fn accept_at(data: &[u8], offset: usize, end: usize, profile: &Profile) -> Option<(u32, UnitKind)> {
    let (length, kind) = unit_at(data, offset, end, profile, SliceStart::Picture)?;
    let next = offset + 4 + length as usize;
    if accept_near(data, offset, end, profile).is_some() {
        return Some((length, kind));
    }
    // The recording may simply stop after this sample, with only an audio chunk behind it.
    let ends_the_recording = kind.is_slice() && next + MAX_LONG_AUDIO_GAP >= end;
    (ends_the_recording || slice_follows_after_long_audio(data, next, end, profile)).then_some((length, kind))
}

/// Like [`accept_at`] but the next unit must follow within an ordinary interleaving gap.
fn accept_near(data: &[u8], offset: usize, end: usize, profile: &Profile) -> Option<(u32, UnitKind)> {
    let (length, kind) = unit_at(data, offset, end, profile, SliceStart::Picture)?;
    let next = offset + 4 + length as usize;

    if next >= end || unit_at(data, next, end, profile, SliceStart::Continuation).is_some() {
        return Some((length, kind));
    }
    (1..MAX_AUDIO_GAP)
        .any(|gap| next + gap < end && unit_at(data, next + gap, end, profile, SliceStart::Picture).is_some())
        .then_some((length, kind))
}

/// A slice above the ceiling set by the reference, which may simply be a calmer recording than
/// this one: believed only when its header parses against the stream's own parameter sets and
/// another unit follows within an interleaving gap.
fn is_verified_large_slice(
    data: &[u8],
    offset: usize,
    length: u32,
    end: usize,
    kind: UnitKind,
    profile: &Profile,
) -> bool {
    length <= MAX_VERIFIED_NAL_SIZE
        && memoized_verdict(offset, || {
            is_verified_slice(data, offset, kind, profile)
                && unit_follows_soon(data, offset + 4 + length as usize, end, profile)
                && !swallows_a_slice_within(data, offset, length, end, MAX_LONG_AUDIO_GAP, profile)
        })
}

/// H.264 slices are verified by their whole header; HEVC headers are not parsed beyond the first
/// fields, so any slice that passed the unit checks counts and the other conditions carry the proof.
fn is_verified_slice(data: &[u8], offset: usize, kind: UnitKind, profile: &Profile) -> bool {
    match profile.codec {
        VideoCodec::H264 => is_fully_checked_slice(data, offset, kind, profile),
        VideoCodec::Hevc => kind.is_slice(),
    }
}

/// Whether a unit starts at `next`, or a verified slice after an ordinary interleaving gap.
fn unit_follows_soon(data: &[u8], next: usize, end: usize, profile: &Profile) -> bool {
    next >= end
        || unit_at(data, next, end, profile, SliceStart::Continuation).is_some()
        || (1..MAX_AUDIO_GAP).any(|gap| {
            let at = next + gap;
            at < end
                && unit_at(data, at, end, profile, SliceStart::Picture)
                    .is_some_and(|(_, kind)| is_verified_slice(data, at, kind, profile))
        })
}

/// A slice whose whole header parsed against the stream's own parameter sets is trusted over
/// anything found inside it: random bytes satisfy that parse about once in a million, which a
/// nested look-alike (accepted through a generous audio gap) does not outweigh.
fn is_fully_checked_slice(data: &[u8], offset: usize, kind: UnitKind, profile: &Profile) -> bool {
    kind.is_slice()
        && profile.codec == VideoCodec::H264
        && mp4_slice::header_is_valid(data, offset + 4, profile) == Some(true)
}

/// Whether another valid unit starts exactly where this one ends. Two coincidences in a row are
/// far less likely than one, and a nested look-alike that merely reaches a unit across an audio
/// gap does not have this property.
fn continues_immediately(data: &[u8], offset: usize, length: u32, end: usize, profile: &Profile) -> bool {
    let next = offset + 4 + length as usize;
    next < end && unit_at(data, next, end, profile, SliceStart::Continuation).is_some()
}

/// Whether a well-supported slice starts inside the claimed unit.
///
/// The nested slice must be followed directly by another unit, so a look-alike that only reaches
/// one across an audio gap does not count. Entropy-coded data holds such a pair only by chance
/// (about one in 20 million positions squared), while a false unit that swallowed the start of
/// real samples holds them by construction. Found on a
/// 9 MB recording: one stray "keyframe" 58 KB long took three real samples with it.
fn swallows_a_slice(data: &[u8], offset: usize, length: u32, end: usize, profile: &Profile) -> bool {
    swallows_a_slice_within(data, offset, length, end, usize::MAX, profile)
}

/// Whether a real slice starts inside this unit's own length prefix: the prefix is then the tail of
/// an audio chunk plus the first bytes of that slice. Held to the strict test, because a unit
/// whose own bytes overlap the prefix can pass the lenient one by accident.
fn overlaps_a_slice(data: &[u8], offset: usize, end: usize, profile: &Profile) -> bool {
    (offset + 1..offset + 5).any(|inner| {
        could_open_a_slice(data, inner + 4, profile.codec)
            && unit_at(data, inner, end, profile, SliceStart::Picture).is_some_and(|(_, kind)| {
                kind.is_slice()
                    && is_fully_checked_slice(data, inner, kind, profile)
                    && accept_near(data, inner, end, profile).is_some()
            })
    })
}

/// [`swallows_a_slice`] looking only at the first `reach` bytes of the unit.
fn swallows_a_slice_within(
    data: &[u8],
    offset: usize,
    length: u32,
    end: usize,
    reach: usize,
    profile: &Profile,
) -> bool {
    let unit_end = (offset + 4 + length as usize)
        .min(end)
        .min(offset.saturating_add(reach));
    (offset + 5..unit_end).any(|inner| {
        expired()
            || could_open_a_slice(data, inner + 4, profile.codec)
                && unit_at(data, inner, end, profile, SliceStart::Picture).is_some_and(|(inner_length, kind)| {
                    kind.is_slice()
                        && (continues_immediately(data, inner, inner_length, end, profile)
                            || (is_fully_checked_slice(data, inner, kind, profile)
                                && accept_near(data, inner, end, profile).is_some()))
                })
    })
}

/// Interleaved audio chunks run to tens of kilobytes, so a lone video sample between two of
/// them has nothing valid within [`MAX_AUDIO_GAP`]. Measured on files from three encoders,
/// rejecting those dropped 7 to 24 percent of the video, keyframes included. Only a slice may
/// vouch from that far away: delimiters and SEI are too weakly constrained to survive the wider
/// search.
fn slice_follows_after_long_audio(data: &[u8], from: usize, end: usize, profile: &Profile) -> bool {
    let limit = (from + MAX_LONG_AUDIO_GAP).min(end);
    (from + MAX_AUDIO_GAP..limit).any(|candidate| {
        could_open_a_slice(data, candidate + 4, profile.codec)
            && unit_at(data, candidate, end, profile, SliceStart::Picture).is_some_and(|(_, kind)| kind.is_slice())
    })
}

/// Could the bytes at `at` open a slice NAL unit?
///
/// The cheap test that makes scanning a whole recording for the next slice affordable: most
/// positions are rejected by one comparison, and only the survivors pay for a header check.
/// H.264 admits eight byte values out of 256; HEVC admits sixteen, narrowed again by a second
/// byte that must carry a base-layer temporal id.
fn could_open_a_slice(data: &[u8], at: usize, codec: VideoCodec) -> bool {
    classify(data, at, codec).is_some_and(UnitKind::is_slice)
}

/// Finds where video resumes after a gap, widening the search only once it has to.
///
/// The wide stage additionally insists on landing on a slice. Supplemental info and delimiters
/// are short and weakly constrained, so over a megabyte of audio one of them matches by
/// accident regularly; a slice has to pass the header check as well, which does not.
///
/// It also searches to the end of the media rather than giving up at a fixed distance. A carve
/// is a region of disk, not a file: it can hold a still image, a stretch of another recording,
/// or a hole where a fragment went missing, and any of those is wider than an interleaving gap.
/// Measured over three carves from a `PhotoRec` collection, lifting the old one-megabyte limit
/// took the recovery from 505, 1,864 and 846 frames to 3,001, 9,245 and 3,911 - four to six
/// times as much real video, confirmed by looking at the frames - while the decoder's
/// complaints grew from 1, 79 and 428 to 75, 360 and 2,011.
fn resynchronize(data: &[u8], offset: usize, end: usize, profile: &Profile) -> Option<usize> {
    let close = (1..MAX_AUDIO_GAP)
        .map(|gap| offset + gap)
        .find(|&candidate| candidate < end && accept_at(data, candidate, end, profile).is_some());
    if close.is_some() {
        return close;
    }

    let mut candidate = offset + MAX_AUDIO_GAP;
    while candidate + 5 < end {
        if expired() {
            return None;
        }
        if could_open_a_slice(data, candidate + 4, profile.codec)
            && accept_at(data, candidate, end, profile).is_some_and(|(_, kind)| kind.is_slice())
        {
            return Some(candidate);
        }
        candidate += 1;
    }
    None
}

/// Walks the media data, collecting the video units it can identify.
pub fn scan(data: &[u8], mdat: Range<usize>, profile: &Profile) -> ScanReport {
    let _memo = LargeSliceMemo::begin();
    let end = mdat.end.min(data.len());
    let mut units = Vec::new();
    let mut offset = mdat.start;
    let mut resynchronizations = 0u32;

    let mut previous_end = mdat.start;
    let trusted_slice_limit = max_trusted_checked_slice(profile);

    while offset < end && !expired() {
        // A unit that starts exactly where the previous one ended needs no lookahead: the last
        // video sample before an audio chunk is followed by audio, which no lookahead can
        // validate, and losing it takes the keyframe (and every frame predicted from it) with it.
        let continued = (offset == previous_end)
            .then(|| unit_at(data, offset, end, profile, SliceStart::Continuation))
            .flatten()
            .filter(|&(length, kind)| kind.is_slice() && length >= MIN_UNCONFIRMED_SLICE);
        let accepted = continued.or_else(|| accept_at(data, offset, end, profile));
        let accepted = accepted.filter(|&(length, kind)| {
            (length <= trusted_slice_limit && is_fully_checked_slice(data, offset, kind, profile))
                || continues_immediately(data, offset, length, end, profile)
                || !swallows_a_slice(data, offset, length, end, profile)
        });
        let accepted = accepted.filter(|_| continued.is_some() || !overlaps_a_slice(data, offset, end, profile));
        if let Some((length, kind)) = accepted {
            units.push(VideoUnit {
                payload: offset + 4..offset + 4 + length as usize,
                kind,
            });
            offset += 4 + length as usize;
            previous_end = offset;
            continue;
        }

        let Some(next) = resynchronize(data, offset, end, profile) else {
            break;
        };
        offset = next;
        resynchronizations += 1;
    }

    drop_orphaned_pictures(&mut units, data, profile);
    ScanReport {
        units,
        resynchronizations,
        stopped_at: offset,
    }
}

/// Removes the pictures that predict from a picture the scan did not recover.
///
/// The decoder does not reject them: it conceals the missing reference with grey or with an
/// older picture and shows a smeared frame that is neither an error nor a recording. `frame_num`
/// counts reference pictures, so a jump means one is gone, and everything up to the next
/// picture that decodes on its own is built on it. Only H.264 is followed; a stream with no such
/// starting point at all is left alone rather than emptied.
fn drop_orphaned_pictures(units: &mut Vec<VideoUnit>, data: &[u8], profile: &Profile) {
    if profile.codec != VideoCodec::H264 {
        return;
    }
    let facts: Vec<Option<mp4_slice::PictureFacts>> = units
        .iter()
        .map(|unit| {
            unit.is_slice()
                .then(|| mp4_slice::picture_facts(data, unit.payload.start, profile))
                .flatten()
        })
        .collect();
    if !facts.iter().flatten().any(|picture| picture.is_sync_point) {
        return;
    }

    let mut last_reference: Option<u32> = None;
    let mut broken = true;
    let mut dropping = false;
    let mut previous_end = None;
    let keep: Vec<bool> = units
        .iter()
        .zip(&facts)
        .map(|(unit, picture)| {
            let hole =
                previous_end.is_some_and(|end: usize| unit.payload.start.saturating_sub(end + 4) > MAX_LONG_AUDIO_GAP);
            previous_end = Some(unit.payload.end);
            let Some(picture) = picture else {
                return !dropping || !unit.is_slice();
            };
            if picture.opens_picture {
                // A short frame_num wraps after a few lost pictures, so a hole in the data counts too.
                let in_sequence = !hole
                    && last_reference.is_some_and(|last| {
                        picture.frame_num == last || picture.frame_num == (last + 1) % picture.frame_num_modulus
                    });
                if picture.is_sync_point {
                    broken = false;
                } else if !in_sequence {
                    broken = true;
                }
                dropping = broken;
                if !dropping && picture.is_reference {
                    last_reference = Some(picture.frame_num);
                }
            }
            !dropping
        })
        .collect();
    let mut keep = keep.into_iter();
    units.retain(|_| keep.next().unwrap_or(true));
}

/// Writes the recovered units as an Annex-B elementary stream.
///
/// Producing a byte stream rather than a rebuilt `moov` is deliberate: vidia can turn this
/// into a correct container, and hand-writing sample tables would add a large surface of
/// fiddly, easy-to-get-subtly-wrong code for no gain.
///
/// Streamed into the writer rather than returned as a `Vec`, because the stream is as large as
/// the media it came from. Measured on a real carved collection: building it in memory cost
/// 10.5 GB of resident memory across the worker threads, which is most of the way to an
/// out-of-memory kill on a 30 GB machine for no benefit at all - the bytes are written to a
/// temporary file the moment they exist.
pub fn write_annex_b<W: std::io::Write>(
    data: &[u8],
    report: &ScanReport,
    profile: &Profile,
    writer: &mut W,
) -> std::io::Result<u64> {
    const START_CODE: [u8; 4] = [0, 0, 0, 1];
    let mut written = 0u64;

    // In the order a decoder needs them, which for HEVC means the video parameter set first.
    for set in profile.parameter_sets() {
        writer.write_all(&START_CODE)?;
        writer.write_all(set)?;
        written += (START_CODE.len() + set.len()) as u64;
    }
    for unit in report.units.iter().filter(|unit| unit.is_required()) {
        if let Some(payload) = data.get(unit.payload.clone()) {
            writer.write_all(&START_CODE)?;
            writer.write_all(payload)?;
            written += (START_CODE.len() + payload.len()) as u64;
        }
    }
    writer.flush()?;
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::{
        super::{mp4_boxes, mp4_profile},
        *,
    };

    fn h264_profile() -> Profile {
        Profile {
            codec: VideoCodec::H264,
            video_parameter_sets: Vec::new(),
            sequence_parameter_sets: vec![vec![
                0x67, 0x64, 0x00, 0x28, 0xac, 0xd9, 0x40, 0x78, 0x02, 0x27, 0xe5, 0xc0, 0x44, 0x00, 0x00, 0x03, 0x00,
                0x04, 0x00, 0x00, 0x03, 0x00, 0xf0, 0x3c, 0x60, 0xc6, 0x58,
            ]],
            picture_parameter_sets: vec![vec![0x68, 0xef, 0xbc, 0xb0]],
            picture_parameter_set_ids: vec![0],
            max_sample_size: 1 << 16,
            frame_rate: 30.0,
        }
    }

    /// A slice NAL unit whose header holds only what the decoding chain needs: first macroblock 0,
    /// slice type, parameter set 0 and the 4-bit `frame_num`.
    fn picture(idr: bool, frame_num: u8) -> Vec<u8> {
        if idr {
            vec![0x65, 0x88, 0x80 | frame_num << 3, 0xff]
        } else {
            vec![0x41, 0xe0 | frame_num << 1, 0xff]
        }
    }

    fn units_of(pictures: &[Vec<u8>]) -> (Vec<u8>, Vec<VideoUnit>) {
        let mut data = Vec::new();
        let mut units = Vec::new();
        for unit in pictures {
            data.extend_from_slice(&(unit.len() as u32).to_be_bytes());
            let start = data.len();
            data.extend_from_slice(unit);
            units.push(VideoUnit {
                payload: start..data.len(),
                kind: UnitKind::Slice {
                    keyframe: unit[0] == 0x65,
                },
            });
        }
        (data, units)
    }

    #[test]
    fn pictures_after_a_lost_reference_are_dropped_until_the_next_keyframe() {
        let (data, mut units) = units_of(&[
            picture(true, 0),
            picture(false, 1),
            picture(false, 2),
            picture(false, 5),
            picture(false, 6),
            picture(true, 0),
            picture(false, 1),
        ]);
        drop_orphaned_pictures(&mut units, &data, &h264_profile());

        let kept: Vec<u8> = units.iter().map(|unit| data[unit.payload.start]).collect();
        assert_eq!(kept, [0x65, 0x41, 0x41, 0x65, 0x41]);
    }

    #[test]
    fn a_stream_with_no_keyframe_is_left_alone() {
        let (data, mut units) = units_of(&[picture(false, 3), picture(false, 4), picture(false, 9)]);
        drop_orphaned_pictures(&mut units, &data, &h264_profile());
        assert_eq!(units.len(), 3);
    }

    fn sample() -> Vec<u8> {
        std::fs::read("tmp/a.mp4").unwrap_or_default()
    }

    /// Panics rather than skipping when the sample is present: a test that silently does
    /// nothing is worse than no test.
    fn profile_and_mdat(data: &[u8]) -> (Profile, Range<usize>) {
        let profile = mp4_profile::from_reference(data).expect("the sample yields a profile");
        let mdat = mp4_boxes::top_level(data)
            .into_iter()
            .find(|b| b.is(*b"mdat"))
            .expect("the sample has media data");
        (profile, mdat.payload)
    }

    /// A slice NAL the scanner will accept: length prefix, a type-1 header, and a slice header
    /// whose first three fields read as first-macroblock zero, slice type zero, parameter set
    /// zero (`111` in exponential-Golomb, then padding).
    fn slice(payload_len: usize) -> Vec<u8> {
        let mut unit = (payload_len as u32).to_be_bytes().to_vec();
        unit.push(0x01);
        unit.push(0xE0);
        unit.extend(std::iter::repeat_n(0x33, payload_len.saturating_sub(2)));
        unit
    }

    /// The HEVC counterpart: a two-byte header for a trailing picture, then a slice header
    /// opening with `first_slice_segment_in_pic_flag` set and parameter set zero.
    fn hevc_slice(payload_len: usize, keyframe: bool) -> Vec<u8> {
        let kind: u8 = if keyframe { 19 } else { 1 };
        let mut unit = (payload_len as u32).to_be_bytes().to_vec();
        unit.push(kind << 1);
        unit.push(0x01);
        // first_slice_segment_in_pic_flag, the extra flag a random-access picture carries, then
        // `1` for parameter set zero - left-aligned in the byte that follows the header.
        unit.push(if keyframe { 0xE0 } else { 0xC0 });
        unit.extend(std::iter::repeat_n(0x33, payload_len.saturating_sub(3)));
        unit
    }

    fn test_profile() -> Profile {
        Profile {
            codec: VideoCodec::H264,
            video_parameter_sets: Vec::new(),
            sequence_parameter_sets: vec![vec![0x67, 0x42, 0x00, 0x1E]],
            picture_parameter_sets: vec![vec![0x68, 0xCE, 0x38, 0x80]],
            picture_parameter_set_ids: vec![0],
            max_sample_size: 1 << 16,
            frame_rate: 30.0,
        }
    }

    fn hevc_profile() -> Profile {
        Profile {
            codec: VideoCodec::Hevc,
            video_parameter_sets: vec![vec![0x40, 0x01, 0x0C, 0x01]],
            sequence_parameter_sets: vec![vec![0x42, 0x01, 0x01]],
            picture_parameter_sets: vec![vec![0x44, 0x01, 0xC0]],
            picture_parameter_set_ids: vec![0],
            max_sample_size: 1 << 16,
            frame_rate: 30.0,
        }
    }

    /// A carve is a region of disk: it can hold a still image, a stretch of another recording
    /// or a hole where a fragment went missing, and any of those is far wider than the gap
    /// between two interleaved chunks. Giving up at a fixed distance left four fifths of some
    /// real recordings unread.
    #[test]
    fn the_scan_resumes_after_a_gap_far_larger_than_an_audio_chunk() {
        let mut data = Vec::new();
        for _ in 0..6 {
            data.extend_from_slice(&slice(500));
        }
        let before = data.len();
        // Two megabytes of something that is not video - well past any interleaving gap.
        data.extend(std::iter::repeat_n(0x7Fu8, 2 << 20));
        for _ in 0..6 {
            data.extend_from_slice(&slice(500));
        }

        let report = scan(&data, 0..data.len(), &test_profile());
        // The unit before the gap continues an unbroken run, so it needs no confirmation from what follows.
        assert_eq!(report.slices(), 12, "both runs must be found");
        assert!(report.resynchronizations >= 1);
        assert!(
            report.units.iter().any(|unit| unit.payload.start > before),
            "the units past the gap are the point"
        );
    }

    #[test]
    fn hevc_units_are_read_with_their_own_header_and_numbering() {
        let mut data = Vec::new();
        data.extend_from_slice(&hevc_slice(400, true));
        for _ in 0..5 {
            data.extend_from_slice(&hevc_slice(300, false));
        }
        let report = scan(&data, 0..data.len(), &hevc_profile());

        assert_eq!(report.slices(), 6);
        assert_eq!(report.keyframes(), 1);
        assert_eq!(report.stopped_at, data.len());
    }

    /// The failure this exists to prevent: an HEVC stream read as H.264 finds units of the
    /// wrong type at the wrong boundaries and produces a rebuild full of nonsense rather than
    /// an obvious refusal.
    #[test]
    fn an_hevc_stream_is_not_read_as_h264() {
        let mut data = Vec::new();
        for _ in 0..8 {
            data.extend_from_slice(&hevc_slice(300, false));
        }
        assert_eq!(scan(&data, 0..data.len(), &hevc_profile()).slices(), 8);
        assert_eq!(
            scan(&data, 0..data.len(), &test_profile()).slices(),
            0,
            "the wrong codec must find nothing rather than something wrong"
        );
    }

    #[test]
    fn the_prefilter_admits_exactly_the_bytes_that_can_open_a_slice() {
        let admitted: Vec<u8> = (0..=255u8)
            .filter(|byte| could_open_a_slice(&[*byte, 0x01], 0, VideoCodec::H264))
            .collect();
        assert_eq!(
            admitted,
            vec![0x01, 0x21, 0x25, 0x41, 0x45, 0x61, 0x65],
            "an IDR slice must have a non-zero nal_ref_idc"
        );

        let hevc: Vec<u8> = (0..=255u8)
            .filter(|byte| could_open_a_slice(&[*byte, 0x01], 0, VideoCodec::Hevc))
            .collect();
        assert_eq!(hevc.len(), 16, "ten trailing types and six random-access ones");
        assert!(hevc.contains(&0x02) && hevc.contains(&0x26));
        // A zero temporal id cannot occur, and rejecting it removes seven eighths of the noise.
        assert!(!could_open_a_slice(&[0x02, 0x00], 0, VideoCodec::Hevc));
        assert!(!could_open_a_slice(&[0x02, 0x40], 0, VideoCodec::Hevc), "layer one");
    }

    #[test]
    fn exp_golomb_reads_the_documented_values() {
        assert_eq!(BitReader::new(&[0b1000_0000]).unsigned_exp_golomb(), Some(0));
        assert_eq!(BitReader::new(&[0b0100_0000]).unsigned_exp_golomb(), Some(1));
        assert_eq!(BitReader::new(&[0b0110_0000]).unsigned_exp_golomb(), Some(2));
        assert_eq!(BitReader::new(&[0b0010_0000]).unsigned_exp_golomb(), Some(3));
        assert_eq!(BitReader::new(&[]).unsigned_exp_golomb(), None);
        // Thirty-two leading zeros cannot introduce a valid value.
        assert_eq!(BitReader::new(&[0, 0, 0, 0, 0]).unsigned_exp_golomb(), None);
    }

    #[test]
    fn the_sample_scans_to_almost_every_sample_start() {
        let data = sample();
        if data.is_empty() {
            return;
        }
        let (profile, mdat) = profile_and_mdat(&data);
        let report = scan(&data, mdat.clone(), &profile);

        // The container declares 830 video samples; the scan is expected to find most of them.
        assert!(report.slices() > 700, "only {} slices found", report.slices());
        assert!(report.keyframes() > 0);
        assert!(report.resynchronizations > 500, "audio is interleaved every sample");
        assert!(
            report.stopped_at > mdat.end - mdat.len() / 100,
            "stopped at {} of {}",
            report.stopped_at,
            mdat.end
        );
    }

    #[test]
    fn a_truncated_file_scans_proportionally_less() {
        let data = sample();
        if data.is_empty() {
            return;
        }
        let (profile, _) = profile_and_mdat(&data);
        let mut previous = 0;

        for keep in [30usize, 60, 90] {
            let cut = data.len() * keep / 100;
            let broken = &data[..cut];
            let Some(mdat) = mp4_boxes::top_level(broken).into_iter().find(|b| b.is(*b"mdat")) else {
                continue;
            };
            let report = scan(broken, mdat.payload, &profile);

            assert!(
                report.slices() >= previous,
                "{keep}% found fewer slices than {previous}"
            );
            previous = report.slices();
        }
        assert!(previous > 700);
    }

    #[test]
    fn the_annex_b_stream_starts_with_the_parameter_sets() {
        let data = sample();
        if data.is_empty() {
            return;
        }
        let (profile, mdat) = profile_and_mdat(&data);
        let report = scan(&data, mdat, &profile);
        let mut stream = Vec::new();
        let written = write_annex_b(&data, &report, &profile, &mut stream).expect("a Vec never fails");

        assert_eq!(written, stream.len() as u64, "the count must match what was written");
        assert_eq!(stream.get(..4), Some(&[0, 0, 0, 1][..]));
        let first = profile.sequence_parameter_sets.first().expect("one SPS");
        assert_eq!(stream.get(4..4 + first.len()), Some(first.as_slice()));
        // Only slices are carried over, so the stream is shorter than every unit combined.
        assert!(stream.len() > 1000);
    }

    /// HEVC needs its video parameter set before the sequence one, or the stream will not open.
    #[test]
    fn an_hevc_stream_leads_with_the_video_parameter_set() {
        let profile = hevc_profile();
        let mut stream = Vec::new();
        let report = ScanReport {
            units: Vec::new(),
            resynchronizations: 0,
            stopped_at: 0,
        };
        write_annex_b(&[], &report, &profile, &mut stream).expect("a Vec never fails");

        assert_eq!(stream.get(4..8), Some(&[0x40, 0x01, 0x0C, 0x01][..]), "the VPS first");
        assert_eq!(stream.get(12..15), Some(&[0x42, 0x01, 0x01][..]), "then the SPS");
    }

    #[test]
    fn scanning_hostile_bytes_terminates_without_panicking() {
        for codec in [VideoCodec::H264, VideoCodec::Hevc] {
            let profile = Profile {
                codec,
                video_parameter_sets: Vec::new(),
                sequence_parameter_sets: Vec::new(),
                picture_parameter_sets: Vec::new(),
                picture_parameter_set_ids: vec![0],
                max_sample_size: 1 << 16,
                frame_rate: 30.0,
            };
            for pattern in [0x00u8, 0xFF, 0xA5] {
                let data = vec![pattern; 4096];
                let report = scan(&data, 0..data.len(), &profile);
                assert!(report.stopped_at <= data.len());
            }
        }
    }

    #[test]
    fn a_passed_deadline_stops_a_scan_within_a_few_thousand_steps() {
        let _deadline = ScanDeadline::install(Some(Instant::now()));
        assert!((0..STEPS_PER_CLOCK_CHECK * 2).any(|_| expired()));
    }

    #[test]
    fn without_a_deadline_a_scan_never_gives_up() {
        let _deadline = ScanDeadline::install(None);
        assert!((0..STEPS_PER_CLOCK_CHECK * 2).all(|_| !expired()));
    }

    #[test]
    fn an_empty_region_yields_nothing() {
        let report = scan(&[], 0..0, &test_profile());
        assert!(report.units.is_empty());
        assert_eq!(report.resynchronizations, 0);
    }
}
