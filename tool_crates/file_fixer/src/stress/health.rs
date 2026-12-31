//! How a file stands: whether it decodes, how much of it, and how much of it is the original's content.

use std::{
    collections::HashMap,
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
};

use crate::{
    engine::{RepairOptions, repair_data},
    formats::video,
    report::Outcome,
};

/// What decoding a video file gives.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoHealth {
    pub frames: u64,
    pub duration: f64,
    pub errors: u32,
    /// Every sampled picture is (nearly) one colour: a decoder that was given the wrong parameters.
    pub flat: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Health {
    pub size: u64,
    pub video: Option<VideoHealth>,
    /// Decodes without a complaint (a video with pictures, any other format that the repair finds healthy).
    pub healthy: bool,
    /// Why nothing could be measured, when so.
    pub problem: Option<String>,
}

impl Health {
    /// How much a decoder gets out of the file: pictures without complaint. Files that are not videos have none.
    pub fn clean_frames(&self) -> Option<u64> {
        self.video
            .as_ref()
            .map(|video| video.frames.saturating_sub(u64::from(video.errors)))
    }

    /// One short line for a table.
    pub fn summary(&self) -> String {
        match (&self.video, &self.problem) {
            (Some(video), _) => format!(
                "{} frames, {} errors, {:.1}s{}",
                video.frames,
                video.errors,
                video.duration,
                if video.flat == Some(true) { ", FLAT PICTURE" } else { "" }
            ),
            (None, Some(problem)) => format!("unreadable ({problem})"),
            (None, None) if self.healthy => "healthy".to_owned(),
            (None, None) => "damaged".to_owned(),
        }
    }
}

/// Measures `path`; never panics, whatever the file holds.
pub fn health(path: &Path) -> Health {
    let size = std::fs::metadata(path).map_or(0, |meta| meta.len());
    let measured = catch_unwind(AssertUnwindSafe(|| measure(path, size)));
    measured.unwrap_or_else(|_| Health {
        size,
        video: None,
        healthy: false,
        problem: Some("the decoder crashed".to_owned()),
    })
}

fn measure(path: &Path, size: u64) -> Health {
    match video::decode_report(path) {
        Ok(report) => {
            let flat = (report.frames > 0)
                .then(|| video::is_flat(path, report.frames).ok())
                .flatten();
            Health {
                size,
                healthy: report.is_clean() && report.frames > 0 && flat != Some(true),
                video: Some(VideoHealth {
                    frames: report.frames,
                    duration: report.duration,
                    errors: report.errors,
                    flat,
                }),
                problem: None,
            }
        }
        Err(video_error) => generic(path, size, &video_error.to_string()),
    }
}

/// A file that is not a video, or one so broken that no video decoder opens it: the repair engine's own verdict.
fn generic(path: &Path, size: u64, video_error: &str) -> Health {
    let Ok(data) = std::fs::read(path) else {
        return Health {
            size,
            video: None,
            healthy: false,
            problem: Some("cannot read the file".to_owned()),
        };
    };
    let result = repair_data(path, &data, &RepairOptions::default());
    let healthy = result.report.outcome == Outcome::Healthy;
    Health {
        size,
        video: None,
        healthy,
        problem: (!healthy).then(|| result.report.error.unwrap_or_else(|| video_error.to_owned())),
    }
}

/// How many of the pictures of `original` show up in `path` too (compared by their pixels, in any order), and how many
/// pictures `original` has: what a repair brought back of the real content, as opposed to merely something that plays.
pub fn matching_frames(original: &[String], path: &Path) -> Option<(usize, usize)> {
    let hashes = catch_unwind(AssertUnwindSafe(|| video::frame_hashes(path)))
        .ok()?
        .ok()?;
    let mut wanted: HashMap<&str, usize> = HashMap::new();
    for hash in original {
        *wanted.entry(hash.as_str()).or_default() += 1;
    }
    let mut matching = 0;
    for hash in &hashes {
        if let Some(left) = wanted.get_mut(hash.as_str())
            && *left > 0
        {
            *left -= 1;
            matching += 1;
        }
    }
    Some((matching, original.len()))
}

/// The picture hashes of a healthy original, `None` when it is not a video.
pub fn original_frames(path: &Path) -> Option<Vec<String>> {
    catch_unwind(AssertUnwindSafe(|| video::frame_hashes(path))).ok()?.ok()
}
