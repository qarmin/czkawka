//! Questions about a video file answered in process by `vidia`, with no external program.
//!
//! The scoring of a video candidate is a decode: more pictures with fewer problems is the better
//! repair. `vidia::check` decodes every picture with its own decoders and tells where the damage
//! is, which is also how a candidate is told apart from the original.

use std::{path::Path, time::Duration};

use vidia::{
    Cancel, ContainerFormat, Control, Existing, Limits, MappedFile, Threads, VideoReader,
    check::{CheckOptions, Depth, ProblemKind, Verdict, check},
    edit::{TrimOptions, trim},
    media::{Plane, TrackKind},
    probe::Probe as ContainerProbe,
};

use crate::{
    cancel,
    error::{FixerError, Result},
};

/// Brightest and darkest tenths of a picture closer than this carry no image.
const FLAT_LUMA_SPREAD: u32 = 12;
const FLAT_LOW_PERCENTILE: u64 = 10;
const FLAT_HIGH_PERCENTILE: u64 = 90;
const PERCENT: u64 = 100;
const LUMA_LEVELS: usize = 256;
const SAMPLED_QUARTERS: [u64; 3] = [1, 2, 3];
const QUARTERS: u64 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamKind {
    Video,
    Audio,
    Other,
}

#[derive(Debug, Clone)]
pub struct Stream {
    pub kind: StreamKind,
    pub codec: String,
    /// Packet count as the container states it, absent when it does not say.
    pub frames: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub frame_rate: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct Probe {
    pub streams: Vec<Stream>,
    pub duration: Option<f64>,
}

impl Probe {
    pub fn video(&self) -> Option<&Stream> {
        self.streams.iter().find(|s| s.kind == StreamKind::Video)
    }

    pub fn has_audio(&self) -> bool {
        self.streams.iter().any(|s| s.kind == StreamKind::Audio)
    }

    pub fn declared_frames(&self) -> Option<u64> {
        self.video().and_then(|stream| stream.frames)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DecodeReport {
    /// Pictures the decoder produced.
    pub frames: u64,
    /// Presentation time reached, in seconds.
    pub duration: f64,
    /// Problems found in the container and in the coded pictures.
    pub errors: u32,
}

impl DecodeReport {
    pub fn is_clean(&self) -> bool {
        self.errors == 0
    }
}

pub fn video_error(context: &str, error: &impl std::fmt::Display) -> FixerError {
    FixerError::Video {
        context: context.to_string(),
        message: error.to_string(),
    }
}

/// Stops with the operation: the flag of the running repair, or a flag nobody sets.
pub fn control() -> Control {
    Control::from(cancel::current_flag().map_or_else(Cancel::default, Cancel::from_flag))
}

pub fn open(path: &Path) -> Result<MappedFile> {
    MappedFile::open(path).map_err(|error| video_error("opening the file", &error))
}

pub fn probe(path: &Path) -> Result<Probe> {
    let file = open(path)?;
    probe_data(&file)
}

pub fn probe_data(data: &[u8]) -> Result<Probe> {
    let probe = ContainerProbe::new(data, Limits::default(), &control())
        .map_err(|error| video_error("probing the container", &error))?;
    let streams = probe
        .tracks
        .iter()
        .map(|track| {
            let (kind, codec, width, height) = match &track.kind {
                TrackKind::Video(video) => (
                    StreamKind::Video,
                    video.codec.to_string().to_lowercase(),
                    Some(video.width),
                    Some(video.height),
                ),
                TrackKind::Audio { codec, .. } => (StreamKind::Audio, format!("{codec:?}").to_lowercase(), None, None),
                TrackKind::Other => (StreamKind::Other, "unknown".to_string(), None, None),
            };
            Stream {
                kind,
                codec,
                frames: track.packet_count,
                width,
                height,
                frame_rate: track.frame_rate(),
            }
        })
        .collect();
    Ok(Probe {
        streams,
        duration: probe.duration.map(|duration| duration.as_secs_f64()),
    })
}

/// Decodes the whole file. The error count is the problems of the container and of the coded pictures, without the
/// wrong length of an unfinished recording, which no picture is missing for.
pub fn decode_report(path: &Path) -> Result<DecodeReport> {
    report_of(&open(path)?, false)
}

/// Decodes up to the first problem: the time reached is where the stream stops being reliable.
pub fn decode_until_error(path: &Path) -> Result<DecodeReport> {
    report_of(&open(path)?, true)
}

fn report_of(data: &[u8], stop_early: bool) -> Result<DecodeReport> {
    let report = check(
        data,
        &CheckOptions {
            control: control(),
            depth: Depth::Full,
            max_problems: usize::MAX,
            stop_early,
            threads: Threads::default(),
            ..CheckOptions::default()
        },
    )
    .map_err(|error| video_error("decoding the candidate", &error))?;

    let errors = report
        .problems
        .iter()
        .filter(|problem| problem.kind != ProblemKind::Length)
        .count();
    let first_problem = report
        .problems
        .iter()
        .filter(|problem| problem.kind != ProblemKind::Length)
        .find_map(|problem| problem.time);
    let frames = if report.verdict == Verdict::Unsupported && report.frames == 0 {
        probe_data(data)?.declared_frames().unwrap_or(0)
    } else {
        report.frames
    };
    let duration = match first_problem {
        Some(time) if stop_early => time,
        _ => probe_data(data)
            .ok()
            .and_then(|probe| probe.duration)
            .map_or(Duration::ZERO, Duration::from_secs_f64),
    };
    Ok(DecodeReport {
        frames,
        duration: duration.as_secs_f64(),
        errors: u32::try_from(errors).unwrap_or(u32::MAX),
    })
}

/// A checksum per decoded picture, in presentation order, to tell a repair from the original by what it shows.
pub fn frame_hashes(path: &Path) -> Result<Vec<String>> {
    let file = open(path)?;
    let mut reader = VideoReader::open(&file, Limits::default(), control().flag())
        .map_err(|error| video_error("opening the video", &error))?;
    let mut hashes = Vec::new();
    while let Some((_, frame)) = reader
        .next_frame()
        .map_err(|error| video_error("decoding the video", &error))?
    {
        let mut hasher = crc32fast::Hasher::new();
        for plane in &frame.planes {
            match plane {
                Plane::U8(samples) => hasher.update(samples),
                Plane::U16(samples) => samples.iter().for_each(|sample| hasher.update(&sample.to_le_bytes())),
            }
        }
        hashes.push(format!("{:08x}", hasher.finalize()));
    }
    Ok(hashes)
}

/// Whether sampled pictures of the stream are all (nearly) one colour.
///
/// Wrong parameter sets can decode without a single complaint into grey or black pictures, which no error count
/// reveals. Pictures a quarter, half and three quarters in are looked at, and one with any contrast clears the stream;
/// a stream that cannot be sampled is not called flat.
pub fn is_flat(path: &Path, frames: u64) -> Result<bool> {
    let file = open(path)?;
    let mut reader = VideoReader::open(&file, Limits::default(), control().flag())
        .map_err(|error| video_error("opening the video", &error))?;
    let wanted: Vec<u64> = SAMPLED_QUARTERS
        .iter()
        .map(|quarter| frames / QUARTERS * quarter)
        .collect();
    let mut spreads = Vec::new();
    let mut index = 0_u64;
    while let Some((_, frame)) = reader
        .next_frame()
        .map_err(|error| video_error("decoding the video", &error))?
    {
        if wanted.contains(&index) {
            spreads.push(luma_spread(&frame.planes[0], frame.bit_depth));
        }
        index += 1;
        if index > wanted.iter().copied().max().unwrap_or(0) {
            break;
        }
    }
    Ok(!spreads.is_empty() && spreads.iter().all(|&spread| spread < FLAT_LUMA_SPREAD))
}

/// Distance between the darkest and the brightest tenth of the luma, on the scale of 8 bits.
fn luma_spread(plane: &Plane, bit_depth: u8) -> u32 {
    let shift = u32::from(bit_depth.saturating_sub(8));
    let mut histogram = [0_u64; LUMA_LEVELS];
    let mut total = 0_u64;
    let mut add = |sample: u32| {
        let level = usize::try_from(sample >> shift)
            .unwrap_or(LUMA_LEVELS - 1)
            .min(LUMA_LEVELS - 1);
        if let Some(count) = histogram.get_mut(level) {
            *count += 1;
        }
        total += 1;
    };
    match plane {
        Plane::U8(samples) => samples.iter().for_each(|&sample| add(u32::from(sample))),
        Plane::U16(samples) => samples.iter().for_each(|&sample| add(u32::from(sample))),
    }
    let percentile = |percent: u64| {
        let target = total * percent / PERCENT;
        let mut seen = 0;
        for (level, count) in histogram.iter().enumerate() {
            seen += count;
            if seen > target {
                return u32::try_from(level).unwrap_or(0);
            }
        }
        0
    };
    percentile(FLAT_HIGH_PERCENTILE).saturating_sub(percentile(FLAT_LOW_PERCENTILE))
}

/// What the decoder made of the first picture of a stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirstPicture {
    /// Macroblock column and row of the first decode error. vidia does not tell it, so it is always `None`.
    pub error_at: Option<(u32, u32)>,
    /// Macroblocks the decoder had to invent: 1 when the picture is marked damaged, vidia does not count them.
    pub concealed_macroblocks: u32,
    pub decoded: bool,
}

impl FirstPicture {
    pub const fn is_clean(self) -> bool {
        self.decoded && self.error_at.is_none() && self.concealed_macroblocks == 0
    }
}

/// Decodes only the first picture of a stream.
pub fn first_picture(path: &Path) -> Result<FirstPicture> {
    let file = open(path)?;
    let mut reader = VideoReader::open(&file, Limits::default(), control().flag())
        .map_err(|error| video_error("opening the video", &error))?;
    Ok(match reader.next_frame() {
        Ok(Some((_, frame))) => FirstPicture {
            error_at: None,
            concealed_macroblocks: u32::from(frame.damaged),
            decoded: true,
        },
        Ok(None) | Err(_) => FirstPicture {
            error_at: None,
            concealed_macroblocks: 0,
            decoded: false,
        },
    })
}

/// Wraps a bare stream (H.264, HEVC, MPEG-4, H.263, Motion JPEG) into an MP4 without encoding it again. The frame rate
/// is the one the stream announces, or vidia's own assumption where it announces none.
pub fn mux_elementary_stream(input: &Path, output: &Path) -> Result<()> {
    let file = open(input)?;
    let options = TrimOptions {
        container: Some(ContainerFormat::Mp4),
        control: control(),
        ..TrimOptions::default()
    };
    let trimmed = trim(&file, &options).map_err(|error| video_error("wrapping the stream into MP4", &error))?;
    trimmed
        .save(output, Existing::Replace, &control())
        .map_err(|error| video_error("writing the MP4", &error))
}

/// Writes the file again into a new MP4 (or the container it has) without encoding anything.
pub fn remux(input: &Path, output: &Path) -> Result<()> {
    let file = open(input)?;
    let options = TrimOptions {
        control: control(),
        ..TrimOptions::default()
    };
    let trimmed = trim(&file, &options).map_err(|error| video_error("rewriting the container", &error))?;
    trimmed
        .save(output, Existing::Replace, &control())
        .map_err(|error| video_error("writing the file", &error))
}
